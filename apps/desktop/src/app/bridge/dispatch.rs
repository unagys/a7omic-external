use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::Value;
use tauri::Manager;

use super::{WebBridgeState, authorize, json_result, json_value, parse};
use super::super::commands;
use super::args::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceArgs {
    generation: u64,
    parent_id: Option<String>,
    query: Option<String>,
    offset: usize,
    limit: usize,
}

#[derive(Deserialize)]
struct GenerationArgs {
    generation: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunArgs {
    run_id: String,
}

pub(super) async fn invoke(
    State(state): State<WebBridgeState>,
    Path(command): Path<String>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> Response {

    if let Err(error) = authorize(&state, &headers) {
        return *error;
    }

    let app = state.app;

    match command.as_str() {

        "get_avatar_state"
        | "get_avatar_asset_proxy_state"
        | "start_avatar_asset_proxy"
        | "stop_avatar_asset_proxy"
        | "load_avatar"
        | "edit_avatar"
        | "cancel_avatar_load"
        | "get_avatar_native_state"
        | "apply_avatar_cache"
        | "restore_avatar" => {
            super::avatar::invoke(&app, &command, args).await
        }

        "get_external_luavm_capabilities" => json_result(commands::get_external_luavm_capabilities(app.state())),
        "get_external_luavm_state" => json_result(commands::get_external_luavm_state(app.state(), app.state())),
        "clear_external_luavm_history" => json_result(commands::clear_external_luavm_history(app.state(), app.state())),
        "get_external_luavm_ui" => {

            let args = match parse::<crate::services::external_luavm::ExternalLuaVmUiPoll>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::get_external_luavm_ui(app.state(), app.state(), args).await)

        }
        "set_external_luavm_ui" => {

            let args = match parse::<crate::services::external_luavm::ExternalLuaVmUiRequest>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::set_external_luavm_ui(app.state(), app.state(), args).await)

        }
        "submit_external_luavm_script" => {

            let args = match parse::<crate::services::external_luavm::ExternalLuaVmRunRequestDto>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::submit_external_luavm_script(app.state(), app.state(), app.state(), args).await)

        }
        "cancel_external_luavm_script" => {

            let args = match parse::<RunArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::cancel_external_luavm_script(app.state(), app.state(), args.run_id))

        }
        "list_external_luavm_scripts" => {

            let args = match parse::<crate::services::external_luavm::ExternalLuaVmScriptScanRequestDto>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::list_external_luavm_scripts(app.state(), app.state(), args).await)

        }
        "get_external_luavm_script_bytecode" | "get_external_luavm_script_hash" | "decompile_external_luavm_script" => {

            let args = match parse::<crate::services::external_luavm::ExternalLuaVmScriptRequestDto>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            match command.as_str() {

                "get_external_luavm_script_bytecode" => {
                    json_result(commands::get_external_luavm_script_bytecode(app.state(), app.state(), args).await)
                }
                "get_external_luavm_script_hash" => {
                    json_result(commands::get_external_luavm_script_hash(app.state(), app.state(), args).await)
                }
                _ => json_result(commands::decompile_external_luavm_script(app.state(), app.state(), args).await),

            }

        }
        "get_auth_state" => json_value(commands::get_auth_state(app.state())),
        "get_profile_state" => json_result(commands::get_profile_state(app.state(), app.state(), app.state()).await),
        "get_fastflag_values" => json_result(commands::get_fastflag_values(app.state(), app.state())),
        "set_input_capture" => {

            let Some(captured) = args.get("captured").and_then(Value::as_bool) else {
                return json_result::<()>(Err("captured must be a boolean".to_string()));
            };
            json_value(commands::set_input_capture(captured))

        }
        "panic_stop" => json_result(commands::panic_stop(app.clone(), app.state()).await),
        "restore_saved_login" => {
            json_result(commands::restore_saved_login(app.clone(), app.state()).await)
        }
        "login_with_license" => {

            let args = match parse::<LoginArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::login_with_license(app.clone(), app.state(), args.license).await)

        }
        "sign_out" => json_result(commands::sign_out(app.clone(), app.state(), app.state(), app.state())),
        "clear_saved_login" => json_result(commands::clear_saved_login(app.state())),
        "clear_private_data" => json_result(commands::clear_private_data(app.state())),
        "get_app_state" => json_result(commands::get_app_state(app.state(), app.state())),
        "get_esp_preview_avatar" => json_result(commands::get_esp_preview_avatar(app.state())),
        "get_esp_preview_scene" => json_result(commands::get_esp_preview_scene(app.state())),
        "get_universal_state" => json_result(commands::get_universal_state(app.state())),
        "get_runtime_performance" => json_result(commands::get_runtime_performance(app.state())),
        #[cfg(debug_assertions)]
        "get_sof_diagnostics" => json_result(app.state::<crate::runtime::RuntimeControl>().sof_diagnostics()),
        #[cfg(debug_assertions)]
        "pause_combat_input" => {

            let Some(pid) = args.get("pid").and_then(Value::as_u64).and_then(|value| u32::try_from(value).ok()) else {
                return json_result::<()>(Err("pid must be a process ID".to_string()));
            };
            let Some(generation) = args.get("generation").and_then(Value::as_str) else {
                return json_result::<()>(Err("generation must be a target generation".to_string()));
            };
            let Some(duration_ms) = args.get("duration_ms").and_then(Value::as_u64) else {
                return json_result::<()>(Err("duration_ms must be an integer".to_string()));
            };
            json_result(app.state::<crate::runtime::RuntimeControl>().pause_combat_input(
                pid,
                generation.to_string(),
                duration_ms,
            ))

        }
        "set_auto_parry_trace" => {

            let Some(enabled) = args.get("enabled").and_then(Value::as_bool) else {
                return json_result::<()>(Err("enabled must be a boolean".to_string()));
            };
            json_result(commands::set_auto_parry_trace(app.state(), enabled).await)

        }

        "get_v2_boot_state" => json_value(super::super::v2_home::get_v2_boot_state(app.state())),
        "get_v2_home_state" => json_result(
            super::super::v2_home::get_v2_home_state(app.state(), app.state(), app.state()).await,
        ),
        "get_v2_explorer_state" => super::super::web_bridge_explorer::invoke(&app, args),
        "set_v2_player_action" => {

            let args = match parse::<PlayerActionArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(super::super::v2_home::set_v2_player_action(
                app.state(),
                app.state(),
                args.action,
                args.player,
                args.enabled,
            ))

        }
        "update_v2_home_mods" => {

            let args = match parse::<PlayerModsArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(super::super::v2_home::update_v2_home_mods(app.state(), app.state(), args.patch))

        }

        "update_settings" => {

            let args = match parse::<SettingsArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::update_settings(app.clone(), app.state(), app.state(), args.patch))

        }
        "reset_settings" => json_result(commands::reset_settings(app.clone(), app.state(), app.state())),
        "set_menu_open" => {

            let args = match parse::<OpenArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::set_menu_open(app.clone(), app.state(), app.state(), args.open))

        }

        "list_game_profiles" => json_result(commands::list_game_profiles(app.state())),
        "select_game_profile" => {

            let args = match parse::<ProfileArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::select_game_profile(app.state(), args.profile))

        }
        "rescan_game" => json_result(commands::rescan_game(app.state())),
        "eject_game" => json_result(commands::eject_game(app.state())),

        "list_configs" => json_result(commands::list_configs(app.state())),
        "save_config" => {

            let args = match parse::<NameArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::save_config(app.state(), app.state(), args.name, args.scope))

        }
        "preview_config" => {

            let args = match parse::<NameArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            let Some(scope) = args.scope else {
                return (StatusCode::BAD_REQUEST, "config scope is required").into_response();
            };
            json_result(commands::preview_config(app.state(), args.name, scope))

        }
        "load_config" => {

            let args = match parse::<NameArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::load_config(app.clone(), app.state(), app.state(), args.name, args.scope))

        }
        "delete_config" => {

            let args = match parse::<NameArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::delete_config(app.state(), app.state(), args.name, args.scope))

        }
        "set_config_auto_load" => {

            let args = match parse::<AutoLoadArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::set_config_auto_load(app.state(), app.state(), args.name, args.scope))

        }
        "import_config" => {

            let args = match parse::<ImportConfigArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::import_config(app.state(), args.content, args.replace))

        }
        "export_config" => {

            let args = match parse::<NameArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            let Some(scope) = args.scope else {
                return (StatusCode::BAD_REQUEST, "config scope is required").into_response();
            };
            json_result(commands::export_config(app.state(), args.name, scope))

        }

        "scan_workspace" => json_result(commands::scan_workspace(app.state())),
        "get_workspace_nodes" => {

            let args = match parse::<WorkspaceArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::get_workspace_nodes(
                app.state(),
                args.generation,
                args.parent_id,
                args.query,
                args.offset,
                args.limit,
            ))

        }
        "export_workspace_dump" => {

            let args = match parse::<GenerationArgs>(args) {

                Ok(args) => args,
                Err(error) => return *error,

            };
            json_result(commands::export_workspace_dump(app.state(), args.generation))

        }

        "start_gameplay_recording" => json_result(commands::start_gameplay_recording(app.state())),
        "stop_gameplay_recording" => json_result(commands::stop_gameplay_recording(app.state())),
        "get_gameplay_recorder_state" => {
            json_result(commands::get_gameplay_recorder_state(app.state()))
        }

        "take_test_notifications" => json_value(commands::take_test_notifications(app.state())),
        "finish_v2_close" | "finish_v2_loading" => json_value(()),
        "shutdown" => (StatusCode::FORBIDDEN, "shutdown is only available in the desktop client").into_response(),
        _ => (StatusCode::NOT_FOUND, "unknown backend command").into_response(),

    }

}

#[cfg(test)]
#[path = "../../../tests/unit/app/bridge/tests.rs"]
mod tests;
