use crate::auth::SharedSecret;
use crate::protocol::SignedRpcRequest;
use crate::win_security::reject_reparse_points_in_ancestry;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::new_uuid_v4;
use serde_json::Value;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// Domain-separation entropy tag for the persistent 32-byte helper shared secret.
pub const DPAPI_SECRET_ENTROPY: &[u8] = b"MyEnv.Helper.SharedSecret.v1";

/// Domain-separation entropy tag for one-shot UAC DPAPI request files.
pub const DPAPI_ONESHOT_ENTROPY: &[u8] = b"MyEnv.Helper.OneshotRequest.v1";

/// DPAPI protection scope for Win32 `CryptProtectData`.
///
/// - `CurrentUser`: bound strictly to the current Windows user's DPAPI master key (used for
///   on-demand UAC user-scoped secrets and one-shot requests).
/// - `LocalMachine`: adds `CRYPTPROTECT_LOCAL_MACHINE` so a `LOCAL SYSTEM` daemon service and
///   the target user can share a secret stored inside an owner-only non-inherited NTFS directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpapiScope {
    CurrentUser,
    LocalMachine,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ptr;
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree, HLOCAL};
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_LOCAL_MACHINE,
        CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    /// RAII guard for Win32 DPAPI output blobs guaranteeing `LocalFree` (and optional volatile
    /// zeroization for decrypted plaintext buffers).
    struct DpapiBlobGuard {
        blob: CRYPT_INTEGER_BLOB,
        zero_on_drop: bool,
    }

    impl DpapiBlobGuard {
        fn new(blob: CRYPT_INTEGER_BLOB, zero_on_drop: bool) -> Self {
            Self { blob, zero_on_drop }
        }

        fn as_slice(&self) -> &[u8] {
            if self.blob.pbData.is_null() || self.blob.cbData == 0 {
                &[]
            } else {
                // SAFETY: `pbData` was populated by Win32 DPAPI with `cbData` valid bytes.
                unsafe { std::slice::from_raw_parts(self.blob.pbData, self.blob.cbData as usize) }
            }
        }
    }

    impl Drop for DpapiBlobGuard {
        fn drop(&mut self) {
            if !self.blob.pbData.is_null() {
                if self.zero_on_drop && self.blob.cbData > 0 {
                    // SAFETY: Volatile zeroization of owned Win32 LocalAlloc plaintext buffer.
                    for i in 0..(self.blob.cbData as usize) {
                        unsafe {
                            ptr::write_volatile(self.blob.pbData.add(i), 0);
                        }
                    }
                    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
                }
                // SAFETY: DPAPI output buffers MUST be freed with `LocalFree`.
                unsafe {
                    LocalFree(self.blob.pbData as HLOCAL);
                }
                self.blob.pbData = ptr::null_mut();
                self.blob.cbData = 0;
            }
        }
    }

    fn slice_to_blob(data: &[u8]) -> MyEnvResult<CRYPT_INTEGER_BLOB> {
        let len = u32::try_from(data.len()).map_err(|_| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "DPAPI payload exceeds u32::MAX bytes",
            )
        })?;
        Ok(CRYPT_INTEGER_BLOB {
            cbData: len,
            pbData: if data.is_empty() {
                ptr::null_mut()
            } else {
                data.as_ptr().cast_mut()
            },
        })
    }

    /// Encrypts `plaintext` via Win32 `CryptProtectData` with `CRYPTPROTECT_UI_FORBIDDEN`
    /// and the requested [`DpapiScope`].
    pub fn protect_bytes_with_scope(
        plaintext: &[u8],
        entropy: Option<&[u8]>,
        scope: DpapiScope,
    ) -> MyEnvResult<Vec<u8>> {
        let data_in = slice_to_blob(plaintext)?;
        let entropy_blob = match entropy {
            Some(e) => Some(slice_to_blob(e)?),
            None => None,
        };
        let entropy_ptr = entropy_blob
            .as_ref()
            .map(std::ptr::from_ref)
            .unwrap_or(ptr::null());

        let flags = match scope {
            DpapiScope::CurrentUser => CRYPTPROTECT_UI_FORBIDDEN,
            DpapiScope::LocalMachine => CRYPTPROTECT_UI_FORBIDDEN | CRYPTPROTECT_LOCAL_MACHINE,
        };

        let mut data_out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        // SAFETY: Input blobs are valid for the duration of the synchronous FFI call, and output
        // buffer is immediately wrapped in `DpapiBlobGuard` for guaranteed `LocalFree`.
        let ok = unsafe {
            CryptProtectData(
                &data_in,
                ptr::null(),
                entropy_ptr,
                ptr::null(),
                ptr::null(),
                flags,
                &mut data_out,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("Win32 CryptProtectData failed (error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }

        let guard = DpapiBlobGuard::new(data_out, false);
        Ok(guard.as_slice().to_vec())
    }

    /// Encrypts `plaintext` for the active Windows user context via Win32 `CryptProtectData`
    /// with `CRYPTPROTECT_UI_FORBIDDEN`.
    pub fn protect_bytes(plaintext: &[u8], entropy: Option<&[u8]>) -> MyEnvResult<Vec<u8>> {
        protect_bytes_with_scope(plaintext, entropy, DpapiScope::CurrentUser)
    }

    /// Decrypts a Win32 DPAPI ciphertext blob via `CryptUnprotectData`
    /// with `CRYPTPROTECT_UI_FORBIDDEN`.
    pub fn unprotect_bytes_with_scope(
        ciphertext: &[u8],
        entropy: Option<&[u8]>,
        _scope: DpapiScope,
    ) -> MyEnvResult<Vec<u8>> {
        if ciphertext.is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "DPAPI ciphertext blob is empty",
            ));
        }

        let data_in = slice_to_blob(ciphertext)?;
        let entropy_blob = match entropy {
            Some(e) => Some(slice_to_blob(e)?),
            None => None,
        };
        let entropy_ptr = entropy_blob
            .as_ref()
            .map(std::ptr::from_ref)
            .unwrap_or(ptr::null());

        let mut data_out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        // SAFETY: Input blobs are valid for the call; `ppszDataDescr` is null so no description
        // allocation occurs; `data_out` is wrapped in a zeroizing `DpapiBlobGuard`.
        let ok = unsafe {
            CryptUnprotectData(
                &data_in,
                ptr::null_mut(),
                entropy_ptr,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("Win32 CryptUnprotectData failed (error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }

        let guard = DpapiBlobGuard::new(data_out, true);
        Ok(guard.as_slice().to_vec())
    }

    /// Decrypts a Win32 DPAPI ciphertext blob via `CryptUnprotectData`
    /// with `CRYPTPROTECT_UI_FORBIDDEN`.
    pub fn unprotect_bytes(ciphertext: &[u8], entropy: Option<&[u8]>) -> MyEnvResult<Vec<u8>> {
        unprotect_bytes_with_scope(ciphertext, entropy, DpapiScope::CurrentUser)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn protect_bytes_with_scope(
        _plaintext: &[u8],
        _entropy: Option<&[u8]>,
        _scope: DpapiScope,
    ) -> MyEnvResult<Vec<u8>> {
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Win32 DPAPI is only available on Windows",
        ))
    }

    pub fn protect_bytes(_plaintext: &[u8], _entropy: Option<&[u8]>) -> MyEnvResult<Vec<u8>> {
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Win32 DPAPI is only available on Windows",
        ))
    }

    pub fn unprotect_bytes_with_scope(
        _ciphertext: &[u8],
        _entropy: Option<&[u8]>,
        _scope: DpapiScope,
    ) -> MyEnvResult<Vec<u8>> {
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Win32 DPAPI is only available on Windows",
        ))
    }

    pub fn unprotect_bytes(_ciphertext: &[u8], _entropy: Option<&[u8]>) -> MyEnvResult<Vec<u8>> {
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Win32 DPAPI is only available on Windows",
        ))
    }
}

