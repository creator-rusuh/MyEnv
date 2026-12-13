use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Canonical 30-second fail-closed MCP approval timeout (`ARCHITECTURE.md §8.1 & §9.5`).
pub const DEFAULT_APPROVAL_TIMEOUT_SECS: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    Auto,
    Confirm,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    AllowOnce,
    AlwaysAllow,
    Deny,
    Timeout,
}

/// Exact outcome values recorded in SQLite `mcp_audit_logs.approval_outcome` (`ARCHITECTURE.md §5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalOutcome {
    Auto,
    AllowOnce,
    AlwaysAllow,
    Denied,
    TimeoutDenied,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpToolPolicy {
    pub tool_name: String,
    pub is_destructive: bool,
    pub enabled: bool,
    pub approval_mode: ApprovalMode,
}

/// Validates a policy mutation before saving to `mcp_tool_policies`.
/// Destructive tools (`delete_site`, `drop_database`, etc.) cannot be set to `auto`.
pub fn validate_policy_update(policy: &McpToolPolicy) -> MyEnvResult<()> {
    if policy.is_destructive && policy.approval_mode == ApprovalMode::Auto {
        return Err(MyEnvError::new(
            ErrorCode::ErrMcpDenied,
            format!(
                "Destructive MCP tool '{}' cannot be set to 'auto' approval mode",
                policy.tool_name
            ),
        )
        .with_hint(
            "Destructive tools require explicit per-call confirmation ('confirm') or 'disabled'.",
        )
        .with_detail("tool_name", Value::String(policy.tool_name.clone())));
    }
    Ok(())
}

/// Evaluates an MCP tool invocation against the `30s` fail-closed destructive policy contract
/// (`ARCHITECTURE.md §8.1 & §9.5`):
/// - Disabled policy -> `ERR_MCP_DENIED`
/// - Destructive tool with `AlwaysAllow` -> permanently blocked (`ERR_MCP_DENIED`)
/// - Elapsed >= timeout OR missing/Timeout decision -> fail-closed `ERR_MCP_TIMEOUT_DENIED`
pub fn evaluate_policy_decision(
    policy: &McpToolPolicy,
    decision: Option<ApprovalDecision>,
    elapsed_secs: u64,
    timeout_secs: u64,
) -> MyEnvResult<ApprovalOutcome> {
    if !policy.enabled || policy.approval_mode == ApprovalMode::Disabled {
        return Err(MyEnvError::new(
            ErrorCode::ErrMcpDenied,
            format!("MCP tool '{}' is disabled by policy", policy.tool_name),
        )
        .with_detail("outcome", Value::String("disabled".to_string())));
    }

    if policy.approval_mode == ApprovalMode::Auto {
        if policy.is_destructive {
            return Err(MyEnvError::new(
                ErrorCode::ErrMcpDenied,
                format!(
                    "Refusing auto-execution of destructive MCP tool '{}'",
                    policy.tool_name
                ),
            )
            .with_detail("outcome", Value::String("denied".to_string())));
        }
        return Ok(ApprovalOutcome::Auto);
    }

    // Confirm mode: enforce fail-closed timeout window first
    let effective_timeout = if timeout_secs == 0 {
        DEFAULT_APPROVAL_TIMEOUT_SECS
    } else {
        timeout_secs
    };

    if elapsed_secs >= effective_timeout
        || matches!(decision, None | Some(ApprovalDecision::Timeout))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrMcpTimeoutDenied,
            format!(
                "MCP approval for '{}' timed out after {}s (fail-closed)",
                policy.tool_name, effective_timeout
            ),
        )
        .with_hint("Re-issue the tool call or extend the 30s countdown in the Approval Modal.")
        .with_detail("outcome", Value::String("timeout_denied".to_string())));
    }

    match decision {
        Some(ApprovalDecision::AllowOnce) => Ok(ApprovalOutcome::AllowOnce),
        Some(ApprovalDecision::AlwaysAllow) => {
            if policy.is_destructive {
                return Err(MyEnvError::new(
                    ErrorCode::ErrMcpDenied,
                    format!(
                        "'Always allow' is permanently forbidden for destructive MCP tool '{}'",
                        policy.tool_name
                    ),
                )
                .with_hint("Use 'Allow once' for destructive actions.")
                .with_detail("tool_name", Value::String(policy.tool_name.clone()))
                .with_detail("outcome", Value::String("denied".to_string())));
            }
            Ok(ApprovalOutcome::AlwaysAllow)
        }
        Some(ApprovalDecision::Deny) => Err(MyEnvError::new(
            ErrorCode::ErrMcpDenied,
            format!("User denied MCP tool '{}'", policy.tool_name),
        )
        .with_detail("outcome", Value::String("denied".to_string()))),
        None | Some(ApprovalDecision::Timeout) => unreachable!("handled above"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn destructive_policy(tool_name: &str) -> McpToolPolicy {
        McpToolPolicy {
            tool_name: tool_name.to_string(),
            is_destructive: true,
            enabled: true,
            approval_mode: ApprovalMode::Confirm,
        }
    }

    #[test]
    fn destructive_tool_blocks_always_allow_and_allows_allow_once() {
        let policy = destructive_policy("delete_site");

        let blocked = evaluate_policy_decision(
            &policy,
            Some(ApprovalDecision::AlwaysAllow),
            5,
            DEFAULT_APPROVAL_TIMEOUT_SECS,
        )
        .unwrap_err();
        assert_eq!(blocked.code, ErrorCode::ErrMcpDenied);

        let allowed = evaluate_policy_decision(
            &policy,
            Some(ApprovalDecision::AllowOnce),
            5,
            DEFAULT_APPROVAL_TIMEOUT_SECS,
        )
        .unwrap();
        assert_eq!(allowed, ApprovalOutcome::AllowOnce);
    }

    #[test]
    fn approval_fails_closed_at_30_second_timeout() {
        let policy = destructive_policy("drop_database");

        // Reaching 30s denies even if AllowOnce arrives late
        let err = evaluate_policy_decision(
            &policy,
            Some(ApprovalDecision::AllowOnce),
            30,
            DEFAULT_APPROVAL_TIMEOUT_SECS,
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrMcpTimeoutDenied);

        // No user decision -> timeout_denied
        let err_none =
            evaluate_policy_decision(&policy, None, 10, DEFAULT_APPROVAL_TIMEOUT_SECS).unwrap_err();
        assert_eq!(err_none.code, ErrorCode::ErrMcpTimeoutDenied);
    }

    #[test]
    fn non_destructive_tool_permits_always_allow_and_destructive_forbids_auto_mode() {
        let mut bad_destructive = destructive_policy("drop_database");
        bad_destructive.approval_mode = ApprovalMode::Auto;
        assert_eq!(
            validate_policy_update(&bad_destructive).unwrap_err().code,
            ErrorCode::ErrMcpDenied
        );
        assert_eq!(
            evaluate_policy_decision(&bad_destructive, None, 0, 30)
                .unwrap_err()
                .code,
            ErrorCode::ErrMcpDenied
        );

        let safe_mutating = McpToolPolicy {
            tool_name: "restart_nginx".to_string(),
            is_destructive: false,
            enabled: true,
            approval_mode: ApprovalMode::Confirm,
        };
        let outcome = evaluate_policy_decision(
            &safe_mutating,
            Some(ApprovalDecision::AlwaysAllow),
            4,
            DEFAULT_APPROVAL_TIMEOUT_SECS,
        )
        .unwrap();
        assert_eq!(outcome, ApprovalOutcome::AlwaysAllow);
    }
}
