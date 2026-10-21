use tauri::{Emitter, Manager};

use crate::app::bootstrap_health::BootstrapHealth;
use crate::app::notifications::{NotificationQueue, TestNotificationDto};
use crate::auth_services::AuthControl;
use crate::diagnostics::{ExplorerRequestDto, ExplorerStateDto, WorkspacePageDto, WorkspaceScanDto};
use crate::runtime::RuntimeControl;
use crate::state::{AppStateDto, GameProfile, SharedState};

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
) -> Result<serde_json::Map<String, serde_json::Value>, String> {

    auth.require_active()?;
    crate::runtime::configured_fastflag_values(state.inner())

}

#[tauri::command]
pub(crate) fn set_input_capture(captured: bool) {

    super::shortcut_capture::set_input_captured(captured);

}

#[tauri::command]
pub(crate) async fn panic_stop(app: tauri::AppHandle, auth: tauri::State<'_, AuthControl>) -> Result<(), String> {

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

mod auth;
pub(crate) use auth::*;

#[path = "runtime.rs"]
mod runtime_commands;
pub(crate) use runtime_commands::*;

mod preview;
pub(crate) use preview::*;

mod avatar;
pub(crate) use avatar::*;

mod config;
pub(crate) use config::*;

mod recording;
pub(crate) use recording::*;

mod settings;
pub(crate) use settings::*;

mod window;
pub(crate) use window::*;

mod luavm;
pub(crate) use luavm::*;
