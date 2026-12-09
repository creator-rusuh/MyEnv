// Prevents an extra console window on Windows release builds in GUI mode.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use myenv_core::dispatch::dispatch_cli_mode;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Single Multi-Call Binary dispatch (`ARCHITECTURE.md §1 & §3`):
    // MUST execute before Tauri / WebView2 initializes so `--helper` and `--mcp-stdio`
    // run cleanly with minimal RAM and zero WebView2 overhead.
    let result = dispatch_cli_mode(
        args,
        || myenv_helper::run_daemon(),
        |request_file| myenv_helper::run_oneshot(&request_file),
        || myenv_mcp_stdio::run_stdio_bridge(),
        || {
            myenv_app_lib::run();
            Ok(0)
        },
    );

    match result {
        Ok(exit_code) => {
            if exit_code != 0 {
                std::process::exit(exit_code);
            }
        }
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    }
}
