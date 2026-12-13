use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;

/// All 16 canonical structured error codes defined in `docs/ARCHITECTURE.md §7.1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ErrorCode {
    #[serde(rename = "ERR_HELPER_REQUIRED")]
    ErrHelperRequired,
    #[serde(rename = "ERR_UAC_CANCELLED")]
    ErrUacCancelled,
    #[serde(rename = "ERR_PORT_IN_USE")]
    ErrPortInUse,
    #[serde(rename = "ERR_PID4_SYSTEM_PROTECTED")]
    ErrPid4SystemProtected,
    #[serde(rename = "ERR_CHECKSUM_MISMATCH")]
    ErrChecksumMismatch,
    #[serde(rename = "ERR_DOWNLOAD_FAILED")]
    ErrDownloadFailed,
    #[serde(rename = "ERR_PROCESS_START_FAILED")]
    ErrProcessStartFailed,
    #[serde(rename = "ERR_VHOST_INVALID")]
    ErrVhostInvalid,
    #[serde(rename = "ERR_CONFIG_SYNTAX_INVALID")]
    ErrConfigSyntaxInvalid,
    #[serde(rename = "ERR_PATH_OUTSIDE_ALLOWLIST")]
    ErrPathOutsideAllowlist,
    #[serde(rename = "ERR_CLOUD_SYNC_DATADIR")]
    ErrCloudSyncDatadir,
    #[serde(rename = "ERR_SHELL_INVOCATION_FORBIDDEN")]
    ErrShellInvocationForbidden,
    #[serde(rename = "ERR_DB_SNAPSHOT_FAILED")]
    ErrDbSnapshotFailed,
    #[serde(rename = "ERR_MCP_DENIED")]
    ErrMcpDenied,
    #[serde(rename = "ERR_MCP_TIMEOUT_DENIED")]
    ErrMcpTimeoutDenied,
    #[serde(rename = "ERR_INTERNAL")]
    ErrInternal,
}

