use myenv_core::config::Settings;
use myenv_core::db::{verify_migration_sql, MigrationReport, MIGRATION_0001_INIT};
use myenv_core::dispatch::has_portable_flag;
use myenv_core::error::MyEnvResult;
use myenv_core::paths::{resolve_current_data_dir, MyEnvPaths, ResolvedDataDir};
use myenv_services::port_registry::{GlobalPortRegistry, PortAllocation};
use std::sync::Mutex;
use tauri::State;

/// Shared Phase 0 application state registered in Tauri v2 managed state.
pub struct AppState {
    pub resolved_paths: ResolvedDataDir,
    pub port_registry: Mutex<GlobalPortRegistry>,
}

#[tauri::command]
fn settings_get(state: State<'_, AppState>) -> MyEnvResult<Settings> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    Settings::load_from_path(&paths.settings_file())
}

#[tauri::command]
fn settings_update(state: State<'_, AppState>, settings: Settings) -> MyEnvResult<Settings> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    settings.save_atomic(&paths.settings_file())?;
    Ok(settings)
}

#[tauri::command]
fn paths_resolve(state: State<'_, AppState>) -> ResolvedDataDir {
    state.resolved_paths.clone()
}

#[tauri::command]
fn dashboard_get_port_registry(state: State<'_, AppState>) -> MyEnvResult<Vec<PortAllocation>> {
    let guard = state
        .port_registry
        .lock()
        .map_err(|_| myenv_core::MyEnvError::internal("Port registry mutex poisoned"))?;
    Ok(guard.list_allocations())
}

#[tauri::command]
fn db_verify_schema() -> MyEnvResult<MigrationReport> {
    verify_migration_sql(MIGRATION_0001_INIT)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let portable_flag = has_portable_flag(std::env::args());
    let resolved_paths = resolve_current_data_dir(portable_flag)
        .expect("Failed to resolve MyEnv DataDir (ensure it is not inside a cloud-sync folder)");

    let app_state = AppState {
        resolved_paths,
        port_registry: Mutex::new(GlobalPortRegistry::with_v1_defaults()),
    };

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            settings_get,
            settings_update,
            paths_resolve,
            dashboard_get_port_registry,
            db_verify_schema,
        ])
        .run(tauri::generate_context!())
        .expect("error while running MyEnv Tauri application");
}
