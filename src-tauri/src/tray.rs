use crate::AppState;
use myenv_core::config::{PrivilegeMode, Settings, TrayStyle};
use myenv_core::error::{MyEnvError, MyEnvResult};
use myenv_core::paths::MyEnvPaths;
use myenv_helper::{default_program_data_root, probe_helper_status};
use myenv_services::custom_modules::{list_custom_modules, CustomModuleRuntimeState};
use myenv_services::site_orchestrator::SiteOrchestrator;
use myenv_services::startup_groups::{
    StartupGroupManager, StartupItemType, DEFAULT_STARTUP_GROUP_ID, DEFAULT_STARTUP_GROUP_NAME,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, Rect, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const TRAY_ICON_ID: &str = "myenv-tray";
pub const TRAY_POPOVER_WINDOW_LABEL: &str = "tray-popover";
pub const MAIN_WINDOW_LABEL: &str = "main";

pub const MENU_ID_HEADER: &str = "tray_header";
pub const MENU_ID_TOGGLE_DEFAULT: &str = "tray_toggle_default_stack";
pub const MENU_ID_OPEN_DASHBOARD: &str = "tray_open_dashboard";
pub const MENU_ID_STOP_ALL: &str = "tray_stop_all";
pub const MENU_ID_QUIT: &str = "tray_quit";

/// Frozen Phase 3 IPC DTO matching `TrayServiceSummary`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayServiceSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    pub port_summary: String,
    pub running: bool,
}

/// Frozen Phase 3 IPC DTO matching `TrayStateSnapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayStateSnapshot {
    pub style: TrayStyle,
    pub default_group_id: String,
    pub default_group_name: String,
    pub master_power_on: bool,
    pub running_count: usize,
    pub total_count: usize,
    pub active_sites_count: usize,
    pub helper_status: String,
    pub services: Vec<TrayServiceSummary>,
}

/// Resolves the canonical Phase 3 IPC helper status string (`"daemon_active" | "uac_mode" | "degraded"`).
pub fn resolve_helper_status_code(settings: &Settings) -> String {
    if settings.privilege.mode == PrivilegeMode::OnDemandUac {
        return "uac_mode".to_string();
    }

    let probe = default_program_data_root()
        .ok()
        .map(|root| probe_helper_status(&root));
    match probe {
        Some(status) if status.daemon_running && status.secret_configured => {
            "daemon_active".to_string()
        }
        Some(status) if status.daemon_running => "degraded".to_string(),
        _ if settings.privilege.helper_installed => "degraded".to_string(),
        _ => "uac_mode".to_string(),
    }
}

/// Builds a live [`TrayStateSnapshot`] without spawning any WebView2 resources.
pub fn build_tray_state_snapshot(state: &AppState) -> MyEnvResult<TrayStateSnapshot> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let settings = Settings::load_from_path(&paths.settings_file())?;
    let helper_status = resolve_helper_status_code(&settings);

    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

    let groups =
        StartupGroupManager::list_groups(&db, &state.service_manager, Some(&mut supervisor))?;
    let default_group = groups
        .iter()
        .find(|g| g.is_default)
        .or_else(|| groups.first());

    let (
        default_group_id,
        default_group_name,
        mut running_count,
        mut total_count,
        group_service_ids,
    ) = match default_group {
            Some(grp) => {
                let ids: Vec<String> = grp
                    .items
                    .iter()
                    .filter(|i| i.item_type == StartupItemType::ServiceVersion)
                    .map(|i| i.target_id.clone())
                    .collect();
                (
                    grp.id.clone(),
                    grp.name.clone(),
                    grp.running_count,
                    grp.total_count,
                    ids,
                )
            }
            None => (
                DEFAULT_STARTUP_GROUP_ID.to_string(),
                DEFAULT_STARTUP_GROUP_NAME.to_string(),
                0,
                0,
                Vec::new(),
            ),
        };

    let sites = SiteOrchestrator::list_sites(&db, Some(&mut supervisor))?;
    let active_sites_count = sites.iter().filter(|s| s.enabled).count();

    let catalog = state
        .service_manager
        .list_catalog(&paths.data_dir, &mut supervisor)?;

    let mut services = Vec::new();
    if !group_service_ids.is_empty() {
        for svc_id in &group_service_ids {
            if let Some(cat) = catalog.iter().find(|c| &c.id == svc_id) {
                services.push(catalog_to_tray_summary(cat));
            }
        }
    } else {
        for cat in catalog.iter().filter(|c| c.phase2_core).take(6) {
            services.push(catalog_to_tray_summary(cat));
        }
    }

    // Surface Custom User Modules flagged `is_tray == true` in the tray snapshot (`AC-SVC-04`).
    if let Ok(custom_modules) = list_custom_modules(&db, &mut supervisor) {
        for module in custom_modules.into_iter().filter(|m| m.is_tray) {
            let running = module.runtime_state == CustomModuleRuntimeState::Running;
            let port_summary = module
                .declared_port
                .map(|p| format!(":{p}"))
                .unwrap_or_else(|| "—".to_string());
            total_count += 1;
            if running {
                running_count += 1;
            }
            services.push(TrayServiceSummary {
                id: format!("custom:{}", module.id),
                name: module.label,
                version: format!("custom ({})", module.run_mode.as_str()),
                port_summary,
                running,
            });
        }
    }

    Ok(TrayStateSnapshot {
        style: settings.tray.style,
        default_group_id,
        default_group_name,
        master_power_on: running_count > 0,
        running_count,
        total_count,
        active_sites_count,
        helper_status,
        services,
    })
}

