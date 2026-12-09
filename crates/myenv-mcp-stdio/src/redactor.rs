use serde_json::{Map, Value};

pub const REDACTED_PLACEHOLDER: &str = "[REDACTED]";

/// Sensitive JSON field name tokens masked automatically in MCP payloads and `mcp_audit_logs`
/// (`ARCHITECTURE.md §8.1 & §9.5`).
const SENSITIVE_KEY_TOKENS: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "token",
    "secret",
    "api_key",
    "apikey",
    "api-key",
    "dsn",
    "database_url",
    "connection_string",
    "authorization",
    "private_key",
    "signing_key",
    "credential",
    "cookie",
];

/// Recursively clones a JSON value while masking sensitive fields (`password`, `token`,
/// `secret`, `api_key`, `dsn`, etc.) and scrubbing inline URI/Bearer credentials in strings.
pub fn redact_json_secrets(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                if is_sensitive_key(k) {
                    out.insert(k.clone(), Value::String(REDACTED_PLACEHOLDER.to_string()));
                } else {
                    out.insert(k.clone(), redact_json_secrets(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_json_secrets).collect()),
        Value::String(s) => Value::String(redact_string_credentials(s)),
        other => other.clone(),
    }
}

fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    SENSITIVE_KEY_TOKENS
        .iter()
        .any(|token| lower == *token || lower.contains(token))
}

/// Scrubs inline credentials from DSN URIs (`scheme://user:pass@host`) and `Bearer <token>` strings.
pub fn redact_string_credentials(input: &str) -> String {
    let mut output = input.to_string();

    // Scrub `Bearer <token>` substrings (case-insensitive prefix)
    let lower = output.to_ascii_lowercase();
    if let Some(pos) = lower.find("bearer ") {
        let token_start = pos + "bearer ".len();
        let token_end = output[token_start..]
            .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
            .map(|rel| token_start + rel)
            .unwrap_or(output.len());
        if token_end > token_start {
            output.replace_range(token_start..token_end, REDACTED_PLACEHOLDER);
        }
    }

    // Scrub `scheme://user:password@host` URI credentials
    if let Some(scheme_pos) = output.find("://") {
        let after_scheme = scheme_pos + 3;
        if let Some(at_rel) = output[after_scheme..].find('@') {
            let at_pos = after_scheme + at_rel;
            let userinfo = &output[after_scheme..at_pos];
            if let Some(colon_rel) = userinfo.find(':') {
                let pass_start = after_scheme + colon_rel + 1;
                if pass_start < at_pos {
                    output.replace_range(pass_start..at_pos, REDACTED_PLACEHOLDER);
                }
            }
        }
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redacts_nested_secret_keys_and_inline_dsn_credentials() {
        let payload = json!({
            "site": "shop.test",
            "password": "super-secret-db-pass",
            "auth": {
                "access_token": "ghp_1234567890",
                "client_secret": "s3cr3t",
                "api_key": "sk-live-999",
                "dsn": "mysql://root:my_pw@127.0.0.1:3306/shop",
                "public_name": "shop"
            },
            "notes": [
                "Connect via postgres://admin:topsecret@127.0.0.1:5432/app",
                "Header: Bearer abcdef123456"
            ]
        });

        let redacted = redact_json_secrets(&payload);
        assert_eq!(redacted["site"], "shop.test");
        assert_eq!(redacted["password"], REDACTED_PLACEHOLDER);
        assert_eq!(redacted["auth"]["access_token"], REDACTED_PLACEHOLDER);
        assert_eq!(redacted["auth"]["client_secret"], REDACTED_PLACEHOLDER);
        assert_eq!(redacted["auth"]["api_key"], REDACTED_PLACEHOLDER);
        assert_eq!(redacted["auth"]["dsn"], REDACTED_PLACEHOLDER);
        assert_eq!(redacted["auth"]["public_name"], "shop");

        let note0 = redacted["notes"][0].as_str().unwrap();
        assert!(!note0.contains("topsecret"));
        assert!(note0.contains("postgres://admin:[REDACTED]@127.0.0.1:5432/app"));

        let note1 = redacted["notes"][1].as_str().unwrap();
        assert!(!note1.contains("abcdef123456"));
        assert!(note1.contains("Bearer [REDACTED]"));
    }
}
