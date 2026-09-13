use serde::Serialize;
use serde_json::{Map, Value};
use tauri::{Emitter, Manager};

use crate::app::bootstrap_health::BootstrapHealth;
use crate::app::notifications::{NotificationKind, NotificationQueue, TestNotificationDto};
use crate::auth_services::{AuthControl, AuthService, AuthStateDto};
use crate::configs::{self, ConfigEntryDto, ConfigImportResultDto, ConfigPreviewDto, ConfigScope};
use crate::diagnostics::{
    ExplorerRequestDto, ExplorerStateDto, OutputLog, OutputSnapshotDto, WorkspacePageDto,
    WorkspaceScanDto,
};
use crate::runtime::{self, GameProfileDescriptorDto, RuntimeControl};
use crate::runtime::{RuntimePerfDto, RuntimeTraceEventDto, UniversalStateDto};
use crate::services::external_luavm::{
    ExternalLuaVmBytecodeDto, ExternalLuaVmCapabilitiesDto, ExternalLuaVmControl,
    ExternalLuaVmDecompileDto, ExternalLuaVmHashDto, ExternalLuaVmRunDto,
    ExternalLuaVmRunRequestDto, ExternalLuaVmScriptRequestDto, ExternalLuaVmScriptScanRequestDto,
    ExternalLuaVmStateDto, ExternalLuaVmUiPoll, ExternalLuaVmUiRequest, ExternalLuaVmUiSnapshot,
    external_luavm_capabilities,
};
use crate::services::fastflags::configured_values;
use crate::services::luau_decompiler::LuauScriptScanDto;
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
pub(crate) fn get_esp_preview_frame(
    request: crate::games::universal::engine::esp_preview::EspPreviewFrameRequest,
) -> Result<crate::games::universal::engine::esp_preview::EspPreviewFrameDto, String> {
    crate::games::universal::engine::esp_preview::build(request)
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
pub(crate) fn get_output_log(
    auth: tauri::State<'_, AuthControl>,
    output: tauri::State<'_, OutputLog>,
) -> Result<OutputSnapshotDto, String> {
    auth.require_active()?;

    Ok(output.snapshot())
}

#[tauri::command]
pub(crate) fn clear_output_log(
    auth: tauri::State<'_, AuthControl>,
    output: tauri::State<'_, OutputLog>,
) -> Result<OutputSnapshotDto, String> {
    auth.require_active()?;

    Ok(output.clear())
}

#[tauri::command]
pub(crate) fn get_external_luavm_capabilities(
    auth: tauri::State<'_, AuthControl>,
) -> Result<ExternalLuaVmCapabilitiesDto, String> {
    auth.require_active()?;

    Ok(external_luavm_capabilities())
}

#[tauri::command]
pub(crate) fn get_external_luavm_state(
    auth: tauri::State<'_, AuthControl>,
    luavm: tauri::State<'_, ExternalLuaVmControl>,
) -> Result<ExternalLuaVmStateDto, String> {
    auth.require_active()?;

    Ok(luavm.snapshot())
}

#[tauri::command]
pub(crate) async fn get_external_luavm_ui(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmUiPoll,
) -> Result<ExternalLuaVmUiSnapshot, String> {
    auth.require_active()?;
    runtime.external_luavm_target(request.target_generation.clone())?;
    let snapshot = crate::services::external_luavm::wait_external_luavm_ui(&request).await;
    auth.require_active()?;
    runtime.external_luavm_target(request.target_generation)?;
    Ok(snapshot)
}

#[tauri::command]
pub(crate) fn set_external_luavm_ui(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmUiRequest,
) -> Result<(), String> {
    auth.require_active()?;
    runtime.external_luavm_target(request.target_generation.clone())?;
    crate::services::external_luavm::set_external_luavm_ui(request)
}

#[tauri::command]
pub(crate) fn submit_external_luavm_script(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    luavm: tauri::State<'_, ExternalLuaVmControl>,
    request: ExternalLuaVmRunRequestDto,
) -> Result<ExternalLuaVmRunDto, String> {
    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation.clone())?;

    luavm.submit(request, target)
}

#[tauri::command]
pub(crate) fn cancel_external_luavm_script(
    auth: tauri::State<'_, AuthControl>,
    luavm: tauri::State<'_, ExternalLuaVmControl>,
    run_id: String,
) -> Result<ExternalLuaVmRunDto, String> {
    auth.require_active()?;
    luavm.cancel(run_id.trim())
}

#[tauri::command]
pub(crate) fn clear_external_luavm_history(
    auth: tauri::State<'_, AuthControl>,
    luavm: tauri::State<'_, ExternalLuaVmControl>,
) -> Result<ExternalLuaVmStateDto, String> {
    auth.require_active()?;

    Ok(luavm.clear_history())
}

#[tauri::command]
pub(crate) async fn list_external_luavm_scripts(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmScriptScanRequestDto,
) -> Result<LuauScriptScanDto, String> {
    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation)?;
    tauri::async_runtime::spawn_blocking(move || target.scripts())
        .await
        .map_err(|error| format!("external LuaVM script scan worker failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn get_external_luavm_script_bytecode(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmScriptRequestDto,
) -> Result<ExternalLuaVmBytecodeDto, String> {
    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation)?;
    tauri::async_runtime::spawn_blocking(move || target.bytecode(&request.script_address))
        .await
        .map_err(|error| format!("external LuaVM bytecode worker failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn get_external_luavm_script_hash(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmScriptRequestDto,
) -> Result<ExternalLuaVmHashDto, String> {
    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation)?;
    tauri::async_runtime::spawn_blocking(move || target.hash(&request.script_address))
        .await
        .map_err(|error| format!("external LuaVM hash worker failed: {error}"))?
}

#[tauri::command]
pub(crate) async fn decompile_external_luavm_script(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmScriptRequestDto,
) -> Result<ExternalLuaVmDecompileDto, String> {
    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation)?;
    tauri::async_runtime::spawn_blocking(move || target.decompile(&request.script_address))
        .await
        .map_err(|error| format!("external LuaVM decompile worker failed: {error}"))?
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

mod runtime_commands {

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
    pub(crate) fn panic_stop(
        runtime: tauri::State<'_, RuntimeControl>,
    ) -> Result<AppStateDto, String> {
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
    pub(crate) fn set_camera_teleport(
        runtime: tauri::State<'_, RuntimeControl>,
        target_generation: String,
        ticket: Option<String>,
    ) -> Result<crate::runtime::session::CameraTeleportDto, String> {
        runtime.camera_teleport(ticket, target_generation)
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
                    let profile = current.selected_game.ok_or_else(|| {
                        "select a game profile before loading a config".to_string()
                    })?;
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
                    duration_ms: None,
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
        luavm: tauri::State<'_, ExternalLuaVmControl>,
    ) {
        crate::diagnostics::record_output(
            &app,
            crate::diagnostics::OutputLevel::Info,
            "app",
            "shutdown requested",
        );
        state.cancel();
        luavm.stop();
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
}
pub(crate) use runtime_commands::*;