fn catalog_to_tray_summary(
    cat: &myenv_services::service_manager::ServiceCatalogItem,
) -> TrayServiceSummary {
    let version = cat
        .active_version
        .clone()
        .unwrap_or_else(|| "not installed".to_string());
    let mut ports: Vec<u16> = cat.default_ports.values().copied().collect();
    ports.sort_unstable();
    ports.dedup();
    let port_summary = if ports.is_empty() {
        "—".to_string()
    } else {
        ports
            .iter()
            .map(|p| format!(":{p}"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    TrayServiceSummary {
        id: cat.id.clone(),
        name: cat.name.clone(),
        version,
        port_summary,
        running: cat.running,
    }
}

fn build_native_tray_menu(
    app: &AppHandle,
    snapshot: Option<&TrayStateSnapshot>,
) -> tauri::Result<Menu<tauri::Wry>> {
    let header_label = match snapshot {
        Some(s) => format!(
            "MyEnv — {} ({}/{} running)",
            s.default_group_name, s.running_count, s.total_count
        ),
        None => "MyEnv — Local Dev Environment".to_string(),
    };
    let toggle_label = match snapshot {
        Some(s) if s.master_power_on => format!("Stop {}", s.default_group_name),
        Some(s) => format!("Start {}", s.default_group_name),
        None => "Start / Stop default stack".to_string(),
    };

    let header = MenuItemBuilder::with_id(MENU_ID_HEADER, header_label)
        .enabled(false)
        .build(app)?;
    let toggle_default = MenuItemBuilder::with_id(MENU_ID_TOGGLE_DEFAULT, toggle_label).build(app)?;
    let open_dashboard =
        MenuItemBuilder::with_id(MENU_ID_OPEN_DASHBOARD, "Open Dashboard").build(app)?;
    let stop_all = MenuItemBuilder::with_id(MENU_ID_STOP_ALL, "Stop all").build(app)?;
    let quit = MenuItemBuilder::with_id(MENU_ID_QUIT, "Quit MyEnv").build(app)?;

    MenuBuilder::new(app)
        .item(&header)
        .separator()
        .item(&toggle_default)
        .item(&open_dashboard)
        .item(&stop_all)
        .separator()
        .item(&quit)
        .build()
}

/// Initializes the NFR-safe Hybrid System Tray during Tauri `setup`:
/// - Classic Native OS Tray Menu by default (`0 MB` extra WebView2 RAM).
/// - Opt-in Modern Tray Popover (`320x480`) is NEVER created at startup; it is created on-demand
///   on tray left-click and destroyed immediately on blur or toggle.
pub fn init_system_tray(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    let snapshot = build_tray_state_snapshot(&state).ok();
    let style = snapshot
        .as_ref()
        .map(|s| s.style)
        .unwrap_or(TrayStyle::Classic);

    let menu = build_native_tray_menu(app, snapshot.as_ref())?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ICON_ID)
        .tooltip("MyEnv — Local Dev Environment")
        .menu(&menu)
        .show_menu_on_left_click(style == TrayStyle::Classic)
        .on_menu_event(|app_handle, event| {
            handle_tray_menu_event(app_handle, event.id().as_ref());
        })
        .on_tray_icon_event(|tray, event| {
            handle_tray_icon_event(tray.app_handle(), event);
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    let _tray = builder.build(app)?;
    Ok(())
}

/// Refreshes native tray menu labels and left-click behavior after state or style changes.
pub fn refresh_tray_ui(app: &AppHandle, snapshot: &TrayStateSnapshot) {
    if snapshot.style == TrayStyle::Classic {
        destroy_modern_popover(app);
    }
    if let Some(tray) = app.tray_by_id(TRAY_ICON_ID) {
        let _ = tray.set_show_menu_on_left_click(snapshot.style == TrayStyle::Classic);
        if let Ok(menu) = build_native_tray_menu(app, Some(snapshot)) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

/// Destroys the opt-in `"tray-popover"` WebView2 window immediately so zero idle RAM is held.
pub fn destroy_modern_popover(app: &AppHandle) {
    if let Some(popover) = app.get_webview_window(TRAY_POPOVER_WINDOW_LABEL) {
        let _ = popover.destroy();
    }
}

/// Shows, unminimizes, and focuses the main MyEnv desktop window.
pub fn show_main_window(app: &AppHandle) {
    destroy_modern_popover(app);
    if let Some(win) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

/// Performs an explicit graceful exit: marks `quitting`, tears down popover/PTY/supervised
/// processes, checkpoints SQLite WAL, and calls `app.exit(0)`.
pub fn quit_app_gracefully(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.quitting.store(true, Ordering::SeqCst);
    destroy_modern_popover(app);
    state.shutdown_all();
    app.exit(0);
}

/// Handles `WindowEvent::CloseRequested` on `"main"` honoring `settings.tray.close_to_tray`.
pub fn handle_main_window_close_requested(app: &AppHandle, api: &tauri::CloseRequestApi) {
    let state = app.state::<AppState>();
    if state.quitting.load(Ordering::SeqCst) {
        return;
    }

    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let close_to_tray = Settings::load_from_path(&paths.settings_file())
        .map(|s| s.tray.close_to_tray)
        .unwrap_or(true);

    if close_to_tray {
        api.prevent_close();
        if let Some(win) = app.get_webview_window(MAIN_WINDOW_LABEL) {
            let _ = win.hide();
        }
    } else {
        state.quitting.store(true, Ordering::SeqCst);
        destroy_modern_popover(app);
        state.shutdown_all();
    }
}

fn handle_tray_menu_event(app: &AppHandle, menu_id: &str) {
    match menu_id {
        MENU_ID_OPEN_DASHBOARD => {
            show_main_window(app);
        }
        MENU_ID_TOGGLE_DEFAULT => {
            let app_clone = app.clone();
            tauri::async_runtime::spawn(async move {
                let state = app_clone.state::<AppState>();
                if let Ok(snap) = build_tray_state_snapshot(&state) {
                    let _ = if snap.master_power_on {
                        crate::commands::phase3::exec_startup_groups_stop(
                            &state,
                            snap.default_group_id,
                        )
                        .await
                    } else {
                        crate::commands::phase3::exec_startup_groups_start(
                            &state,
                            snap.default_group_id,
                        )
                        .await
                    };
                    if let Ok(updated) = build_tray_state_snapshot(&state) {
                        refresh_tray_ui(&app_clone, &updated);
                    }
                }
            });
        }
        MENU_ID_STOP_ALL => {
            let app_clone = app.clone();
            tauri::async_runtime::spawn(async move {
                let state = app_clone.state::<AppState>();
                let _ = crate::commands::phase3::exec_dashboard_stop_all(&state).await;
                if let Ok(updated) = build_tray_state_snapshot(&state) {
                    refresh_tray_ui(&app_clone, &updated);
                }
            });
        }
        MENU_ID_QUIT => {
            quit_app_gracefully(app);
        }
        _ => {}
    }
}

fn handle_tray_icon_event(app: &AppHandle, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        rect,
        ..
    } = event
    {
        let state = app.state::<AppState>();
        let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
        let style = Settings::load_from_path(&paths.settings_file())
            .map(|s| s.tray.style)
            .unwrap_or(TrayStyle::Classic);

        if style == TrayStyle::ModernPopover {
            toggle_modern_popover(app, Some(rect));
        }
    }
}

/// On-demand toggles the `320x480` opt-in Modern Tray Popover (`tray.html`), destroying it on
/// toggle-off or focus loss (`WindowEvent::Focused(false)`) so zero idle WebView2 RAM remains.
pub fn toggle_modern_popover(app: &AppHandle, anchor: Option<Rect>) {
    if let Some(existing) = app.get_webview_window(TRAY_POPOVER_WINDOW_LABEL) {
        let _ = existing.destroy();
        return;
    }

    let state = app.state::<AppState>();
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let [width, height] = Settings::load_from_path(&paths.settings_file())
        .map(|s| s.tray.modern_popover_size)
        .unwrap_or([320, 480]);

    let Ok(window) = WebviewWindowBuilder::new(
        app,
        TRAY_POPOVER_WINDOW_LABEL,
        WebviewUrl::App("tray.html".into()),
    )
    .title("MyEnv Tray")
    .inner_size(f64::from(width), f64::from(height))
    .decorations(false)
    .resizable(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible(true)
    .build()
    else {
        return;
    };

    if let Some(rect) = anchor {
        let (ax, ay) = match rect.position {
            tauri::Position::Physical(p) => (p.x, p.y),
            tauri::Position::Logical(l) => (l.x as i32, l.y as i32),
        };
        let target_x = (ax - (width as i32) / 2).max(8);
        let target_y = (ay - (height as i32) - 8).max(8);
        let _ = window.set_position(PhysicalPosition::new(target_x, target_y));
    }

    let app_clone = app.clone();
    window.on_window_event(move |ev| {
        if matches!(ev, WindowEvent::Focused(false)) {
            destroy_modern_popover(&app_clone);
        }
    });

    let _ = window.set_focus();
}
