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
    state: tauri::State<'_, SharedState>,
    mode: String,
    width: f64,
    height: f64,
) -> Result<(), String> {
    super::windows::sync_v2_window(&window, dock_state.inner(), state.inner(), &mode, width, height)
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
pub(crate) async fn set_auto_parry_trace(
    runtime: tauri::State<'_, RuntimeControl>,
    enabled: bool,
) -> Result<runtime::AutoParryTraceStatus, String> {
    runtime.set_auto_parry_trace(enabled).await
}

#[tauri::command]
pub(crate) fn get_auth_state(auth: tauri::State<'_, AuthControl>) -> AuthStateDto {
    auth.snapshot()
}

#[tauri::command]
pub(crate) async fn get_profile_state(
    auth: tauri::State<'_, AuthControl>,
    service: tauri::State<'_, AuthService>,
    state: tauri::State<'_, SharedState>,
) -> Result<super::profile::ProfileStateDto, String> {

    let permit = auth.permit().ok_or_else(|| "authentication is required".to_string())?;
    let hidden = state.read(|current| {
        let security = &current.settings.application.security;
        security.streamer_mode || security.hide_account_details
    });
    let license_key = if hidden {
        None
    } else {
        let service = service.inner().clone();
        tauri::async_runtime::spawn_blocking(move || service.profile_license())
            .await
            .map_err(|_| "Profile worker failed.".to_string())?
    };
    let profile = auth.profile_for_epoch(permit.epoch())?;
    let session_since_s = auth.session_since_s();
    let security = state.read(|current| current.settings.application.security.clone());
    if !permit.is_valid() {
        return Err("authentication is required".to_string());
    }
    Ok(super::profile::profile_state(session_since_s, license_key, profile.as_ref(), &security))

}

#[tauri::command]
pub(crate) fn get_fastflag_values(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {

    auth.require_active()?;
    fflags::configured_fastflag_values(state.inner())

}

#[tauri::command]
pub(crate) fn set_input_capture(captured: bool) {

    super::shortcut_capture::set_input_captured(captured);

}

#[tauri::command]
pub(crate) async fn panic_stop(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
) -> Result<(), String> {

    auth.require_active()?;
    let was_active = app.state::<SharedState>().read(|current| {
        current.connection == crate::state::ConnectionStatus::Attached || current.selected_game.is_some()
    });
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        app.state::<RuntimeControl>().eject_game()?;
        confirm_panic_stop(&app, &app.state::<SharedState>(), was_active);
        Ok(())
    })
    .await
    .map_err(|_| "Panic stop worker failed.".to_string())?

}

pub(crate) fn confirm_panic_stop(app: &tauri::AppHandle, state: &SharedState, was_active: bool) {

    if state.update(|current| current.confirm_panic_stop(was_active)) {
        let _ = app.emit("app://state", state.snapshot());
    }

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

#[path = "commands/runtime.rs"]
mod runtime_commands;
pub(crate) use runtime_commands::*;

#[path = "commands/fflags.rs"]
mod fflags;
