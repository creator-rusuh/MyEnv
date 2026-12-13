use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::paths::validate_local_path_no_reparse;
use crate::{new_uuid_v4, utc_now_rfc3339};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// DNS configuration state for a single Windows network adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicDnsAdapter {
    pub interface_alias: String,
    pub ipv4_servers: Vec<String>,
    pub dhcp_enabled: bool,
}

/// Point-in-time snapshot of all non-loopback network adapter DNS settings captured before
/// enabling MyEnv's optional Local Wildcard DNS (`:53`), used for automatic rollback on
/// shutdown or crash recovery (`ARCHITECTURE.md §3.3 & §8.3`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicDnsSnapshot {
    pub adapters: Vec<NicDnsAdapter>,
    pub captured_at_utc: String,
}

impl NicDnsSnapshot {
    /// Captures a live read-only snapshot of current Windows NIC DNS settings.
    pub fn capture_current() -> MyEnvResult<Self> {
        let adapters = list_windows_nic_dns()?;
        Ok(Self {
            adapters,
            captured_at_utc: utc_now_rfc3339(),
        })
    }
}

/// Returns `true` if any live adapter currently points its IPv4 DNS servers to `127.0.0.1`.
pub fn any_adapter_points_to_loopback_dns(adapters: &[NicDnsAdapter]) -> bool {
    adapters.iter().any(|adapter| {
        adapter
            .ipv4_servers
            .iter()
            .any(|server| server.trim() == "127.0.0.1")
    })
}

/// Atomically persists a [`NicDnsSnapshot`] JSON file using a sibling temporary file,
/// `sync_all()`, and atomic replace. Rejects symlinks and NTFS reparse points.
pub fn save_dns_snapshot(path: &Path, snapshot: &NicDnsSnapshot) -> MyEnvResult<()> {
    validate_local_path_no_reparse(path)?;
    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "DNS snapshot path has no parent directory: {}",
                path.display()
            ),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed creating DNS snapshot directory {}",
                parent.display()
            ),
            e,
        )
    })?;
    validate_local_path_no_reparse(parent)?;

    let serialized = serde_json::to_string_pretty(snapshot)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("nic-dns-snapshot.json");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(serialized.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp DNS snapshot {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!(
                "Failed atomically replacing DNS snapshot {}",
                path.display()
            ),
            rename_err,
        ));
    }

    Ok(())
}

/// Loads a persisted [`NicDnsSnapshot`] from `path`. Returns `Ok(None)` if the file does not exist.
pub fn load_dns_snapshot(path: &Path) -> MyEnvResult<Option<NicDnsSnapshot>> {
    validate_local_path_no_reparse(path)?;
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path).map_err(|e| {
        MyEnvError::from_io(format!("Failed reading DNS snapshot {}", path.display()), e)
    })?;
    let snapshot: NicDnsSnapshot = serde_json::from_str(&raw)?;
    Ok(Some(snapshot))
}

/// Removes a persisted DNS snapshot file if present. Returns `true` if a file was removed.
pub fn clear_dns_snapshot(path: &Path) -> MyEnvResult<bool> {
    validate_local_path_no_reparse(path)?;
    if !path.exists() {
        return Ok(false);
    }
    fs::remove_file(path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed removing DNS snapshot {}", path.display()),
            e,
        )
    })?;
    Ok(true)
}

