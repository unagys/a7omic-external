use super::*;

#[tauri::command]
pub(crate) fn set_menu_open(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    open: bool,
) -> Result<AppStateDto, String> {
    auth.require_active()?;
    state.update(|current| current.menu_open = open);
    if !open
        && let Some(window) = app.get_webview_window("main")
        && !crate::app::windows::is_v2_dock(&window)
    {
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

#[tauri::command(async)]
pub(crate) fn rescan_game(runtime: tauri::State<'_, RuntimeControl>) -> Result<(), String> {
    runtime.rescan_game()
}

#[tauri::command(async)]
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

#[tauri::command(async)]
pub(crate) fn eject_game(runtime: tauri::State<'_, RuntimeControl>) -> Result<(), String> {
    runtime.eject_game()
}

#[tauri::command(async)]
pub(crate) fn panic_stop(runtime: tauri::State<'_, RuntimeControl>) -> Result<AppStateDto, String> {
    runtime.panic_stop()
}

#[tauri::command(async)]
pub(crate) fn set_macro_action(
    runtime: tauri::State<'_, RuntimeControl>,
    action: crate::runtime::MacroAction,
    target_generation: String,
) -> Result<crate::runtime::MacroStateDto, String> {
    runtime.macro_action(action, target_generation)
}

#[tauri::command]
pub(crate) fn set_input_capture(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    captured: bool,
) -> Result<(), String> {
    auth.require_active()?;
    state.set_input_captured(captured);
    if captured {
        crate::platform::platform_input::set_input_blocked(true);
    }
    Ok(())
}

#[tauri::command(async)]
pub(crate) fn set_freecam_teleport(
    runtime: tauri::State<'_, RuntimeControl>,
    target_generation: String,
    ticket: Option<String>,
) -> Result<crate::runtime::session::FreecamTeleportDto, String> {
    runtime.freecam_teleport(ticket, target_generation)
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
    state
        .commit_settings(None, |current| {
            let mut settings = current.settings.clone();
            if let Some(scope) = scope {
                settings = configs::load_v3(&name, scope, &settings)?;
            } else {
                let profile = current
                    .selected_game
                    .ok_or_else(|| "select a game profile before loading a config".to_string())?;
                configs::load(&name, profile)?.apply_to(&mut settings);
            }
            Ok((settings, ()))
        })
        .map_err(|error| error.to_string())?;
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
        let _ = crate::app::notifications::show_notice(
            &app,
            TestNotificationDto {
                title: "Configuration applied".to_string(),
                description: format!("{label} applied from {name}"),
                kind: NotificationKind::Success,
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

#[tauri::command(async)]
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
    queue.take_tests()
}

#[tauri::command]
pub(crate) fn show_notification_window(
    app: tauri::AppHandle,
    notification_id: u64,
) -> crate::app::notifications::NotificationReceiptDto {
    crate::app::notifications::present_notice(&app, notification_id)
}

#[tauri::command]
pub(crate) fn hide_notification_window(
    app: tauri::AppHandle,
    notification_id: u64,
) -> crate::app::notifications::NotificationReceiptDto {
    crate::app::notifications::dismiss_notice(&app, notification_id)
}

#[tauri::command]
pub(crate) fn resize_notification_window(
    app: tauri::AppHandle,
    notification_id: u64,
    height: f64,
) -> Result<(), String> {
    crate::app::notifications::resize_notice(&app, notification_id, height)
}