impl ErrorCode {
    /// Returns every canonical error code variant for contract verification.
    pub const ALL: [ErrorCode; 16] = [
        ErrorCode::ErrHelperRequired,
        ErrorCode::ErrUacCancelled,
        ErrorCode::ErrPortInUse,
        ErrorCode::ErrPid4SystemProtected,
        ErrorCode::ErrChecksumMismatch,
        ErrorCode::ErrDownloadFailed,
        ErrorCode::ErrProcessStartFailed,
        ErrorCode::ErrVhostInvalid,
        ErrorCode::ErrConfigSyntaxInvalid,
        ErrorCode::ErrPathOutsideAllowlist,
        ErrorCode::ErrCloudSyncDatadir,
        ErrorCode::ErrShellInvocationForbidden,
        ErrorCode::ErrDbSnapshotFailed,
        ErrorCode::ErrMcpDenied,
        ErrorCode::ErrMcpTimeoutDenied,
        ErrorCode::ErrInternal,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ErrHelperRequired => "ERR_HELPER_REQUIRED",
            Self::ErrUacCancelled => "ERR_UAC_CANCELLED",
            Self::ErrPortInUse => "ERR_PORT_IN_USE",
            Self::ErrPid4SystemProtected => "ERR_PID4_SYSTEM_PROTECTED",
            Self::ErrChecksumMismatch => "ERR_CHECKSUM_MISMATCH",
            Self::ErrDownloadFailed => "ERR_DOWNLOAD_FAILED",
            Self::ErrProcessStartFailed => "ERR_PROCESS_START_FAILED",
            Self::ErrVhostInvalid => "ERR_VHOST_INVALID",
            Self::ErrConfigSyntaxInvalid => "ERR_CONFIG_SYNTAX_INVALID",
            Self::ErrPathOutsideAllowlist => "ERR_PATH_OUTSIDE_ALLOWLIST",
            Self::ErrCloudSyncDatadir => "ERR_CLOUD_SYNC_DATADIR",
            Self::ErrShellInvocationForbidden => "ERR_SHELL_INVOCATION_FORBIDDEN",
            Self::ErrDbSnapshotFailed => "ERR_DB_SNAPSHOT_FAILED",
            Self::ErrMcpDenied => "ERR_MCP_DENIED",
            Self::ErrMcpTimeoutDenied => "ERR_MCP_TIMEOUT_DENIED",
            Self::ErrInternal => "ERR_INTERNAL",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Canonical structured IPC & backend error envelope (`ARCHITECTURE.md §7.1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[error("[{code}] {message}")]
pub struct MyEnvError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Map<String, Value>>,
}

pub type MyEnvResult<T> = Result<T, MyEnvError>;

impl MyEnvError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            remediation_hint: None,
            details: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.remediation_hint = Some(hint.into());
        self
    }

    pub fn with_detail(mut self, key: impl Into<String>, value: Value) -> Self {
        self.details
            .get_or_insert_with(Map::new)
            .insert(key.into(), value);
        self
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ErrInternal, message)
    }

    pub fn from_io(context: impl Into<String>, err: std::io::Error) -> Self {
        Self::new(
            ErrorCode::ErrInternal,
            format!("{}: {}", context.into(), err),
        )
        .with_detail("io_kind", Value::String(format!("{:?}", err.kind())))
    }
}

impl From<std::io::Error> for MyEnvError {
    fn from(err: std::io::Error) -> Self {
        Self::from_io("Filesystem I/O failure", err)
    }
}

impl From<serde_json::Error> for MyEnvError {
    fn from(err: serde_json::Error) -> Self {
        Self::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("JSON serialization/parsing error: {err}"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_16_error_codes_serialize_exact_architecture_names() {
        assert_eq!(ErrorCode::ALL.len(), 16);

        let expected = [
            "ERR_HELPER_REQUIRED",
            "ERR_UAC_CANCELLED",
            "ERR_PORT_IN_USE",
            "ERR_PID4_SYSTEM_PROTECTED",
            "ERR_CHECKSUM_MISMATCH",
            "ERR_DOWNLOAD_FAILED",
            "ERR_PROCESS_START_FAILED",
            "ERR_VHOST_INVALID",
            "ERR_CONFIG_SYNTAX_INVALID",
            "ERR_PATH_OUTSIDE_ALLOWLIST",
            "ERR_CLOUD_SYNC_DATADIR",
            "ERR_SHELL_INVOCATION_FORBIDDEN",
            "ERR_DB_SNAPSHOT_FAILED",
            "ERR_MCP_DENIED",
            "ERR_MCP_TIMEOUT_DENIED",
            "ERR_INTERNAL",
        ];

        for (variant, expected_str) in ErrorCode::ALL.iter().zip(expected.iter()) {
            let serialized = serde_json::to_string(variant).unwrap();
            assert_eq!(serialized, format!("\"{expected_str}\""));
            assert_eq!(variant.as_str(), *expected_str);

            let deserialized: ErrorCode = serde_json::from_str(&serialized).unwrap();
            assert_eq!(deserialized, *variant);
        }
    }

    #[test]
    fn error_envelope_roundtrip_omits_optional_empty_fields() {
        let minimal = MyEnvError::new(
            ErrorCode::ErrPid4SystemProtected,
            "Cannot terminate PID 4 (HTTP.sys)",
        );
        let json = serde_json::to_value(&minimal).unwrap();
        assert_eq!(json["code"], "ERR_PID4_SYSTEM_PROTECTED");
        assert!(json.get("remediation_hint").is_none());
        assert!(json.get("details").is_none());

        let rich = minimal
            .with_hint("Stop IIS (W3SVC) or shift web ports to 8080/8443")
            .with_detail("pid", Value::from(4));
        let json_rich = serde_json::to_value(&rich).unwrap();
        assert_eq!(json_rich["details"]["pid"], 4);
        assert!(json_rich["remediation_hint"]
            .as_str()
            .unwrap()
            .contains("8080"));
    }
}
