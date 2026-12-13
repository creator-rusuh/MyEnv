use crate::port_registry::{GlobalPortRegistry, PortProtocol, PORT_HTTP, PORT_HTTPS};
use myenv_core::error::{MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};

mod u64_as_decimal_string {
    use serde::de::{self, Visitor};
    use serde::{Deserializer, Serializer};
    use std::fmt;

    pub fn serialize<S>(value: &u64, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&value.to_string())
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<u64, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct U64OrDecimalStringVisitor;

        impl Visitor<'_> for U64OrDecimalStringVisitor {
            type Value = u64;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an unsigned 64-bit integer or base-10 decimal string")
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(value)
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u64::try_from(value).map_err(|_| E::custom(format!("negative u64 value: {value}")))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                value
                    .trim()
                    .parse::<u64>()
                    .map_err(|_| E::custom(format!("invalid decimal u64 string: '{value}'")))
            }
        }

        deserializer.deserialize_any(U64OrDecimalStringVisitor)
    }
}

/// Live OS socket ownership snapshot returned by Win32 `GetExtendedTcpTable`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePortOwner {
    pub port: u16,
    pub protocol: PortProtocol,
    pub local_addr: String,
    pub pid: u32,
    pub process_name: String,
    #[serde(with = "u64_as_decimal_string")]
    pub start_time_ns: u64,
    pub exe_path: Option<String>,
    pub is_pid4_http_sys: bool,
    pub http_sys_suspects: Vec<String>,
}

/// Structured diagnosis when a live listening socket conflicts with a MyEnv port reservation
/// or with canonical web ports (`:80` / `:443`) held by Windows Kernel `HTTP.sys` (PID 4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortConflictDiagnosis {
    pub port: u16,
    pub expected_owner_id: Option<String>,
    pub live_owner: LivePortOwner,
    pub remediation_hint: String,
}

