use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{Emitter, Manager};

use crate::app::bootstrap_health::BootstrapHealth;
use crate::app::notifications::{NotificationKind, NotificationQueue, TestNotificationDto};
use crate::auth_services::{AuthControl, AuthService, AuthStateDto};
use crate::configs::{self, ConfigEntryDto, ConfigImportResultDto, ConfigPreviewDto, ConfigScope};
use crate::diagnostics::{
    ExplorerRequestDto, ExplorerStateDto, WorkspacePageDto, WorkspaceScanDto,
};
use crate::runtime::{self, GameProfileDescriptorDto, RuntimeControl};
use crate::runtime::{RuntimePerfDto, RuntimeTraceEventDto, UniversalStateDto};
use crate::services::fastflags::configured_values;
use crate::settings::SettingsPatch;
use crate::state::{AppStateDto, GameProfile, SharedState};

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
pub(crate) fn get_fastflag_values(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<Map<String, Value>, String> {
    auth.require_active()?;
    let settings = state.read(|current| current.settings.universal.fastflags.as_fastflags());

    configured_values(&settings)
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

#[derive(Serialize)]
pub(crate) struct ProfileStateDto {
    active_since_s: Option<String>,
    discord_username: Option<String>,
    license_key: Option<String>,
}

#[tauri::command]
pub(crate) fn get_profile_state(
    auth: tauri::State<'_, AuthControl>,
) -> Result<ProfileStateDto, String> {
    auth.require_active()?;
    let license_key = crate::saved_license::load()?.map(|value| value.to_string());
    let discord_username = std::env::var("A7OMIC_DISCORD_USERNAME")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    Ok(ProfileStateDto {
        active_since_s: auth.active_since_s(),
        discord_username,
        license_key,
    })
}

#[tauri::command]
pub(crate) fn report_launch_ready(
    auth: tauri::State<'_, AuthControl>,
    health: tauri::State<'_, BootstrapHealth>,
) -> Result<bool, String> {
    auth.require_active()?;
    health.report_ready()
}

#[tauri::command(async)]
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
        .join("A7OMIC")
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
    let (_, (streamproof_changed, stealth_changed)) = state
        .commit_settings(None, |current| {
            let mut next = current.settings.clone();
            next.apply(patch)?;
            let streamproof_changed = current.settings.application.security.stream_proof
                != next.application.security.stream_proof;
            let stealth_changed = current.settings.application.security.stealth_mode
                != next.application.security.stealth_mode;
            Ok((next, (streamproof_changed, stealth_changed)))
        })
        .map_err(|error| error.to_string())?;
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
    state
        .commit_settings(None, |_| Ok((crate::settings::AppSettings::default(), ())))
        .map_err(|error| error.to_string())?;
    crate::apply_streamproof(&app, &state);
    crate::apply_stealth(&state);
    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot)
        .map_err(|error| error.to_string())?;
    Ok(snapshot)
}

#[path = "commands/runtime_commands.rs"]
mod runtime_commands;
pub(crate) use runtime_commands::*;
