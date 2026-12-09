use crate::process_guard::KillTarget;
use myenv_core::error::MyEnvError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

pub const PROTOCOL_VERSION: u32 = 1;

/// Single managed entry inside the `# BEGIN MYENV MANAGED` block of Windows `hosts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostsEntry {
    pub ip: String,
    pub hostname: String,
}

/// Strict RPC command allowlist for `myenv.exe --helper` (`ARCHITECTURE.md §3.3`).
/// Arbitrary command execution and arbitrary filesystem write primitives are structurally absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum HelperRpcCommand {
    Ping,
    WriteHostsBlock {
        entries: Vec<HostsEntry>,
    },
    InstallRootCa {
        cert_path: PathBuf,
        expected_sha256: String,
    },
    RemoveRootCa {
        thumbprint_sha256: String,
    },
    CheckRootCa {
        thumbprint_sha256: String,
    },
    ConfigureNicDns {
        interface_alias: String,
        dns_server: String,
    },
    RestoreNicDns {
        interface_alias: String,
    },
    SyncPathEnv {
        env_dir: PathBuf,
    },
    InstallShellHooks {
        scope: String,
    },
    ListPortOwners,
    GetHttpSysOwners,
    KillProcessVerified {
        target: KillTarget,
    },
    StopWindowsServiceVerified {
        service_name: String,
    },
    FlushDns,
    SetAutostart {
        enabled: bool,
        exe_path: PathBuf,
    },
    UninstallHelper {
        instance_id: String,
    },
}

/// Authenticated Named Pipe / oneshot RPC request envelope (`ARCHITECTURE.md §3.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedRpcRequest {
    pub protocol_version: u32,
    pub timestamp_utc: i64,
    pub nonce_hex: String,
    pub client_sid: String,
    pub command: HelperRpcCommand,
    pub signature_hex: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<MyEnvError>,
}

impl RpcResponse {
    pub fn success(data: Value) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn failure(err: MyEnvError) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(err),
        }
    }
}
