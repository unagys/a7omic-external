use tauri::{Emitter, Manager};

use crate::app::bootstrap_health::BootstrapHealth;
use crate::app::notifications::{NotificationQueue, TestNotificationDto};
use crate::auth_services::{AuthControl, AuthService, AuthStateDto};
use crate::configs::{self, ConfigEntryDto, ConfigImportResultDto, ConfigPreviewDto, ConfigScope};
use crate::diagnostics::{
    ExplorerRequestDto, ExplorerStateDto, WorkspacePageDto, WorkspaceScanDto,
};
use crate::recorder::RecorderStateDto;
use crate::runtime::{self, GameProfileDescriptorDto, RuntimeControl};
use crate::runtime::{RuntimePerfDto, RuntimeTraceEventDto, UniversalStateDto};
use crate::settings::SettingsPatch;
use crate::state::{AppStateDto, GameProfile, SharedState};

#[tauri::command]
pub(crate) fn get_esp_preview_avatar(
    auth: tauri::State<'_, AuthControl>,
) -> Result<Option<crate::shared::avatar_cache::AvatarPreviewDto>, String> {
    auth.require_active()?;
    Ok(crate::shared::avatar_cache::preview())
}

#[tauri::command]
pub(crate) fn get_esp_preview_scene(
    auth: tauri::State<'_, AuthControl>,
) -> Result<Option<crate::shared::esp_preview_scene::EspPreviewSceneDto>, String> {
    auth.require_active()?;
    Ok(crate::shared::esp_preview_scene::preview())
}

#[tauri::command]
pub(crate) fn finish_v2_loading(
    window: tauri::WebviewWindow,
    dock_state: tauri::State<'_, super::windows::V2DockState>,
) -> Result<(), String> {
    super::windows::drop_v2_dock(window, dock_state.inner())
}

#[tauri::command]
pub(crate) fn sync_v2_window(
    window: tauri::WebviewWindow,
    dock_state: tauri::State<'_, super::windows::V2DockState>,
    mode: String,
    width: f64,
    height: f64,
) -> Result<(), String> {
    super::windows::sync_v2_window(&window, dock_state.inner(), &mode, width, height)
}

#[tauri::command]
pub(crate) fn sync_v2_hit_regions(
    window: tauri::WebviewWindow,
    dock_state: tauri::State<'_, super::windows::V2DockState>,
    regions: Vec<super::windows::V2HitRegion>,
) -> Result<(), String> {
    super::windows::sync_v2_hit_regions(&window, dock_state.inner(), regions)
}

#[tauri::command]
pub(crate) fn get_app_state(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    Ok(state.snapshot())
}

