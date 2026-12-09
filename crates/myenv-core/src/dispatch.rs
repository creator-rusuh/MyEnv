use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use std::path::PathBuf;

/// Execution mode for the Single Multi-Call Rust Binary `myenv.exe` (`ARCHITECTURE.md §1 & §3`).
/// Parsed at the very start of `main()` before Tauri or WebView2 initializes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliMode {
    Gui,
    HelperDaemon,
    HelperOneshot { request_file: PathBuf },
    McpStdio,
}

/// Checks whether `--portable` was supplied in the invocation arguments.
pub fn has_portable_flag<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().skip(1).any(|a| a.as_ref() == "--portable")
}

/// Parses `std::env::args()` (including `argv[0]`) into a `CliMode`.
pub fn parse_cli_mode<I, S>(args: I) -> MyEnvResult<CliMode>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let items: Vec<String> = args
        .into_iter()
        .skip(1)
        .map(|s| s.as_ref().to_string())
        .collect();

    let mut is_helper = false;
    let mut is_daemon = false;
    let mut is_oneshot = false;
    let mut is_mcp_stdio = false;
    let mut request_file: Option<PathBuf> = None;

    let mut i = 0;
    while i < items.len() {
        let arg = items[i].as_str();
        match arg {
            "--helper" => is_helper = true,
            "--daemon" => is_daemon = true,
            "--oneshot" => is_oneshot = true,
            "--mcp-stdio" => is_mcp_stdio = true,
            "--request-file" => {
                let next = items.get(i + 1).ok_or_else(|| {
                    MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        "Missing path value after --request-file",
                    )
                })?;
                if next.trim().is_empty() || next.starts_with("--") {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        "Invalid or empty path supplied for --request-file",
                    ));
                }
                request_file = Some(PathBuf::from(next));
                i += 1;
            }
            other if other.starts_with("--request-file=") => {
                let value = &other["--request-file=".len()..];
                if value.trim().is_empty() {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        "Empty path supplied for --request-file=",
                    ));
                }
                request_file = Some(PathBuf::from(value));
            }
            _ => {
                // Other flags such as `--portable` or GUI startup flags are allowed in GUI mode.
            }
        }
        i += 1;
    }

    if is_helper && is_mcp_stdio {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Conflicting CLI modes: --helper and --mcp-stdio cannot be combined",
        ));
    }

    if is_mcp_stdio {
        return Ok(CliMode::McpStdio);
    }

    if is_helper {
        if is_daemon && is_oneshot {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Conflicting helper modes: --daemon and --oneshot cannot be combined",
            ));
        }
        if is_daemon {
            return Ok(CliMode::HelperDaemon);
        }
        if is_oneshot {
            let file = request_file.ok_or_else(|| {
                MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "--helper --oneshot requires --request-file <path>",
                )
            })?;
            return Ok(CliMode::HelperOneshot { request_file: file });
        }
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "--helper requires explicit --daemon or --oneshot --request-file <path>",
        ));
    }

    if is_daemon || is_oneshot || request_file.is_some() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Helper sub-flags (--daemon / --oneshot / --request-file) require --helper",
        ));
    }

    Ok(CliMode::Gui)
}

/// Dispatches execution before Tauri/WebView2 boots (`src-tauri/src/main.rs`).
pub fn dispatch_cli_mode<I, S, FH, FO, FM, FG>(
    args: I,
    on_helper_daemon: FH,
    on_helper_oneshot: FO,
    on_mcp_stdio: FM,
    on_gui: FG,
) -> MyEnvResult<i32>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    FH: FnOnce() -> MyEnvResult<i32>,
    FO: FnOnce(PathBuf) -> MyEnvResult<i32>,
    FM: FnOnce() -> MyEnvResult<i32>,
    FG: FnOnce() -> MyEnvResult<i32>,
{
    match parse_cli_mode(args)? {
        CliMode::Gui => on_gui(),
        CliMode::HelperDaemon => on_helper_daemon(),
        CliMode::HelperOneshot { request_file } => on_helper_oneshot(request_file),
        CliMode::McpStdio => on_mcp_stdio(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gui_default_and_portable_mode() {
        assert_eq!(parse_cli_mode(["myenv.exe"]).unwrap(), CliMode::Gui);
        assert_eq!(
            parse_cli_mode(["myenv.exe", "--portable"]).unwrap(),
            CliMode::Gui
        );
        assert!(has_portable_flag(["myenv.exe", "--portable"]));
        assert!(!has_portable_flag(["myenv.exe"]));
    }

    #[test]
    fn parses_helper_daemon_and_oneshot_modes() {
        assert_eq!(
            parse_cli_mode(["myenv.exe", "--helper", "--daemon"]).unwrap(),
            CliMode::HelperDaemon
        );

        assert_eq!(
            parse_cli_mode([
                "myenv.exe",
                "--helper",
                "--oneshot",
                "--request-file",
                r"C:\Temp\req.dpapi"
            ])
            .unwrap(),
            CliMode::HelperOneshot {
                request_file: PathBuf::from(r"C:\Temp\req.dpapi")
            }
        );

        assert_eq!(
            parse_cli_mode([
                "myenv.exe",
                "--helper",
                "--oneshot",
                r"--request-file=C:\Temp\req2.dpapi"
            ])
            .unwrap(),
            CliMode::HelperOneshot {
                request_file: PathBuf::from(r"C:\Temp\req2.dpapi")
            }
        );
    }

    #[test]
    fn parses_mcp_stdio_mode() {
        assert_eq!(
            parse_cli_mode(["myenv.exe", "--mcp-stdio"]).unwrap(),
            CliMode::McpStdio
        );
    }

    #[test]
    fn rejects_invalid_and_conflicting_cli_combinations() {
        assert_eq!(
            parse_cli_mode(["myenv.exe", "--helper"]).unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            parse_cli_mode(["myenv.exe", "--helper", "--oneshot"])
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            parse_cli_mode(["myenv.exe", "--helper", "--daemon", "--oneshot"])
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            parse_cli_mode(["myenv.exe", "--helper", "--mcp-stdio"])
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
    }

    #[test]
    fn dispatch_routes_only_selected_handler() {
        let exit = dispatch_cli_mode(
            ["myenv.exe", "--mcp-stdio"],
            || panic!("helper daemon should not run"),
            |_| panic!("helper oneshot should not run"),
            || Ok(42),
            || panic!("gui should not run"),
        )
        .unwrap();
        assert_eq!(exit, 42);
    }
}
