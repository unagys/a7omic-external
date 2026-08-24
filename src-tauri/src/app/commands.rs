use tauri::{Emitter, Manager};

use crate::app::notifications::{NotificationQueue, TestNotificationDto};
use crate::auth_services::{AuthControl, AuthService, AuthStateDto};
use crate::configs::{self, ConfigEntryDto};
use crate::diagnostics::{WorkspacePageDto, WorkspaceScanDto};
use crate::recorder::RecorderStateDto;
use crate::runtime::{self, GameProfileDescriptorDto, RuntimeControl};
use crate::settings::SettingsPatch;
use crate::state::{AppStateDto, GameProfile, SharedState};

#[tauri::command]
pub(crate) fn finish_v2_loading(
    window: tauri::WebviewWindow,
    dock_state: tauri::State<'_, super::windows::V2DockState>,
) -> Result<(), String> {
    super::windows::drop_v2_dock(window, dock_state.inner())
}

#[tauri::command]
pub(crate) fn finish_v2_close(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, SharedState>,
    dock_state: tauri::State<'_, super::windows::V2DockState>,
) -> Result<(), String> {
    super::windows::finish_v2_close(window, state.inner(), dock_state.inner())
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
pub(crate) fn get_auth_state(auth: tauri::State<'_, AuthControl>) -> AuthStateDto {
    auth.snapshot()
}

#[tauri::command]
pub(crate) fn sign_out(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    service: tauri::State<'_, AuthService>,
    runtime: tauri::State<'_, RuntimeControl>,
) -> AuthStateDto {
    let snapshot = service.sign_out(&app);
    let _ = runtime.eject_game();
    debug_assert_eq!(snapshot, auth.snapshot());
    snapshot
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
    let (streamproof_changed, stealth_changed) = state.update(|current| {
        let previous = current.settings.misc.stream_proof;
        let previous_stealth = current.settings.misc.stealth_mode;
        current.settings.apply(patch)?;
        Ok::<(bool, bool), String>((
            previous != current.settings.misc.stream_proof,
            previous_stealth != current.settings.misc.stealth_mode,
        ))
    })?;
    if streamproof_changed {
        crate::apply_streamproof(&app, &state);
    }
    if stealth_changed {
        crate::apply_stealth(&state);
    }
    let snapshot = state.snapshot();
    snapshot.settings.save()?;
    if streamproof_changed {
        app.emit("app://state", &snapshot)
            .map_err(|error| error.to_string())?;
    }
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
) -> Result<(), String> {
    auth.require_active()?;
    let snapshot = state.snapshot();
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
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    let selected = state.read(|current| current.selected_game);
    let profile =
        selected.ok_or_else(|| "select a game profile before loading a config".to_string())?;
    let loaded = configs::load(&name, profile)?;
    let mut settings = state.read(|current| current.settings.clone());
    loaded.apply_to(&mut settings);
    settings.save()?;
    state.update(|current| current.settings = settings);
    crate::apply_streamproof(&app, &state);
    crate::apply_stealth(&state);
    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn delete_config(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    name: String,
) -> Result<(), String> {
    auth.require_active()?;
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
) -> Result<(), String> {
    auth.require_active()?;
    let profile = state
        .read(|current| current.selected_game)
        .ok_or_else(|| "select a game profile before changing auto load".to_string())?;
    configs::set_auto_load(name.as_deref(), profile)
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
