use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::io::{BufRead, Write};

pub const JSONRPC_VERSION: &str = "2.0";
pub const DEFAULT_MCP_ENDPOINT: &str = "http://127.0.0.1:7685/mcp";
pub const MAX_STDIO_FRAME_BYTES: usize = 4 * 1024 * 1024; // 4 MiB DoS cap

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum JsonRpcId {
    Number(i64),
    String(String),
    Null,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<JsonRpcId>,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl JsonRpcRequest {
    pub fn new(id: Option<JsonRpcId>, method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_string(),
            id,
            method: method.into(),
            params,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: JsonRpcId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

impl JsonRpcResponse {
    pub fn ok(id: JsonRpcId, result: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_string(),
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: JsonRpcId, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_string(),
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }
}

/// Configuration for the `myenv.exe --mcp-stdio` bridge connecting to local `:7685` MCP server.
#[derive(Clone, PartialEq, Eq)]
pub struct BridgeConfig {
    pub endpoint_url: String,
    pub bearer_token: String,
    pub client_name: String,
    pub allow_remote: bool,
}

impl fmt::Debug for BridgeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BridgeConfig")
            .field("endpoint_url", &self.endpoint_url)
            .field("bearer_token", &"[REDACTED]")
            .field("client_name", &self.client_name)
            .field("allow_remote", &self.allow_remote)
            .finish()
    }
}

impl BridgeConfig {
    pub fn loopback(bearer_token: impl Into<String>, client_name: impl Into<String>) -> Self {
        Self {
            endpoint_url: DEFAULT_MCP_ENDPOINT.to_string(),
            bearer_token: bearer_token.into(),
            client_name: client_name.into(),
            allow_remote: false,
        }
    }

    /// Validates endpoint loopback policy and builds strict Bearer authorization HTTP headers.
    pub fn build_auth_headers(&self) -> MyEnvResult<Vec<(String, String)>> {
        if !self.allow_remote && !is_loopback_http_url(&self.endpoint_url) {
            return Err(MyEnvError::new(
                ErrorCode::ErrMcpDenied,
                format!(
                    "MCP stdio bridge refuses non-loopback endpoint '{}' while allow_remote is false",
                    self.endpoint_url
                ),
            ));
        }

        let token = self.bearer_token.trim();
        if token.is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrMcpDenied,
                "MCP Bearer token cannot be empty",
            ));
        }
        if token.contains('\r') || token.contains('\n') || token.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrMcpDenied,
                "MCP Bearer token contains forbidden header control characters",
            ));
        }

        let client = self.client_name.trim();
        if client.contains('\r') || client.contains('\n') || client.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "MCP client name contains forbidden header control characters",
            ));
        }

        let mut headers = vec![
            ("Authorization".to_string(), format!("Bearer {token}")),
            ("Content-Type".to_string(), "application/json".to_string()),
            (
                "Accept".to_string(),
                "application/json, text/event-stream".to_string(),
            ),
        ];
        if !client.is_empty() {
            headers.push(("X-MyEnv-Mcp-Client".to_string(), client.to_string()));
        }
        Ok(headers)
    }
}

fn is_loopback_http_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let rest = match lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
    {
        Some(r) => r,
        None => return false,
    };
    let authority = rest.split('/').next().unwrap_or("");
    authority == "127.0.0.1"
        || authority.starts_with("127.0.0.1:")
        || authority == "localhost"
        || authority.starts_with("localhost:")
        || authority == "[::1]"
        || authority.starts_with("[::1]:")
}

/// Encodes a JSON-RPC message as newline-delimited JSON (MCP stdio transport spec).
pub fn encode_line<T: Serialize>(msg: &T) -> MyEnvResult<String> {
    let mut s = serde_json::to_string(msg)?;
    s.push('\n');
    Ok(s)
}

/// Decodes a single newline-delimited JSON-RPC request frame.
pub fn decode_line(line: &str) -> MyEnvResult<JsonRpcRequest> {
    if line.len() > MAX_STDIO_FRAME_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "JSON-RPC stdio frame exceeds maximum allowed size",
        ));
    }
    let req: JsonRpcRequest = serde_json::from_str(line.trim())?;
    if req.jsonrpc != JSONRPC_VERSION {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Expected jsonrpc '2.0', got '{}'", req.jsonrpc),
        ));
    }
    Ok(req)
}

/// Writes an LSP-style `Content-Length` framed JSON-RPC message.
pub fn write_content_length_frame<W: Write, T: Serialize>(
    writer: &mut W,
    msg: &T,
) -> MyEnvResult<()> {
    let body = serde_json::to_vec(msg)?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()?;
    Ok(())
}

/// Reads an LSP-style `Content-Length` framed JSON-RPC request.
pub fn read_content_length_frame<R: BufRead>(reader: &mut R) -> MyEnvResult<Option<JsonRpcRequest>> {
    let mut content_length: Option<usize> = None;
    let mut header_line = String::new();

    loop {
        header_line.clear();
        let n = reader.read_line(&mut header_line)?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = header_line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.trim().eq_ignore_ascii_case("Content-Length") {
                let len = v.trim().parse::<usize>().map_err(|_| {
                    MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        "Invalid Content-Length header value",
                    )
                })?;
                if len > MAX_STDIO_FRAME_BYTES {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        "Content-Length exceeds maximum allowed MCP stdio frame size",
                    ));
                }
                content_length = Some(len);
            }
        }
    }

    let len = content_length.ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Missing Content-Length header in stdio frame",
        )
    })?;

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    let req: JsonRpcRequest = serde_json::from_slice(&body)?;
    if req.jsonrpc != JSONRPC_VERSION {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Expected jsonrpc '2.0', got '{}'", req.jsonrpc),
        ));
    }
    Ok(Some(req))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn jsonrpc_newline_and_content_length_roundtrip() {
        let req = JsonRpcRequest::new(
            Some(JsonRpcId::Number(7)),
            "tools/list",
            Some(serde_json::json!({ "cursor": null })),
        );

        let line = encode_line(&req).unwrap();
        assert!(line.ends_with('\n'));
        let decoded = decode_line(&line).unwrap();
        assert_eq!(decoded, req);

        let mut buf = Vec::new();
        write_content_length_frame(&mut buf, &req).unwrap();
        let mut cursor = Cursor::new(buf);
        let framed = read_content_length_frame(&mut cursor).unwrap().unwrap();
        assert_eq!(framed, req);
    }

    #[test]
    fn bearer_header_builder_enforces_loopback_and_rejects_crlf_injection() {
        let cfg = BridgeConfig::loopback("tok_super_secret_123", "claude-code");
        let headers = cfg.build_auth_headers().unwrap();
        assert!(headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v == "Bearer tok_super_secret_123"));
        assert!(format!("{cfg:?}").contains("[REDACTED]"));

        // Non-loopback endpoint rejected by default
        let mut remote = BridgeConfig::loopback("tok_123", "cli");
        remote.endpoint_url = "http://192.168.1.50:7685/mcp".to_string();
        assert_eq!(
            remote.build_auth_headers().unwrap_err().code,
            ErrorCode::ErrMcpDenied
        );

        // Header injection rejected
        let crlf = BridgeConfig::loopback("tok\r\nX-Injected: evil", "cli");
        assert_eq!(
            crlf.build_auth_headers().unwrap_err().code,
            ErrorCode::ErrMcpDenied
        );
    }
}