/// Diagnoses conflicts between live listening sockets and the active [`GlobalPortRegistry`].
///
/// Always flags `PID 4 (HTTP.sys)` listeners on ports `80`/`443` with safe remediation hints
/// (stop IIS/SSRS/WinRM/WebClient/BranchCache or shift web ports to fallback pair such as `8080/8443`),
/// and never recommends terminating PID 4.
pub fn diagnose_port_conflicts(
    registry: &GlobalPortRegistry,
    live: &[LivePortOwner],
) -> Vec<PortConflictDiagnosis> {
    let (fallback_http, fallback_https) = registry.suggest_fallback_web_ports();
    let mut diagnoses = Vec::new();

    for owner in live {
        let registered = registry.check_conflict(owner.port, owner.protocol);
        let is_web_port = owner.port == PORT_HTTP || owner.port == PORT_HTTPS;

        if registered.is_none() && !(owner.is_pid4_http_sys && is_web_port) {
            continue;
        }

        let expected_owner_id = registered
            .map(|alloc| alloc.owner_id.clone())
            .or_else(|| is_web_port.then(|| "web_server".to_string()));

        let remediation_hint = if owner.is_pid4_http_sys || owner.pid == 4 {
            if owner.http_sys_suspects.is_empty() {
                format!(
                    "Port {} is held by Windows Kernel HTTP.sys (PID 4 — never terminate PID 4). Inspect running Windows HTTP.sys consumers (W3SVC/IIS, ReportServer/SSRS, WinRM, WebClient, BranchCache) or shift MyEnv web ports to {}/{}.",
                    owner.port, fallback_http, fallback_https
                )
            } else {
                format!(
                    "Port {} is held by Windows Kernel HTTP.sys (PID 4 — never terminate PID 4). Running HTTP.sys services detected: {}. Stop the conflicting Windows service(s) or shift MyEnv web ports to {}/{}.",
                    owner.port,
                    owner.http_sys_suspects.join(", "),
                    fallback_http,
                    fallback_https
                )
            }
        } else {
            let expected_label = expected_owner_id.as_deref().unwrap_or("MyEnv service");
            if is_web_port {
                format!(
                    "Port {} is currently in use by '{}' (PID {}). Stop the conflicting process or shift '{}' to fallback ports {}/{}.",
                    owner.port,
                    owner.process_name,
                    owner.pid,
                    expected_label,
                    fallback_http,
                    fallback_https
                )
            } else {
                format!(
                    "Port {} is currently in use by '{}' (PID {}). Stop the conflicting process or reassign '{}' to another free port.",
                    owner.port, owner.process_name, owner.pid, expected_label
                )
            }
        };

        diagnoses.push(PortConflictDiagnosis {
            port: owner.port,
            expected_owner_id,
            live_owner: owner.clone(),
            remediation_hint,
        });
    }

    diagnoses.sort_by(|a, b| {
        a.port
            .cmp(&b.port)
            .then_with(|| a.live_owner.local_addr.cmp(&b.live_owner.local_addr))
            .then_with(|| a.live_owner.pid.cmp(&b.live_owner.pid))
    });

    diagnoses
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::path::Path;
    use std::ptr;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_INSUFFICIENT_BUFFER, ERROR_NOT_SUPPORTED, ERROR_NO_DATA,
        FILETIME, HANDLE, NO_ERROR,
    };
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID,
        MIB_TCPTABLE_OWNER_PID, MIB_TCP_STATE_LISTEN, TCP_TABLE_OWNER_PID_ALL,
    };
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    use windows_sys::Win32::System::Services::{
        CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatus, SC_HANDLE,
        SC_MANAGER_CONNECT, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_STATUS,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// Known Windows services that register URL prefixes with `HTTP.sys` (PID 4).
    const HTTP_SYS_SUSPECT_SERVICES: &[(&str, &str)] = &[
        ("W3SVC", "W3SVC (IIS)"),
        ("ReportServer", "ReportServer (SSRS)"),
        ("WinRM", "WinRM"),
        ("WebClient", "WebClient"),
        ("BranchCache", "BranchCache"),
    ];

    struct HandleGuard(HANDLE);

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is an owned Win32 kernel handle returned by `OpenProcess`.
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    struct ScHandleGuard(SC_HANDLE);

    impl Drop for ScHandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is an owned SCM/service handle returned by `OpenSCManagerW` or `OpenServiceW`.
                unsafe {
                    CloseServiceHandle(self.0);
                }
            }
        }
    }

    #[derive(Debug, Clone)]
    struct RawTcpListener {
        port: u16,
        local_addr: String,
        pid: u32,
    }

    #[derive(Debug, Clone)]
    struct EnrichedProcessMeta {
        process_name: String,
        start_time_ns: u64,
        exe_path: Option<String>,
        is_pid4_http_sys: bool,
        http_sys_suspects: Vec<String>,
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn filetime_to_ns(ft: FILETIME) -> u64 {
        let ticks_100ns = (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime);
        ticks_100ns.saturating_mul(100)
    }

    fn query_extended_tcp_table_raw(address_family: u32) -> MyEnvResult<Option<Vec<u64>>> {
        let mut size: u32 = 0;

        // Initial sizing query (read-only).
        // SAFETY: Passing NULL buffer with `size = 0` queries the required buffer size.
        let initial_status = unsafe {
            GetExtendedTcpTable(
                ptr::null_mut(),
                &mut size,
                1,
                address_family,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        };

        if initial_status == ERROR_NO_DATA || initial_status == ERROR_NOT_SUPPORTED {
            return Ok(None);
        }
        if initial_status != ERROR_INSUFFICIENT_BUFFER && initial_status != NO_ERROR {
            return Err(MyEnvError::internal(format!(
                "Win32 GetExtendedTcpTable (family {address_family}) sizing query failed with error {initial_status}"
            )));
        }
        if size == 0 {
            return Ok(None);
        }

        // Retry up to 4 times if active TCP sockets grow between sizing and fetch.
        for _ in 0..4 {
            let word_count = (size as usize).div_ceil(size_of::<u64>()).max(1);
            let mut allocated_bytes = word_count
                .checked_mul(size_of::<u64>())
                .and_then(|bytes| u32::try_from(bytes).ok())
                .ok_or_else(|| {
                    MyEnvError::internal(format!(
                        "Win32 GetExtendedTcpTable (family {address_family}) buffer length overflowed u32"
                    ))
                })?;
            let mut buf = vec![0u64; word_count];

            // SAFETY: `buf` is 8-byte aligned and has `allocated_bytes` writable bytes.
            let status = unsafe {
                GetExtendedTcpTable(
                    buf.as_mut_ptr().cast::<c_void>(),
                    &mut allocated_bytes,
                    1,
                    address_family,
                    TCP_TABLE_OWNER_PID_ALL,
                    0,
                )
            };

            if status == NO_ERROR {
                return Ok(Some(buf));
            }
            if status == ERROR_NO_DATA || status == ERROR_NOT_SUPPORTED {
                return Ok(None);
            }
            if status == ERROR_INSUFFICIENT_BUFFER {
                size = allocated_bytes.max(size.saturating_mul(2));
                continue;
            }

            return Err(MyEnvError::internal(format!(
                "Win32 GetExtendedTcpTable (family {address_family}) failed with error {status}"
            )));
        }

        Err(MyEnvError::internal(format!(
            "Win32 GetExtendedTcpTable (family {address_family}) exceeded buffer resize retries"
        )))
    }

    fn query_tcp_v4_listeners() -> MyEnvResult<Vec<RawTcpListener>> {
        let Some(buf) = query_extended_tcp_table_raw(u32::from(AF_INET))? else {
            return Ok(Vec::new());
        };
        let total_bytes = buf.len() * size_of::<u64>();
        if total_bytes < size_of::<u32>() {
            return Ok(Vec::new());
        }

        let base_ptr = buf.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
        // SAFETY: `buf` is 8-byte aligned and contains at least `dwNumEntries`.
        let num_entries = unsafe { (*base_ptr).dwNumEntries as usize };
        let rows_ptr = unsafe { ptr::addr_of!((*base_ptr).table).cast::<MIB_TCPROW_OWNER_PID>() };
        let header_bytes = (rows_ptr as usize).saturating_sub(base_ptr as usize);
        let max_rows = total_bytes.saturating_sub(header_bytes) / size_of::<MIB_TCPROW_OWNER_PID>();
        let count = num_entries.min(max_rows);

        let mut listeners = Vec::new();
        for idx in 0..count {
            // SAFETY: `idx < count <= max_rows`, guaranteed within `buf`.
            let row = unsafe { ptr::read_unaligned(rows_ptr.add(idx)) };
            if row.dwState != MIB_TCP_STATE_LISTEN as u32 {
                continue;
            }
            let port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
            let local_addr = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes()).to_string();
            listeners.push(RawTcpListener {
                port,
                local_addr,
                pid: row.dwOwningPid,
            });
        }
        Ok(listeners)
    }

    fn query_tcp_v6_listeners() -> MyEnvResult<Vec<RawTcpListener>> {
        let Some(buf) = query_extended_tcp_table_raw(u32::from(AF_INET6))? else {
            return Ok(Vec::new());
        };
        let total_bytes = buf.len() * size_of::<u64>();
        if total_bytes < size_of::<u32>() {
            return Ok(Vec::new());
        }

        let base_ptr = buf.as_ptr().cast::<MIB_TCP6TABLE_OWNER_PID>();
        // SAFETY: `buf` is 8-byte aligned and contains at least `dwNumEntries`.
        let num_entries = unsafe { (*base_ptr).dwNumEntries as usize };
        let rows_ptr = unsafe { ptr::addr_of!((*base_ptr).table).cast::<MIB_TCP6ROW_OWNER_PID>() };
        let header_bytes = (rows_ptr as usize).saturating_sub(base_ptr as usize);
        let max_rows =
            total_bytes.saturating_sub(header_bytes) / size_of::<MIB_TCP6ROW_OWNER_PID>();
        let count = num_entries.min(max_rows);

        let mut listeners = Vec::new();
        for idx in 0..count {
            // SAFETY: `idx < count <= max_rows`, guaranteed within `buf`.
            let row = unsafe { ptr::read_unaligned(rows_ptr.add(idx)) };
            if row.dwState != MIB_TCP_STATE_LISTEN as u32 {
                continue;
            }
            let port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
            let local_addr = Ipv6Addr::from(row.ucLocalAddr).to_string();
            listeners.push(RawTcpListener {
                port,
                local_addr,
                pid: row.dwOwningPid,
            });
        }
        Ok(listeners)
    }

    /// Read-only Win32 Service Control Manager inspection identifying currently running
    /// Windows services known to register HTTP.sys (PID 4) bindings.
    pub fn inspect_http_sys_suspects() -> Vec<String> {
        // SAFETY: Pure read-only SCM connect (`SC_MANAGER_CONNECT`).
        let scm_raw = unsafe { OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_CONNECT) };
        if scm_raw.is_null() {
            return Vec::new();
        }
        let scm = ScHandleGuard(scm_raw);

        let mut running = Vec::new();
        for &(service_name, display_label) in HTTP_SYS_SUSPECT_SERVICES {
            let wide_name = to_wide_null(service_name);
            // SAFETY: Pure read-only service status open (`SERVICE_QUERY_STATUS`).
            let svc_raw = unsafe { OpenServiceW(scm.0, wide_name.as_ptr(), SERVICE_QUERY_STATUS) };
            if svc_raw.is_null() {
                continue;
            }
            let svc = ScHandleGuard(svc_raw);
            let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
            // SAFETY: `svc.0` is an open handle with `SERVICE_QUERY_STATUS`.
            let ok = unsafe { QueryServiceStatus(svc.0, &mut status) };
            if ok != 0 && status.dwCurrentState == SERVICE_RUNNING {
                running.push(display_label.to_string());
            }
        }
        running
    }

    fn query_process_start_time_ns(handle: HANDLE) -> u64 {
        let mut creation = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut exit = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut kernel = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut user = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        // SAFETY: `handle` is valid with `PROCESS_QUERY_LIMITED_INFORMATION`.
        let ok =
            unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
        if ok != 0 {
            filetime_to_ns(creation)
        } else {
            0
        }
    }

    fn query_process_image_path(handle: HANDLE) -> Option<String> {
        let mut capacity = 1024usize;
        loop {
            let mut buf = vec![0u16; capacity];
            let mut len = u32::try_from(buf.len()).ok()?;
            // SAFETY: `handle` is valid with `PROCESS_QUERY_LIMITED_INFORMATION`, `buf` has `len` slots.
            let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
            if ok != 0 {
                let full_path = String::from_utf16_lossy(&buf[..len as usize]);
                if full_path.trim().is_empty() {
                    return None;
                }
                return Some(full_path);
            }
            let err = unsafe { GetLastError() };
            if err == ERROR_INSUFFICIENT_BUFFER && capacity < 32_768 {
                capacity *= 2;
                continue;
            }
            return None;
        }
    }

    fn enrich_pid(pid: u32, cached_http_sys: &mut Option<Vec<String>>) -> EnrichedProcessMeta {
        if pid == 4 {
            let suspects = cached_http_sys
                .get_or_insert_with(inspect_http_sys_suspects)
                .clone();
            return EnrichedProcessMeta {
                process_name: "System (HTTP.sys)".to_string(),
                start_time_ns: 0,
                exe_path: None,
                is_pid4_http_sys: true,
                http_sys_suspects: suspects,
            };
        }

        if pid == 0 {
            return EnrichedProcessMeta {
                process_name: "System Idle Process".to_string(),
                start_time_ns: 0,
                exe_path: None,
                is_pid4_http_sys: false,
                http_sys_suspects: Vec::new(),
            };
        }

        // SAFETY: Read-only limited process metadata query.
        let raw_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if raw_handle.is_null() {
            return EnrichedProcessMeta {
                process_name: format!("Protected Process (PID {pid})"),
                start_time_ns: 0,
                exe_path: None,
                is_pid4_http_sys: false,
                http_sys_suspects: Vec::new(),
            };
        }
        let guard = HandleGuard(raw_handle);

        let start_time_ns = query_process_start_time_ns(guard.0);
        let exe_path = query_process_image_path(guard.0);
        let process_name = exe_path
            .as_deref()
            .and_then(|p| Path::new(p).file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| format!("Process (PID {pid})"));

        EnrichedProcessMeta {
            process_name,
            start_time_ns,
            exe_path,
            is_pid4_http_sys: false,
            http_sys_suspects: Vec::new(),
        }
    }

    /// Inspects all live TCP listening sockets (IPv4 + IPv6) via Win32 `GetExtendedTcpTable`,
    /// enriching each PID with process creation time, executable path, and `PID 4 (HTTP.sys)`
    /// SCM service suspects.
    pub fn inspect_live_tcp_ports() -> MyEnvResult<Vec<LivePortOwner>> {
        let mut raw_listeners = query_tcp_v4_listeners()?;
        raw_listeners.extend(query_tcp_v6_listeners()?);

        let mut pid_cache: HashMap<u32, EnrichedProcessMeta> = HashMap::new();
        let mut cached_http_sys: Option<Vec<String>> = None;
        let mut owners = Vec::with_capacity(raw_listeners.len());

        for listener in raw_listeners {
            let meta = pid_cache
                .entry(listener.pid)
                .or_insert_with(|| enrich_pid(listener.pid, &mut cached_http_sys))
                .clone();

            owners.push(LivePortOwner {
                port: listener.port,
                protocol: PortProtocol::Tcp,
                local_addr: listener.local_addr,
                pid: listener.pid,
                process_name: meta.process_name,
                start_time_ns: meta.start_time_ns,
                exe_path: meta.exe_path,
                is_pid4_http_sys: meta.is_pid4_http_sys,
                http_sys_suspects: meta.http_sys_suspects,
            });
        }

        owners.sort_by(|a, b| {
            a.port
                .cmp(&b.port)
                .then_with(|| a.local_addr.cmp(&b.local_addr))
                .then_with(|| a.pid.cmp(&b.pid))
        });
        owners.dedup_by(|a, b| {
            a.port == b.port
                && a.protocol == b.protocol
                && a.local_addr == b.local_addr
                && a.pid == b.pid
        });

        Ok(owners)
    }
}