/// Enumerates Windows network adapters and their configured IPv4 DNS servers via read-only
/// Win32 `GetAdaptersAddresses` (zero PowerShell / shell spawning).
#[cfg(windows)]
pub fn list_windows_nic_dns() -> MyEnvResult<Vec<NicDnsAdapter>> {
    use std::mem::size_of;
    use std::net::Ipv4Addr;
    use std::ptr;
    use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, ERROR_SUCCESS};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST,
        GAA_FLAG_SKIP_UNICAST, IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH,
        IP_ADAPTER_DHCP_ENABLED,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN};

    let flags = GAA_FLAG_SKIP_UNICAST | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    let mut buf_len: u32 = 16 * 1024;
    let mut aligned_buf: Vec<u64>;

    // Allocate an 8-byte aligned buffer and retry up to 4 times if Windows requests more space.
    let mut attempts = 0u8;
    loop {
        let word_count = (buf_len as usize).div_ceil(size_of::<u64>()).max(1);
        aligned_buf = vec![0u64; word_count];
        buf_len = word_count
            .checked_mul(size_of::<u64>())
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| {
                MyEnvError::internal("Win32 GetAdaptersAddresses buffer length overflowed u32")
            })?;

        // SAFETY: `aligned_buf` is 8-byte aligned (>= align_of::<IP_ADAPTER_ADDRESSES_LH>()) and
        // sized to `buf_len` bytes. `GetAdaptersAddresses` is a pure read-only Win32 query.
        let status = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_UNSPEC),
                flags,
                ptr::null(),
                aligned_buf.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>(),
                &mut buf_len,
            )
        };

        if status == ERROR_SUCCESS {
            break;
        }
        if status == ERROR_NO_DATA {
            return Ok(Vec::new());
        }
        if status == ERROR_BUFFER_OVERFLOW && attempts < 4 {
            attempts += 1;
            continue;
        }

        return Err(MyEnvError::internal(format!(
            "Win32 GetAdaptersAddresses failed with error code {status}"
        )));
    }

    let mut adapters = Vec::new();
    let mut curr = aligned_buf.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();

    // SAFETY: `curr` points into `aligned_buf` populated by a successful `GetAdaptersAddresses`.
    while !curr.is_null() {
        let adapter = unsafe { &*curr };

        if adapter.IfType != IF_TYPE_SOFTWARE_LOOPBACK {
            let interface_alias = unsafe { pwstr_to_string(adapter.FriendlyName) };
            let dhcp_enabled = unsafe { (adapter.Anonymous2.Flags & IP_ADAPTER_DHCP_ENABLED) != 0 };

            let mut ipv4_servers = Vec::new();
            let mut dns_ptr = adapter.FirstDnsServerAddress;
            while !dns_ptr.is_null() {
                let dns_entry = unsafe { &*dns_ptr };
                let sa_ptr = dns_entry.Address.lpSockaddr;
                let sa_len = dns_entry.Address.iSockaddrLength;

                if !sa_ptr.is_null() && sa_len >= size_of::<SOCKADDR_IN>() as i32 {
                    let family = unsafe { ptr::read_unaligned(ptr::addr_of!((*sa_ptr).sa_family)) };
                    if family == AF_INET {
                        let sockaddr_in =
                            unsafe { ptr::read_unaligned(sa_ptr.cast::<SOCKADDR_IN>()) };
                        let octets = unsafe { sockaddr_in.sin_addr.S_un.S_un_b };
                        let ip = Ipv4Addr::new(octets.s_b1, octets.s_b2, octets.s_b3, octets.s_b4)
                            .to_string();
                        if !ipv4_servers.contains(&ip) {
                            ipv4_servers.push(ip);
                        }
                    }
                }
                dns_ptr = dns_entry.Next;
            }

            if !interface_alias.is_empty() {
                adapters.push(NicDnsAdapter {
                    interface_alias,
                    ipv4_servers,
                    dhcp_enabled,
                });
            }
        }

        curr = adapter.Next;
    }

    adapters.sort_by(|a, b| a.interface_alias.cmp(&b.interface_alias));
    Ok(adapters)
}

#[cfg(windows)]
unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    String::from_utf16_lossy(slice)
}

/// Non-Windows stub returning an empty adapter list (v2.0 macOS/Linux parity).
#[cfg(not(windows))]
pub fn list_windows_nic_dns() -> MyEnvResult<Vec<NicDnsAdapter>> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::path::PathBuf;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn dns_snapshot_atomic_save_load_overwrite_and_clear() {
        let dir =
            TempDirGuard(env::temp_dir().join(format!("myenv-nic-dns-test-{}", new_uuid_v4())));
        let snap_path = dir.0.join("nic-dns-snapshot.json");

        // Missing snapshot loads cleanly as None and clear returns false
        assert!(load_dns_snapshot(&snap_path).unwrap().is_none());
        assert!(!clear_dns_snapshot(&snap_path).unwrap());

        let snapshot = NicDnsSnapshot {
            adapters: vec![
                NicDnsAdapter {
                    interface_alias: "Ethernet".to_string(),
                    ipv4_servers: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
                    dhcp_enabled: false,
                },
                NicDnsAdapter {
                    interface_alias: "Wi-Fi".to_string(),
                    ipv4_servers: vec!["192.168.1.1".to_string()],
                    dhcp_enabled: true,
                },
            ],
            captured_at_utc: "2026-12-09T08:00:00Z".to_string(),
        };

        save_dns_snapshot(&snap_path, &snapshot).unwrap();
        let loaded = load_dns_snapshot(&snap_path).unwrap().unwrap();
        assert_eq!(loaded, snapshot);

        // Overwrite existing snapshot atomically
        let updated = NicDnsSnapshot {
            adapters: vec![NicDnsAdapter {
                interface_alias: "Ethernet".to_string(),
                ipv4_servers: vec!["9.9.9.9".to_string()],
                dhcp_enabled: false,
            }],
            captured_at_utc: "2026-12-09T08:05:00Z".to_string(),
        };
        save_dns_snapshot(&snap_path, &updated).unwrap();
        assert_eq!(load_dns_snapshot(&snap_path).unwrap().unwrap(), updated);

        // Clear removes file cleanly
        assert!(clear_dns_snapshot(&snap_path).unwrap());
        assert!(load_dns_snapshot(&snap_path).unwrap().is_none());
        assert!(!clear_dns_snapshot(&snap_path).unwrap());
    }

    #[test]
    fn live_readonly_windows_nic_dns_enumeration_succeeds_without_panicking() {
        let adapters = list_windows_nic_dns().unwrap();
        for adapter in &adapters {
            assert!(
                !adapter.interface_alias.is_empty(),
                "Interface alias must not be empty"
            );
            for server in &adapter.ipv4_servers {
                assert!(
                    server.parse::<std::net::Ipv4Addr>().is_ok(),
                    "Expected valid IPv4 DNS server address, got '{server}'"
                );
            }
        }

        let live_snapshot = NicDnsSnapshot::capture_current().unwrap();
        assert!(!live_snapshot.captured_at_utc.is_empty());
    }
}