pub use imp::{
    protect_bytes, protect_bytes_with_scope, unprotect_bytes, unprotect_bytes_with_scope,
};

/// Atomically encrypts and saves a 32-byte helper [`SharedSecret`] to `path` via DPAPI
/// using the specified [`DpapiScope`].
pub fn save_dpapi_secret_with_scope(
    path: &Path,
    secret: &SharedSecret,
    scope: DpapiScope,
) -> MyEnvResult<()> {
    reject_reparse_points_in_ancestry(path)?;
    let ciphertext =
        protect_bytes_with_scope(secret.as_bytes(), Some(DPAPI_SECRET_ENTROPY), scope)?;
    write_bytes_atomic(path, &ciphertext)
}

/// Atomically encrypts and saves a 32-byte helper [`SharedSecret`] to `path` via DPAPI
/// (`DpapiScope::CurrentUser`).
pub fn save_dpapi_secret(path: &Path, secret: &SharedSecret) -> MyEnvResult<()> {
    save_dpapi_secret_with_scope(path, secret, DpapiScope::CurrentUser)
}

/// Loads and decrypts a 32-byte helper [`SharedSecret`] from `path` via DPAPI.
pub fn load_dpapi_secret_with_scope(path: &Path, scope: DpapiScope) -> MyEnvResult<SharedSecret> {
    reject_reparse_points_in_ancestry(path)?;
    if !path.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!("DPAPI helper secret file not found: {}", path.display()),
        ));
    }
    let ciphertext = fs::read(path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed reading DPAPI secret file {}", path.display()),
            e,
        )
    })?;
    let mut plaintext = unprotect_bytes_with_scope(&ciphertext, Some(DPAPI_SECRET_ENTROPY), scope)?;
    if plaintext.len() != 32 {
        zeroize_vec(&mut plaintext);
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!(
                "Decrypted DPAPI secret has unexpected length {} (expected 32 bytes)",
                plaintext.len()
            ),
        ));
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&plaintext);
    zeroize_vec(&mut plaintext);
    let secret = SharedSecret::from_bytes(key);
    zeroize_vec(&mut key);
    Ok(secret)
}

