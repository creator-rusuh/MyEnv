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

/// Scrubs ALL inline credentials from DSN URIs (`scheme://user:pass@host`) and `Bearer <token>`
/// substrings across the entire string without allowing URI userinfo matching to span across
/// whitespace or `/`.
pub fn redact_string_credentials(input: &str) -> String {
    let pass1 = redact_all_bearer_tokens(input);
    redact_all_uri_credentials(&pass1)
}

fn redact_all_bearer_tokens(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let lower = input.to_ascii_lowercase();
    let mut cursor = 0usize;

    while let Some(rel_pos) = lower[cursor..].find("bearer ") {
        let match_start = cursor + rel_pos;
        let prefix_end = match_start + "bearer ".len();
        output.push_str(&input[cursor..prefix_end]);

        // Preserve any extra horizontal spaces between `Bearer` and the token.
        let rest = &input[prefix_end..];
        let ws_len = rest
            .find(|c: char| !matches!(c, ' ' | '\t'))
            .unwrap_or(rest.len());
        let token_start = prefix_end + ws_len;
        output.push_str(&input[prefix_end..token_start]);

        let token_rest = &input[token_start..];
        let token_len = token_rest
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';'))
            .unwrap_or(token_rest.len());

        if token_len > 0 {
            output.push_str(REDACTED_PLACEHOLDER);
            cursor = token_start + token_len;
        } else {
            cursor = token_start;
        }
    }

    output.push_str(&input[cursor..]);
    output
}

fn redact_all_uri_credentials(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0usize;

    while let Some(rel_scheme) = input[cursor..].find("://") {
        let after_scheme = cursor + rel_scheme + 3;
        // Authority ends at the first `/`, `?`, `#`, whitespace, quote, or list delimiter,
        // preventing `@` from spanning across whitespace or path boundaries.
        let authority_end = input[after_scheme..]
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(c, '/' | '?' | '#' | '"' | '\'' | '<' | '>' | ',' | ';')
            })
            .map(|rel| after_scheme + rel)
            .unwrap_or(input.len());

        let authority = &input[after_scheme..authority_end];
        if let Some(at_rel) = authority.rfind('@') {
            let userinfo = &authority[..at_rel];
            if let Some(colon_rel) = userinfo.find(':') {
                let pass_start = after_scheme + colon_rel + 1;
                let at_pos = after_scheme + at_rel;
                if pass_start < at_pos {
                    output.push_str(&input[cursor..pass_start]);
                    output.push_str(REDACTED_PLACEHOLDER);
                    cursor = at_pos;
                    continue;
                }
            }
        }

        output.push_str(&input[cursor..after_scheme]);
        cursor = after_scheme;
    }

    output.push_str(&input[cursor..]);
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

    #[test]
    fn redacts_multiple_bearer_tokens_and_multiple_uris_without_spanning_whitespace_or_slash() {
        let multi_bearer =
            "Primary: Bearer first_secret_111; Secondary: bearer second_secret_222, BEARER third_secret_333";
        let scrubbed_bearer = redact_string_credentials(multi_bearer);
        assert!(!scrubbed_bearer.contains("first_secret_111"));
        assert!(!scrubbed_bearer.contains("second_secret_222"));
        assert!(!scrubbed_bearer.contains("third_secret_333"));
        assert_eq!(
            scrubbed_bearer,
            "Primary: Bearer [REDACTED]; Secondary: bearer [REDACTED], BEARER [REDACTED]"
        );

        let multi_uri = "db=mysql://root:pw_one@127.0.0.1:3306/a cache=redis://:pw_two@127.0.0.1:6379/0 pg=postgres://adm:p@ss3@127.0.0.1:5432/b";
        let scrubbed_uri = redact_string_credentials(multi_uri);
        assert!(!scrubbed_uri.contains("pw_one"));
        assert!(!scrubbed_uri.contains("pw_two"));
        assert!(!scrubbed_uri.contains("p@ss3"));
        assert_eq!(
            scrubbed_uri,
            "db=mysql://root:[REDACTED]@127.0.0.1:3306/a cache=redis://:[REDACTED]@127.0.0.1:6379/0 pg=postgres://adm:[REDACTED]@127.0.0.1:5432/b"
        );

        // Must NOT span across whitespace or '/' to match an unrelated email '@' later in the string
        let safe_url_and_email = "Docs: http://localhost:8080/guide contact dev@example.com";
        assert_eq!(
            redact_string_credentials(safe_url_and_email),
            safe_url_and_email
        );
    }
}
