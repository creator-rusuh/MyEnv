use crate::protocol::{HelperRpcCommand, SignedRpcRequest, PROTOCOL_VERSION};
use hmac::{Hmac, Mac};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use rand::RngCore;
use sha2::Sha256;
use std::collections::HashMap;
use std::fmt;

type HmacSha256 = Hmac<Sha256>;

/// Maximum allowed clock skew / replay window for helper RPC requests (5 minutes, `ARCHITECTURE.md §3.2`).
pub const MAX_TIMESTAMP_SKEW_SECS: i64 = 300;
/// Exact length of a 128-bit hex-encoded nonce (16 bytes -> 32 hex chars).
pub const NONCE_HEX_LEN: usize = 32;

/// 32-byte shared secret decrypted from Windows DPAPI (`helper-secret.dpapi`).
/// Debug output is redacted to prevent secret leakage into logs, equality uses
/// constant-time XOR folding, and memory is volatile-zeroized on drop.
#[derive(Clone, Eq)]
pub struct SharedSecret([u8; 32]);

impl SharedSecret {
    pub fn from_bytes(mut bytes: [u8; 32]) -> Self {
        let out = Self(bytes);
        for byte in &mut bytes {
            // SAFETY: `byte` is a valid mutable reference inside local stack array `bytes`.
            unsafe {
                std::ptr::write_volatile(byte, 0);
            }
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
        out
    }

    pub fn generate() -> Self {
        let mut secret = Self([0u8; 32]);
        rand::thread_rng().fill_bytes(&mut secret.0);
        secret
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl PartialEq for SharedSecret {
    fn eq(&self, other: &Self) -> bool {
        let mut diff: u8 = 0;
        for (a, b) in self.0.iter().zip(other.0.iter()) {
            diff |= a ^ b;
        }
        std::hint::black_box(diff) == 0
    }
}

impl Drop for SharedSecret {
    fn drop(&mut self) {
        for byte in &mut self.0 {
            // SAFETY: `byte` is a valid mutable reference inside owned `self.0`.
            unsafe {
                std::ptr::write_volatile(byte, 0);
            }
        }
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
    }
}

impl fmt::Debug for SharedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedSecret([REDACTED])")
    }
}

/// Generates a cryptographically random 128-bit nonce encoded as 32 lowercase hex characters.
pub fn generate_nonce_128() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Builds the canonical deterministic byte representation signed by HMAC-SHA256.
pub fn canonical_payload(
    protocol_version: u32,
    timestamp_utc: i64,
    nonce_hex: &str,
    client_sid: &str,
    command: &HelperRpcCommand,
) -> MyEnvResult<Vec<u8>> {
    let cmd_json = serde_json::to_string(command)?;
    let canonical = format!(
        "myenv-helper-rpc\nv={protocol_version}\nts={timestamp_utc}\nnonce={nonce_hex}\nsid={client_sid}\ncmd={cmd_json}"
    );
    Ok(canonical.into_bytes())
}

/// Signs a helper RPC command using pure-Rust HMAC-SHA256.
pub fn sign_request(
    secret: &SharedSecret,
    timestamp_utc: i64,
    nonce_hex: String,
    client_sid: impl Into<String>,
    command: HelperRpcCommand,
) -> MyEnvResult<SignedRpcRequest> {
    validate_nonce_format(&nonce_hex)?;
    let client_sid = client_sid.into();
    let payload = canonical_payload(
        PROTOCOL_VERSION,
        timestamp_utc,
        &nonce_hex,
        &client_sid,
        &command,
    )?;

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| MyEnvError::internal("Invalid HMAC key length"))?;
    mac.update(&payload);
    let signature_hex = hex::encode(mac.finalize().into_bytes());

    Ok(SignedRpcRequest {
        protocol_version: PROTOCOL_VERSION,
        timestamp_utc,
        nonce_hex,
        client_sid,
        command,
        signature_hex,
    })
}

