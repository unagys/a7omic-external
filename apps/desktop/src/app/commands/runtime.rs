use super::*;
use crate::runtime::{self, GameProfileDescriptorDto, RuntimePerfDto, RuntimeTraceEventDto, UniversalStateDto};

#[tauri::command]
pub(crate) fn get_universal_state(runtime: tauri::State<'_, RuntimeControl>) -> Result<UniversalStateDto, String> {

    runtime.get_universal_state()

}

#[tauri::command]
pub(crate) fn get_runtime_performance(runtime: tauri::State<'_, RuntimeControl>) -> Result<RuntimePerfDto, String> {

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
pub(crate) fn set_menu_open(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    open: bool,
) -> Result<AppStateDto, String> {

    auth.require_active()?;

    state.update(|current| current.menu_open = open);

    if !open && let Some(window) = app.get_webview_window("main") {

        window.set_ignore_cursor_events(true).map_err(|error| error.to_string())?;
        window.hide().map_err(|error| error.to_string())?;

    }

    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot).map_err(|error| error.to_string())?;
    Ok(snapshot)

}

#[tauri::command]
pub(crate) fn scan_workspace(runtime: tauri::State<'_, RuntimeControl>) -> Result<WorkspaceScanDto, String> {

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
pub(crate) fn list_game_profiles(auth: tauri::State<'_, AuthControl>) -> Result<Vec<GameProfileDescriptorDto>, String> {

    auth.require_active()?;
    Ok(runtime::list_profiles())

}

#[tauri::command]
pub(crate) fn eject_game(runtime: tauri::State<'_, RuntimeControl>) -> Result<(), String> {

    runtime.eject_game()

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

    runtime.get_workspace_nodes(generation, parent_id.as_deref(), query.as_deref(), offset, limit)

}

#[tauri::command]
pub(crate) fn export_workspace_dump(
    runtime: tauri::State<'_, RuntimeControl>,
    generation: u64,
) -> Result<String, String> {

    runtime.export_workspace_dump(generation)

}

#[tauri::command]
pub(crate) fn shutdown(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
) {

    if let Some(luavm) = app.try_state::<crate::services::external_luavm::ExternalLuaVmControl>() {
        luavm.stop();
    }

    state.cancel();
    runtime.stop();
    app.exit(0);

}

#[tauri::command]
pub(crate) fn take_test_notifications(queue: tauri::State<'_, NotificationQueue>) -> Vec<TestNotificationDto> {

    std::mem::take(&mut *queue.tests.lock())

}

#[tauri::command]
pub(crate) fn show_notification_window(
    app: tauri::AppHandle,
    notification_id: u64,
) -> Result<crate::app::notifications::NotificationReceiptDto, String> {

    crate::app::notifications::show_window(&app, notification_id)

}

#[tauri::command]
pub(crate) fn hide_notification_window(
    app: tauri::AppHandle,
    notification_id: u64,
) -> Result<crate::app::notifications::NotificationReceiptDto, String> {

    crate::app::notifications::hide_window(&app, notification_id)

}

#[tauri::command]
pub(crate) fn resize_notification_window(
    app: tauri::AppHandle,
    notification_id: u64,
    height: f64,
) -> Result<(), String> {

    crate::app::notifications::resize_window(&app, notification_id, height)

}