/// Loads and decrypts a 32-byte helper [`SharedSecret`] from `path` via DPAPI.
pub fn load_dpapi_secret(path: &Path) -> MyEnvResult<SharedSecret> {
    load_dpapi_secret_with_scope(path, DpapiScope::CurrentUser)
}

/// Atomically writes a DPAPI-protected [`SignedRpcRequest`] for `--helper --oneshot` invocation,
/// using a fixed domain-separation entropy tag (`DPAPI_ONESHOT_ENTROPY`).
pub fn write_dpapi_oneshot_request(path: &Path, request: &SignedRpcRequest) -> MyEnvResult<()> {
    reject_reparse_points_in_ancestry(path)?;
    let mut json_bytes = serde_json::to_vec(request)?;
    let protected = protect_bytes(&json_bytes, Some(DPAPI_ONESHOT_ENTROPY));
    zeroize_vec(&mut json_bytes);
    let ciphertext = protected?;
    write_bytes_atomic(path, &ciphertext)
}

/// Reads and decrypts a DPAPI-protected [`SignedRpcRequest`] written by
/// [`write_dpapi_oneshot_request`].
pub fn read_dpapi_oneshot_request(path: &Path) -> MyEnvResult<SignedRpcRequest> {
    reject_reparse_points_in_ancestry(path)?;
    if !path.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Helper oneshot request file not found: {}", path.display()),
        ));
    }
    let ciphertext = fs::read(path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed reading DPAPI oneshot request {}", path.display()),
            e,
        )
    })?;
    let mut plaintext = unprotect_bytes(&ciphertext, Some(DPAPI_ONESHOT_ENTROPY))?;
    let parsed = serde_json::from_slice::<SignedRpcRequest>(&plaintext);
    zeroize_vec(&mut plaintext);
    Ok(parsed?)
}