/// Verifies a signed RPC request's HMAC-SHA256 tag in constant time.
pub fn verify_signature(secret: &SharedSecret, req: &SignedRpcRequest) -> MyEnvResult<()> {
    if req.protocol_version != PROTOCOL_VERSION {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!(
                "Unsupported helper RPC protocol version {}",
                req.protocol_version
            ),
        ));
    }

    validate_nonce_format(&req.nonce_hex)?;
    let sig_bytes = hex::decode(&req.signature_hex).map_err(|_| {
        MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Helper RPC signature is not valid hex",
        )
    })?;

    let payload = canonical_payload(
        req.protocol_version,
        req.timestamp_utc,
        &req.nonce_hex,
        &req.client_sid,
        &req.command,
    )?;

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| MyEnvError::internal("Invalid HMAC key length"))?;
    mac.update(&payload);

    mac.verify_slice(&sig_bytes).map_err(|_| {
        MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Helper RPC HMAC-SHA256 verification failed",
        )
    })
}

fn validate_nonce_format(nonce_hex: &str) -> MyEnvResult<()> {
    if nonce_hex.len() != NONCE_HEX_LEN || hex::decode(nonce_hex).is_err() {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!("Helper RPC nonce must be a 128-bit ({NONCE_HEX_LEN}-char) hex string"),
        ));
    }
    Ok(())
}

/// In-memory sliding window cache rejecting replayed 128-bit nonces (`ARCHITECTURE.md §3.2`).
#[derive(Debug, Default)]
pub struct NonceReplayCache {
    seen: HashMap<String, i64>,
    window_secs: i64,
}

impl NonceReplayCache {
    pub fn new(window_secs: i64) -> Self {
        Self {
            seen: HashMap::new(),
            window_secs,
        }
    }