#[cfg(not(windows))]
mod win {
    use super::*;

    pub fn inspect_http_sys_suspects() -> Vec<String> {
        Vec::new()
    }

    pub fn inspect_live_tcp_ports() -> MyEnvResult<Vec<LivePortOwner>> {
        Ok(Vec::new())
    }
}

pub use win::{inspect_http_sys_suspects, inspect_live_tcp_ports};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port_registry::{PortBandTag, PortOwnerKind, PORT_MYSQL};
    use myenv_core::db::list_allocated_ports;
    use myenv_core::db::sqlite_runner::run_migrations_in_memory;
    use std::net::TcpListener;

    #[test]
    fn live_tcp_inspector_detects_ephemeral_listener_with_current_pid() {
        let listener =
            TcpListener::bind("127.0.0.1:0").expect("ephemeral loopback bind must succeed");
        let bound_port = listener.local_addr().unwrap().port();
        let current_pid = std::process::id();

        let live_ports = inspect_live_tcp_ports().expect("inspect_live_tcp_ports should succeed");
        let matched = live_ports
            .iter()
            .find(|owner| {
                owner.port == bound_port
                    && owner.pid == current_pid
                    && owner.local_addr == "127.0.0.1"
            })
            .unwrap_or_else(|| {
                panic!(
                    "Expected to find bound listener 127.0.0.1:{bound_port} for PID {current_pid} in {} live TCP rows",
                    live_ports.len()
                )
            });

        assert_eq!(matched.protocol, PortProtocol::Tcp);
        assert!(
            matched.start_time_ns > 0,
            "Expected non-zero process start_time_ns for current process"
        );
        assert!(
            matched.exe_path.is_some(),
            "Expected exe_path for current process"
        );
        assert!(
            !matched.process_name.is_empty(),
            "Expected non-empty process_name"
        );
        assert!(!matched.is_pid4_http_sys);
        assert!(matched.http_sys_suspects.is_empty());

        drop(listener);
    }

    #[test]
    fn diagnose_port_conflicts_produces_safe_pid4_http_sys_and_process_hints() {
        let registry = GlobalPortRegistry::with_v1_defaults();
        let live = vec![
            LivePortOwner {
                port: 80,
                protocol: PortProtocol::Tcp,
                local_addr: "0.0.0.0".to_string(),
                pid: 4,
                process_name: "System (HTTP.sys)".to_string(),
                start_time_ns: 0,
                exe_path: None,
                is_pid4_http_sys: true,
                http_sys_suspects: vec!["W3SVC (IIS)".to_string()],
            },
            LivePortOwner {
                port: 443,
                protocol: PortProtocol::Tcp,
                local_addr: "0.0.0.0".to_string(),
                pid: 4,
                process_name: "System (HTTP.sys)".to_string(),
                start_time_ns: 0,
                exe_path: None,
                is_pid4_http_sys: true,
                http_sys_suspects: Vec::new(),
            },
            LivePortOwner {
                port: PORT_MYSQL,
                protocol: PortProtocol::Tcp,
                local_addr: "127.0.0.1".to_string(),
                pid: 9876,
                process_name: "mysqld.exe".to_string(),
                start_time_ns: 123_456_789,
                exe_path: Some(r"C:\xampp\mysql\bin\mysqld.exe".to_string()),
                is_pid4_http_sys: false,
                http_sys_suspects: Vec::new(),
            },
            LivePortOwner {
                port: 54321,
                protocol: PortProtocol::Tcp,
                local_addr: "127.0.0.1".to_string(),
                pid: 4321,
                process_name: "unrelated.exe".to_string(),
                start_time_ns: 999,
                exe_path: None,
                is_pid4_http_sys: false,
                http_sys_suspects: Vec::new(),
            },
        ];

        let diagnoses = diagnose_port_conflicts(&registry, &live);
        assert_eq!(
            diagnoses.len(),
            3,
            "Unrelated ephemeral port 54321 should not conflict"
        );

        let d80 = diagnoses.iter().find(|d| d.port == 80).unwrap();
        assert_eq!(d80.expected_owner_id.as_deref(), Some("web_server"));
        assert!(d80.live_owner.is_pid4_http_sys);
        assert!(d80.remediation_hint.contains("never terminate PID 4"));
        assert!(d80.remediation_hint.contains("W3SVC (IIS)"));
        assert!(d80.remediation_hint.contains("8080/8443"));

        let d443 = diagnoses.iter().find(|d| d.port == 443).unwrap();
        assert_eq!(d443.expected_owner_id.as_deref(), Some("web_server"));
        assert!(d443.remediation_hint.contains("never terminate PID 4"));
        assert!(d443.remediation_hint.contains("8080/8443"));

        let d3306 = diagnoses.iter().find(|d| d.port == PORT_MYSQL).unwrap();
        assert_eq!(d3306.expected_owner_id.as_deref(), Some("mysql"));
        assert!(d3306.remediation_hint.contains("mysqld.exe"));
        assert!(d3306.remediation_hint.contains("9876"));
    }

    #[test]
    fn global_port_registry_sqlite_persistence_roundtrip_and_pruning() {
        let conn = run_migrations_in_memory().expect("in-memory SQLite migrations must succeed");
        let mut registry = GlobalPortRegistry::with_v1_defaults();
        let php_port = registry.allocate_php_fastcgi_port("8.4.5").unwrap();
        let xdebug_port = registry.allocate_php_xdebug_port("8.4.5").unwrap();
        registry
            .reserve(
                4040,
                PortProtocol::Tcp,
                PortOwnerKind::CustomModule,
                "custom-api",
                PortBandTag::Core,
                false,
            )
            .unwrap();

        let written = registry.persist_to_sqlite(&conn).unwrap();
        assert_eq!(written, registry.list_allocations().len());

        let db_rows = list_allocated_ports(&conn).unwrap();
        assert_eq!(db_rows.len(), written);
        assert!(db_rows
            .iter()
            .any(|r| r.port == php_port && r.owner_id == "php:8.4.5"));
        assert!(db_rows
            .iter()
            .any(|r| r.port == xdebug_port && r.owner_id == "php:8.4.5:xdebug"));
        assert!(db_rows
            .iter()
            .any(|r| r.port == 4040 && r.owner_id == "custom-api"));

        let loaded = GlobalPortRegistry::load_from_sqlite(&conn).unwrap();
        assert_eq!(loaded.list_allocations(), registry.list_allocations());

        // Release custom port & re-persist -> stale SQLite row must be pruned atomically
        assert_eq!(
            registry.release_owner(PortOwnerKind::CustomModule, "custom-api"),
            1
        );
        let written_after = registry.persist_to_sqlite(&conn).unwrap();
        assert_eq!(written_after, written - 1);

        let reloaded = GlobalPortRegistry::load_from_sqlite(&conn).unwrap();
        assert!(reloaded.check_conflict(4040, PortProtocol::Tcp).is_none());
        assert_eq!(reloaded.list_allocations(), registry.list_allocations());
    }

    #[test]
    fn live_port_owner_serializes_full_64bit_start_time_ns_as_decimal_string() {
        let precise_ns: u64 = 13_440_000_000_123_456_789;
        let owner = LivePortOwner {
            port: 80,
            protocol: PortProtocol::Tcp,
            local_addr: "127.0.0.1".to_string(),
            pid: 4120,
            process_name: "nginx.exe".to_string(),
            start_time_ns: precise_ns,
            exe_path: Some(r"C:\MyEnv\bin\nginx\nginx.exe".to_string()),
            is_pid4_http_sys: false,
            http_sys_suspects: Vec::new(),
        };

        let json = serde_json::to_value(&owner).expect("LivePortOwner must serialize");
        assert!(
            json["startTimeNs"].is_string(),
            "startTimeNs must serialize as a JSON string to preserve full 64-bit precision, got {:?}",
            json["startTimeNs"]
        );
        assert_eq!(json["startTimeNs"], "13440000000123456789");

        let round_tripped: LivePortOwner = serde_json::from_value(json)
            .expect("LivePortOwner must deserialize from decimal string");
        assert_eq!(round_tripped.start_time_ns, precise_ns);
        assert_eq!(round_tripped, owner);

        // Also verify u64::MAX round-trip precision and backward-compatible integer deserialization.
        let mut max_owner = owner.clone();
        max_owner.start_time_ns = u64::MAX;
        let max_json = serde_json::to_value(&max_owner).unwrap();
        assert_eq!(max_json["startTimeNs"], u64::MAX.to_string());
        let max_back: LivePortOwner = serde_json::from_value(max_json).unwrap();
        assert_eq!(max_back.start_time_ns, u64::MAX);

        let mut int_json = serde_json::to_value(&owner).unwrap();
        int_json["startTimeNs"] = serde_json::json!(987_654_321u64);
        let from_int: LivePortOwner =
            serde_json::from_value(int_json).expect("integer startTimeNs should deserialize");
        assert_eq!(from_int.start_time_ns, 987_654_321u64);

        let mut bad_json = serde_json::to_value(&owner).unwrap();
        bad_json["startTimeNs"] = serde_json::json!("not-a-u64");
        assert!(serde_json::from_value::<LivePortOwner>(bad_json).is_err());
    }
}