fn zeroize_vec(buf: &mut [u8]) {
    for byte in buf.iter_mut() {
        // SAFETY: `byte` is a valid mutable reference inside `buf`.
        unsafe {
            std::ptr::write_volatile(byte, 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> MyEnvResult<()> {
    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Target DPAPI path has no parent directory: {}",
                path.display()
            ),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed creating parent directory {}", parent.display()),
            e,
        )
    })?;

    // Re-check after directory creation in case an ancestor was swapped.
    reject_reparse_points_in_ancestry(parent)?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("dpapi.bin");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp DPAPI file {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed atomically replacing DPAPI file {}", path.display()),
            rename_err,
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{generate_nonce_128, sign_request};
    use crate::protocol::HelperRpcCommand;
    use std::path::PathBuf;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn dpapi_protect_unprotect_roundtrip_and_corrupted_ciphertext_rejected() {
        let plaintext = b"myenv-dpapi-roundtrip-secret-material-2026";
        let entropy = Some(b"MyEnv.Test.Entropy.v1".as_slice());

        let ciphertext =
            protect_bytes(plaintext, entropy).expect("CryptProtectData should succeed");
        assert_ne!(ciphertext, plaintext);

        let recovered =
            unprotect_bytes(&ciphertext, entropy).expect("CryptUnprotectData should succeed");
        assert_eq!(recovered, plaintext);

        // Wrong entropy must fail decryption
        assert!(unprotect_bytes(&ciphertext, Some(b"Wrong.Entropy")).is_err());
        assert!(unprotect_bytes(&ciphertext, None).is_err());

        // Corrupted ciphertext must fail decryption
        let mut corrupted = ciphertext.clone();
        let mid = corrupted.len() / 2;
        corrupted[mid] ^= 0xFF;
        let err = unprotect_bytes(&corrupted, entropy).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrHelperRequired);

        // Empty ciphertext rejected
        assert_eq!(
            unprotect_bytes(&[], entropy).unwrap_err().code,
            ErrorCode::ErrHelperRequired
        );
    }

    #[test]
    fn save_and_load_dpapi_secret_and_oneshot_request_domain_separation() {
        let dir =
            TempDirGuard(std::env::temp_dir().join(format!("myenv-dpapi-test-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        // 1. Secret round-trip
        let secret = SharedSecret::generate();
        let secret_path = dir.0.join("helper-secret.dpapi");
        save_dpapi_secret(&secret_path, &secret).expect("save_dpapi_secret should succeed");
        let loaded = load_dpapi_secret(&secret_path).expect("load_dpapi_secret should succeed");
        assert_eq!(loaded, secret);

        // Domain separation: secret file MUST NOT decrypt as oneshot request
        assert!(read_dpapi_oneshot_request(&secret_path).is_err());

        // 2. Oneshot request round-trip
        let req = sign_request(
            &secret,
            1_765_000_000,
            generate_nonce_128(),
            "S-1-5-21-1001-2002-3003-1001",
            HelperRpcCommand::Ping,
        )
        .unwrap();
        let req_path = dir.0.join("oneshot-request.dpapi");
        write_dpapi_oneshot_request(&req_path, &req)
            .expect("write_dpapi_oneshot_request should succeed");
        let loaded_req = read_dpapi_oneshot_request(&req_path)
            .expect("read_dpapi_oneshot_request should succeed");
        assert_eq!(loaded_req, req);

        // Domain separation: oneshot request MUST NOT decrypt as shared secret
        assert!(load_dpapi_secret(&req_path).is_err());

        // 3. LocalMachine DPAPI scope round-trip (for SYSTEM daemon <-> user shared secret)
        let machine_secret = SharedSecret::generate();
        let machine_path = dir.0.join("helper-secret-machine.dpapi");
        save_dpapi_secret_with_scope(&machine_path, &machine_secret, DpapiScope::LocalMachine)
            .expect("LocalMachine DPAPI protect should succeed");
        let loaded_machine = load_dpapi_secret_with_scope(&machine_path, DpapiScope::LocalMachine)
            .expect("LocalMachine DPAPI unprotect should succeed");
        assert_eq!(loaded_machine, machine_secret);
    }
}