#[tauri::command]
pub(crate) fn get_universal_state(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<UniversalStateDto, String> {
    runtime.get_universal_state()
}

#[tauri::command]
pub(crate) fn get_runtime_performance(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<RuntimePerfDto, String> {
    runtime.get_runtime_performance()
}

#[tauri::command]
pub(crate) fn get_runtime_trace(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<Vec<RuntimeTraceEventDto>, String> {
    runtime.get_runtime_trace()
}

#[tauri::command]
pub(crate) fn get_auth_state(auth: tauri::State<'_, AuthControl>) -> AuthStateDto {
    auth.snapshot()
}

#[tauri::command]
pub(crate) fn report_launch_ready(
    auth: tauri::State<'_, AuthControl>,
    health: tauri::State<'_, BootstrapHealth>,
) -> Result<bool, String> {
    auth.require_active()?;
    health.report_ready()
}

#[tauri::command]
pub(crate) fn sign_out(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    service: tauri::State<'_, AuthService>,
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<AuthStateDto, String> {
    let snapshot = service.sign_out(&app);
    let _ = runtime.eject_game();
    let snapshot = snapshot?;
    debug_assert_eq!(snapshot, auth.snapshot());
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn clear_saved_login(auth: tauri::State<'_, AuthControl>) -> Result<(), String> {
    auth.require_active()?;
    crate::saved_license::clear()
}

#[tauri::command]
pub(crate) fn clear_private_data(auth: tauri::State<'_, AuthControl>) -> Result<(), String> {
    auth.require_active()?;
    crate::saved_license::clear()?;
    let root = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())?
        .join("Fatomic")
        .join("diagnostics");
    if root.is_dir() {
        for entry in std::fs::read_dir(&root).map_err(|error| error.to_string())? {
            let path = entry.map_err(|error| error.to_string())?.path();
            if path.is_file() {
                std::fs::remove_file(path).map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn restore_saved_login(
    app: tauri::AppHandle,
    service: tauri::State<'_, AuthService>,
) -> Result<AuthStateDto, String> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.restore(&app))
        .await
        .map_err(|_| "Authentication worker failed.".to_string())?
}

#[tauri::command]
pub(crate) async fn login_with_license(
    app: tauri::AppHandle,
    service: tauri::State<'_, AuthService>,
    license: String,
) -> Result<AuthStateDto, String> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.login(&app, license))
        .await
        .map_err(|_| "Authentication worker failed.".to_string())?
}

#[tauri::command]
pub(crate) fn update_settings(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    patch: SettingsPatch,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    let current = state.read(|current| current.settings.clone());
    let mut next = current.clone();
    next.apply(patch)?;
    next.save()?;
    let streamproof_changed =
        current.application.security.stream_proof != next.application.security.stream_proof;
    let stealth_changed =
        current.application.security.stealth_mode != next.application.security.stealth_mode;
    state.replace_settings(next);
    if streamproof_changed {
        crate::apply_streamproof(&app, &state);
    }
    if stealth_changed {
        crate::apply_stealth(&state);
    }
    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn reset_settings(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    let settings = crate::settings::AppSettings::default();
    settings.save()?;
    state.replace_settings(settings);
    crate::apply_streamproof(&app, &state);
    crate::apply_stealth(&state);
    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn set_menu_open(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    open: bool,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    state.update(|current| current.menu_open = open);
    if !open && let Some(window) = app.get_webview_window("main") {
        window
            .set_ignore_cursor_events(true)
            .map_err(|error| error.to_string())?;
        window.hide().map_err(|error| error.to_string())?;
    }
    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn scan_workspace(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<WorkspaceScanDto, String> {
    runtime.scan_workspace()
}

#[tauri::command]
pub(crate) fn get_v2_explorer_state(
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExplorerRequestDto,
) -> Result<ExplorerStateDto, String> {
    runtime.explorer_state(request)
}

#[tauri::command]
pub(crate) fn rescan_game(runtime: tauri::State<'_, RuntimeControl>) -> Result<(), String> {
    runtime.rescan_game()
}

#[tauri::command]
pub(crate) fn select_game_profile(
    runtime: tauri::State<'_, RuntimeControl>,
    profile: Option<GameProfile>,
) -> Result<AppStateDto, String> {
    runtime.select_game_profile(profile)
}

#[tauri::command]
pub(crate) fn list_game_profiles(
    auth: tauri::State<'_, AuthControl>,
) -> Result<Vec<GameProfileDescriptorDto>, String> {
    auth.require_active()?;
    Ok(runtime::list_profiles())
}

#[tauri::command]
pub(crate) fn eject_game(runtime: tauri::State<'_, RuntimeControl>) -> Result<(), String> {
    runtime.eject_game()
}

#[tauri::command]
pub(crate) fn list_configs(
    auth: tauri::State<'_, AuthControl>,
) -> Result<Vec<ConfigEntryDto>, String> {
    auth.require_active()?;
    configs::list()
}

#[tauri::command]
pub(crate) fn save_config(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: String,
    scope: Option<ConfigScope>,
) -> Result<(), String> {
    auth.require_active()?;
    let snapshot = state.snapshot();
    if let Some(scope) = scope {
        return configs::save_v3(&name, scope, &snapshot.settings);
    }
    let profile = snapshot
        .selected_game
        .ok_or_else(|| "select a game profile before saving a config".to_string())?;
    configs::save(&name, profile, &snapshot.settings)
}

#[tauri::command]
pub(crate) fn load_config(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: String,
    scope: Option<ConfigScope>,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    let mut settings = state.read(|current| current.settings.clone());
    if let Some(scope) = scope {
        settings = configs::load_v3(&name, scope, &settings)?;
    } else {
        let selected = state.read(|current| current.selected_game);
        let profile =
            selected.ok_or_else(|| "select a game profile before loading a config".to_string())?;
        configs::load(&name, profile)?.apply_to(&mut settings);
    }
    settings.save()?;
    state.replace_settings(settings);
    crate::apply_streamproof(&app, &state);
    crate::apply_stealth(&state);
    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot)
        .map_err(|error| error.to_string())?;
    if snapshot.settings.application.notifications.enabled
        && snapshot.settings.application.notifications.config_applied
    {
        let label = scope
            .map(|scope| format!("{scope:?}").to_lowercase())
            .unwrap_or_else(|| "active profile".to_string());
        let _ = super::notifications::show_notice(
            &app,
            TestNotificationDto {
                title: "Configuration applied".to_string(),
                description: format!("{label} applied from {name}"),
            },
        );
    }
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn delete_config(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: String,
    scope: Option<ConfigScope>,
) -> Result<(), String> {
    auth.require_active()?;
    if let Some(scope) = scope {
        return configs::delete_v3(&name, scope);
    }
    let profile = state
        .read(|current| current.selected_game)
        .ok_or_else(|| "select a game profile before deleting a config".to_string())?;
    configs::delete(&name, profile)
}

#[tauri::command]
pub(crate) fn set_config_auto_load(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: Option<String>,
    scope: Option<ConfigScope>,
) -> Result<(), String> {
    auth.require_active()?;
    if let Some(scope) = scope {
        return configs::set_auto_load_v3(name.as_deref(), scope);
    }
    let profile = state
        .read(|current| current.selected_game)
        .ok_or_else(|| "select a game profile before changing auto load".to_string())?;
    configs::set_auto_load(name.as_deref(), profile)
}

#[tauri::command]
pub(crate) fn preview_config(
    auth: tauri::State<'_, AuthControl>,
    name: String,
    scope: ConfigScope,
) -> Result<ConfigPreviewDto, String> {
    auth.require_active()?;
    configs::preview_v3(&name, scope)
}

#[tauri::command]
pub(crate) fn import_config(
    auth: tauri::State<'_, AuthControl>,
    content: String,
    replace: bool,
) -> Result<ConfigImportResultDto, String> {
    auth.require_active()?;
    configs::import_v3(&content, replace)
}

#[tauri::command]
pub(crate) fn export_config(
    auth: tauri::State<'_, AuthControl>,
    name: String,
    scope: ConfigScope,
) -> Result<String, String> {
    auth.require_active()?;
    configs::export_v3(&name, scope)
}

#[tauri::command]
pub(crate) fn get_workspace_nodes(
    runtime: tauri::State<'_, RuntimeControl>,
    generation: u64,
    parent_id: Option<String>,
    query: Option<String>,
    offset: usize,
    limit: usize,
) -> Result<WorkspacePageDto, String> {
    runtime.get_workspace_nodes(
        generation,
        parent_id.as_deref(),
        query.as_deref(),
        offset,
        limit,
    )
}

#[tauri::command]
pub(crate) fn export_workspace_dump(
    runtime: tauri::State<'_, RuntimeControl>,
    generation: u64,
) -> Result<String, String> {
    runtime.export_workspace_dump(generation)
}

#[tauri::command]
pub(crate) fn start_gameplay_recording(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<RecorderStateDto, String> {
    runtime.start_gameplay_recording()
}

#[tauri::command]
pub(crate) fn stop_gameplay_recording(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<RecorderStateDto, String> {
    runtime.stop_gameplay_recording()
}

#[tauri::command]
pub(crate) fn get_gameplay_recorder_state(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<RecorderStateDto, String> {
    runtime.get_gameplay_recorder_state()
}

#[tauri::command]
pub(crate) fn shutdown(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
) {
    state.cancel();
    runtime.stop();
    app.exit(0);
}

#[tauri::command]
pub(crate) fn take_test_notifications(
    queue: tauri::State<'_, NotificationQueue>,
) -> Vec<TestNotificationDto> {
    std::mem::take(&mut *queue.0.lock())
}

#[tauri::command]
pub(crate) fn show_notification_window(app: tauri::AppHandle) -> Result<(), String> {
    super::notifications::show_window(app)
}

#[tauri::command]
pub(crate) fn hide_notification_window(app: tauri::AppHandle) -> Result<(), String> {
    super::notifications::hide_window(app)
}