    /// Checks and records a nonce. Fails if the nonce was already seen inside the sliding window.
    pub fn check_and_record(&mut self, nonce_hex: &str, now_utc: i64) -> MyEnvResult<()> {
        validate_nonce_format(nonce_hex)?;
        self.prune_expired(now_utc);

        let normalized = nonce_hex.to_ascii_lowercase();
        if self.seen.contains_key(&normalized) {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "Helper RPC replay detected: nonce has already been consumed",
            ));
        }
        self.seen.insert(normalized, now_utc);
        Ok(())
    }

    pub fn prune_expired(&mut self, now_utc: i64) {
        let retention = self.window_secs.saturating_mul(2);
        self.seen
            .retain(|_, seen_at| now_utc.saturating_sub(*seen_at) <= retention);
    }

    pub fn len(&self) -> usize {
        self.seen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

/// Full helper RPC request authenticator enforcing:
/// 1. Peer SID match
/// 2. 5-minute UTC timestamp skew check
/// 3. Constant-time HMAC-SHA256 verification
/// 4. 128-bit nonce replay cache check (recorded only after valid HMAC to prevent cache-poisoning DoS)
#[derive(Debug)]
pub struct RequestAuthenticator {
    secret: SharedSecret,
    expected_peer_sid: String,
    max_skew_secs: i64,
    replay_cache: NonceReplayCache,
}

impl RequestAuthenticator {
    pub fn new(secret: SharedSecret, expected_peer_sid: impl Into<String>) -> Self {
        Self {
            secret,
            expected_peer_sid: expected_peer_sid.into(),
            max_skew_secs: MAX_TIMESTAMP_SKEW_SECS,
            replay_cache: NonceReplayCache::new(MAX_TIMESTAMP_SKEW_SECS),
        }
    }

    pub fn authenticate(
        &mut self,
        req: &SignedRpcRequest,
        observed_peer_sid: &str,
        now_utc: i64,
    ) -> MyEnvResult<()> {
        // 1. Peer SID verification
        if observed_peer_sid != self.expected_peer_sid || req.client_sid != self.expected_peer_sid {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "Helper RPC client SID mismatch: unauthorized peer process",
            ));
        }

        // 2. Timestamp window (<= 5 minutes skew) using overflow-free unsigned `abs_diff`.
        let skew = now_utc.abs_diff(req.timestamp_utc);
        let max_skew = u64::try_from(self.max_skew_secs).unwrap_or(0);
        if skew > max_skew {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "Helper RPC request timestamp outside allowed ±{}s window (skew={}s)",
                    max_skew, skew
                ),
            ));
        }

        // 3. Cryptographic HMAC-SHA256 verification BEFORE mutating replay cache
        verify_signature(&self.secret, req)?;

        // 4. Sliding nonce replay cache
        self.replay_cache
            .check_and_record(&req.nonce_hex, now_utc)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_signed_request_passes_once_and_rejects_replay() {
        let secret = SharedSecret::generate();
        let sid = "S-1-5-21-1001-2002-3003-1001";
        let now = 1_765_000_000i64;
        let nonce = generate_nonce_128();
        assert_eq!(nonce.len(), 32);

        let req = sign_request(&secret, now, nonce, sid, HelperRpcCommand::Ping).unwrap();
        let mut auth = RequestAuthenticator::new(secret, sid);

        // First call succeeds
        assert!(auth.authenticate(&req, sid, now + 10).is_ok());

        // Replay of identical signed request is rejected
        let replay_err = auth.authenticate(&req, sid, now + 15).unwrap_err();
        assert_eq!(replay_err.code, ErrorCode::ErrHelperRequired);
        assert!(replay_err.message.contains("replay"));
    }

    #[test]
    fn tampered_command_or_wrong_secret_fails_hmac() {
        let secret = SharedSecret::generate();
        let wrong_secret = SharedSecret::generate();
        let sid = "S-1-5-21-1001-2002-3003-1001";
        let now = 1_765_000_000i64;

        let mut req = sign_request(
            &secret,
            now,
            generate_nonce_128(),
            sid,
            HelperRpcCommand::Ping,
        )
        .unwrap();
        assert!(verify_signature(&wrong_secret, &req).is_err());

        // Tamper command payload after signing
        req.command = HelperRpcCommand::FlushDns;
        assert!(verify_signature(&secret, &req).is_err());
    }

    #[test]
    fn expired_timestamp_beyond_5_minutes_is_rejected() {
        let secret = SharedSecret::generate();
        let sid = "S-1-5-21-1001-2002-3003-1001";
        let now = 1_765_000_000i64;

        let req = sign_request(
            &secret,
            now - (MAX_TIMESTAMP_SKEW_SECS + 1),
            generate_nonce_128(),
            sid,
            HelperRpcCommand::FlushDns,
        )
        .unwrap();

        let mut auth = RequestAuthenticator::new(secret, sid);
        let err = auth.authenticate(&req, sid, now).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrHelperRequired);
        assert!(err.message.contains("timestamp"));
    }

    #[test]
    fn mismatched_peer_sid_is_rejected() {
        let secret = SharedSecret::generate();
        let sid = "S-1-5-21-1001-2002-3003-1001";
        let other_sid = "S-1-5-21-9999-9999-9999-1002";
        let now = 1_765_000_000i64;

        let req = sign_request(
            &secret,
            now,
            generate_nonce_128(),
            sid,
            HelperRpcCommand::Ping,
        )
        .unwrap();
        let mut auth = RequestAuthenticator::new(secret, sid);
        let err = auth.authenticate(&req, other_sid, now).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrHelperRequired);
        assert!(err.message.contains("SID"));
    }

    #[test]
    fn shared_secret_debug_is_redacted() {
        let secret = SharedSecret::from_bytes([0xAB; 32]);
        let same = SharedSecret::from_bytes([0xAB; 32]);
        let diff = SharedSecret::from_bytes([0xAC; 32]);
        assert_eq!(secret, same);
        assert_ne!(secret, diff);
        let dbg = format!("{secret:?}");
        assert!(dbg.contains("REDACTED"));
        assert!(!dbg.contains("171"));
    }

    #[test]
    fn extreme_i64_timestamps_do_not_overflow_or_panic() {
        let secret = SharedSecret::generate();
        let sid = "S-1-5-21-1001-2002-3003-1001";
        let now = 1_765_000_000i64;
        let mut auth = RequestAuthenticator::new(secret.clone(), sid);

        for extreme_ts in [i64::MIN, i64::MAX, i64::MIN + 1, i64::MAX - 1] {
            let req = sign_request(
                &secret,
                extreme_ts,
                generate_nonce_128(),
                sid,
                HelperRpcCommand::Ping,
            )
            .unwrap();
            let err = auth.authenticate(&req, sid, now).unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrHelperRequired);
            assert!(err.message.contains("timestamp"));
        }

        // Also test when `now_utc` is extreme and `timestamp_utc` is opposite sign
        let req_max = sign_request(
            &secret,
            i64::MAX,
            generate_nonce_128(),
            sid,
            HelperRpcCommand::Ping,
        )
        .unwrap();
        let err = auth.authenticate(&req_max, sid, i64::MIN).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrHelperRequired);
    }
}
