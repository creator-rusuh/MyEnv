pub mod jsonrpc;
pub mod policy;
pub mod redactor;

pub use jsonrpc::{
    decode_line, encode_line, read_content_length_frame, write_content_length_frame, BridgeConfig,
    JsonRpcError, JsonRpcId, JsonRpcRequest, JsonRpcResponse, DEFAULT_MCP_ENDPOINT,
};
pub use policy::{
    evaluate_policy_decision, validate_policy_update, ApprovalDecision, ApprovalMode,
    ApprovalOutcome, McpToolPolicy, DEFAULT_APPROVAL_TIMEOUT_SECS,
};
pub use redactor::{redact_json_secrets, redact_string_credentials, REDACTED_PLACEHOLDER};

use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};

/// Entrypoint invoked by `myenv.exe --mcp-stdio` before Tauri/WebView2 initializes.
/// Phase 6 attaches the live HTTP client forwarding JSON-RPC frames to `127.0.0.1:7685/mcp`.
pub fn run_stdio_bridge() -> MyEnvResult<i32> {
    Err(MyEnvError::new(
        ErrorCode::ErrMcpDenied,
        "MCP stdio HTTP forwarder activates in Phase 6; JSON-RPC framing, redactor, and 30s fail-closed policy contracts are ready.",
    ))
}
