use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use p256::elliptic_curve::rand_core::{OsRng, RngCore};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::Manager;

use super::commands;
use super::v2_home::V2PlayerSelectorDto;
use crate::configs::ConfigScope;
use crate::services::external_luavm::{
    ExternalLuaVmRunRequestDto, ExternalLuaVmScriptRequestDto, ExternalLuaVmScriptScanRequestDto,
    ExternalLuaVmUiPoll, ExternalLuaVmUiRequest,
};
use crate::settings::{PlayerModsPatch, SettingsPatch};
use crate::state::GameProfile;

#[cfg(debug_assertions)]
const __web_bridge_port: u16 = 1112;
#[cfg(not(debug_assertions))]
const __web_bridge_port: u16 = 1111;

#[derive(Clone)]
struct WebBridgeState {
    app: tauri::AppHandle,
    token: String,
}

#[derive(Serialize)]
struct BridgeHealth {
    mode: &'static str,
    port: u16,
    token: String,
}

#[derive(Deserialize)]
struct LoginArgs {
    license: String,
}

#[derive(Deserialize)]
struct OpenArgs {
    open: bool,
}

#[derive(Deserialize)]
struct ProfileArgs {
    profile: Option<GameProfile>,
}

#[derive(Deserialize)]
struct SettingsArgs {
    patch: SettingsPatch,
}

#[derive(Deserialize)]
struct EspPreviewFrameArgs {
    request: crate::games::universal::engine::esp_preview::EspPreviewFrameRequest,
}

#[derive(Deserialize)]
struct PlayerActionArgs {
    action: String,
    player: V2PlayerSelectorDto,
    enabled: bool,
}

#[derive(Deserialize)]
struct PlayerModsArgs {
    patch: PlayerModsPatch,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerListArgs {
    target_generation: String,
    cursor: Option<String>,
    sort_order: Option<String>,
    exclude_full_games: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerLaunchArgs {
    target_generation: String,
    server_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WaypointSaveArgs {
    target_generation: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WaypointDeleteArgs {
    waypoint_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WaypointTeleportArgs {
    target_generation: String,
    waypoint_id: String,
    ticket: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomTeamSaveArgs {
    team_id: Option<String>,
    name: String,
    allied: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomTeamDeleteArgs {
    team_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CustomTeamMemberArgs {
    team_id: String,
    player: V2PlayerSelectorDto,
    enabled: bool,
}

#[derive(Deserialize)]
struct NameArgs {
    name: String,
    #[serde(default)]
    scope: Option<ConfigScope>,
}

#[derive(Deserialize)]
struct AutoLoadArgs {
    name: Option<String>,
    #[serde(default)]
    scope: Option<ConfigScope>,
}

#[derive(Deserialize)]
struct ImportConfigArgs {
    content: String,
    #[serde(default)]
    replace: bool,
}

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
struct LuaVmRunArgs {
    run_id: String,
}

pub(crate) fn start_web_bridge(app: tauri::AppHandle) -> Result<(), String> {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let state = WebBridgeState {
        app,
        token: base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes),
    };
    let router = Router::new()
        .route("/", get(root))
        .route("/api/health", get(health))
        .route("/api/invoke/{command}", post(invoke))
        .route("/logs", get(logs))
        .route("/logs.txt", get(logs))
        .fallback(get(asset))
        .with_state(state);
    let address = format!("127.0.0.1:{__web_bridge_port}");
    let listener = tauri::async_runtime::block_on(tokio::net::TcpListener::bind(&address))
        .map_err(|error| format!("web bridge failed to bind {address}: {error}"))?;

    tauri::async_runtime::spawn(async move {
        if let Err(error) = axum::serve(listener, router).await {
            eprintln!("web bridge stopped: {error}");
        }
    });
    Ok(())
}

async fn root() -> Redirect {
    Redirect::temporary("/template")
}

async fn health(State(state): State<WebBridgeState>) -> Json<BridgeHealth> {
    Json(BridgeHealth {
        mode: "local",
        port: __web_bridge_port,
        token: state.token,
    })
}

async fn invoke(
    State(state): State<WebBridgeState>,
    Path(command): Path<String>,
    headers: HeaderMap,
    Json(args): Json<Value>,
) -> Response {
    if let Err(error) = authorize(&state, &headers, &command) {
        return *error;
    }

    let app = state.app;
    match command.as_str() {
        "get_auth_state" => json_value(commands::get_auth_state(app.state())),
        "get_profile_state" => json_result(commands::get_profile_state(app.state())),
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
        "sign_out" => json_result(commands::sign_out(
            app.clone(),
            app.state(),
            app.state(),
            app.state(),
        )),
        "clear_saved_login" => json_result(commands::clear_saved_login(app.state())),
        "clear_private_data" => json_result(commands::clear_private_data(app.state())),
        "get_app_state" => json_result(commands::get_app_state(app.state(), app.state())),
        "get_esp_preview_scene" => json_result(commands::get_esp_preview_scene(app.state())),
        "get_esp_preview_frame" => {
            let args = match parse::<EspPreviewFrameArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::get_esp_preview_frame(args.request))
        }
        "get_vd_radar_frame"
        | "get_vd_radar_frame_bytes"
        | "get_vd_radar_geometry"
        | "get_vd_radar_map"
        | "get_vd_radar_avatar" => super::radar_bridge::invoke(&app, &command, args).await,
        "get_fastflag_values" => {
            json_result(commands::get_fastflag_values(app.state(), app.state()))
        }
        "get_universal_state" => json_result(commands::get_universal_state(app.state())),
        "get_runtime_performance" => json_result(commands::get_runtime_performance(app.state())),
        "get_output_log" => json_result(commands::get_output_log(app.state(), app.state())),
        "clear_output_log" => json_result(commands::clear_output_log(app.state(), app.state())),
        "get_external_luavm_capabilities" => {
            json_result(commands::get_external_luavm_capabilities(app.state()))
        }
        "get_external_luavm_state" => {
            json_result(commands::get_external_luavm_state(app.state(), app.state()))
        }
        "get_external_luavm_ui" => {
            let request = match parse::<ExternalLuaVmUiPoll>(args) {
                Ok(value) => value,
                Err(error) => return *error,
            };
            json_result(commands::get_external_luavm_ui(app.state(), app.state(), request).await)
        }
        "set_external_luavm_ui" => {
            let request = match parse::<ExternalLuaVmUiRequest>(args) {
                Ok(value) => value,
                Err(error) => return *error,
            };
            json_result(commands::set_external_luavm_ui(
                app.state(),
                app.state(),
                request,
            ))
        }
        "list_external_luavm_scripts" => {
            let request = match parse::<ExternalLuaVmScriptScanRequestDto>(args) {
                Ok(request) => request,
                Err(error) => return *error,
            };
            json_result(
                commands::list_external_luavm_scripts(app.state(), app.state(), request).await,
            )
        }
        "get_external_luavm_script_bytecode" => {
            let request = match parse::<ExternalLuaVmScriptRequestDto>(args) {
                Ok(request) => request,
                Err(error) => return *error,
            };
            json_result(
                commands::get_external_luavm_script_bytecode(app.state(), app.state(), request)
                    .await,
            )
        }
        "get_external_luavm_script_hash" => {
            let request = match parse::<ExternalLuaVmScriptRequestDto>(args) {
                Ok(request) => request,
                Err(error) => return *error,
            };
            json_result(
                commands::get_external_luavm_script_hash(app.state(), app.state(), request).await,
            )
        }
        "decompile_external_luavm_script" => {
            let request = match parse::<ExternalLuaVmScriptRequestDto>(args) {
                Ok(request) => request,
                Err(error) => return *error,
            };
            json_result(
                commands::decompile_external_luavm_script(app.state(), app.state(), request).await,
            )
        }
        "submit_external_luavm_script" => {
            let request = match parse::<ExternalLuaVmRunRequestDto>(args) {
                Ok(request) => request,
                Err(error) => return *error,
            };
            json_result(commands::submit_external_luavm_script(
                app.state(),
                app.state(),
                app.state(),
                request,
            ))
        }
        "cancel_external_luavm_script" => {
            let args = match parse::<LuaVmRunArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::cancel_external_luavm_script(
                app.state(),
                app.state(),
                args.run_id,
            ))
        }
        "clear_external_luavm_history" => json_result(commands::clear_external_luavm_history(
            app.state(),
            app.state(),
        )),
        "get_v2_boot_state" => json_value(super::v2_home::get_v2_boot_state(app.state())),
        "get_v2_home_state" => json_result(
            super::v2_home::get_v2_home_state(app.state(), app.state(), app.state()).await,
        ),
        "get_v2_server_list" => {
            let args = match parse::<ServerListArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(
                super::v2_home::get_v2_server_list(
                    app.state(),
                    app.state(),
                    app.state(),
                    args.target_generation,
                    args.cursor,
                    args.sort_order,
                    args.exclude_full_games,
                )
                .await,
            )
        }
        "launch_v2_server" => {
            let args = match parse::<ServerLaunchArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(super::v2_home::launch_v2_server(
                app.clone(),
                app.state(),
                app.state(),
                app.state(),
                args.target_generation,
                args.server_id,
            ))
        }
        "get_v2_waypoints" => {
            json_result(super::v2_home::get_v2_waypoints(app.state(), app.state()))
        }
        "save_v2_waypoint" => {
            let args = match parse::<WaypointSaveArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(super::v2_home::save_v2_waypoint(
                app.clone(),
                app.state(),
                app.state(),
                app.state(),
                args.target_generation,
                args.name,
            ))
        }
        "delete_v2_waypoint" => {
            let args = match parse::<WaypointDeleteArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(super::v2_home::delete_v2_waypoint(
                app.clone(),
                app.state(),
                app.state(),
                args.waypoint_id,
            ))
        }
        "set_v2_waypoint_teleport" => {
            let args = match parse::<WaypointTeleportArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(super::v2_home::set_v2_waypoint_teleport(
                app.state(),
                app.state(),
                app.state(),
                args.target_generation,
                args.waypoint_id,
                args.ticket,
            ))
        }
        "get_v2_custom_teams" => json_result(super::v2_home::get_v2_custom_teams(
            app.state(),
            app.state(),
        )),
        "save_v2_custom_team" => {
            let args = match parse::<CustomTeamSaveArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(super::v2_home::save_v2_custom_team(
                app.clone(),
                app.state(),
                app.state(),
                args.team_id,
                args.name,
                args.allied,
            ))
        }
        "delete_v2_custom_team" => {
            let args = match parse::<CustomTeamDeleteArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(super::v2_home::delete_v2_custom_team(
                app.clone(),
                app.state(),
                app.state(),
                args.team_id,
            ))
        }
        "set_v2_custom_team_member" => {
            let args = match parse::<CustomTeamMemberArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(super::v2_home::set_v2_custom_team_member(
                app.clone(),
                app.state(),
                app.state(),
                app.state(),
                args.team_id,
                args.player,
                args.enabled,
            ))
        }
        "get_v2_overlay_data" => json_result(super::v2_home::get_v2_overlay_data(
            app.state(),
            app.state(),
            app.state(),
        )),
        "get_v2_explorer_state" => super::web_bridge_explorer::invoke(&app, args),
        "get_bladeball_combat_receipt"
        | "start_game_observer"
        | "stop_game_observer"
        | "get_game_observer_status" => {
            super::web_bridge_observer::invoke(&app, command.as_str(), args)
        }
        "set_v2_player_action" => {
            let args = match parse::<PlayerActionArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(super::v2_home::set_v2_player_action(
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
            json_result(super::v2_home::update_v2_home_mods(
                app.clone(),
                app.state(),
                app.state(),
                args.patch,
            ))
        }
        "update_settings" => {
            let args = match parse::<SettingsArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::update_settings(
                app.clone(),
                app.state(),
                app.state(),
                args.patch,
            ))
        }
        "reset_settings" => json_result(commands::reset_settings(
            app.clone(),
            app.state(),
            app.state(),
        )),
        "set_menu_open" => {
            let args = match parse::<OpenArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::set_menu_open(
                app.clone(),
                app.state(),
                app.state(),
                args.open,
            ))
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
        "panic_stop" | "set_macro_action" | "set_input_capture" | "set_camera_teleport" => {
            web_bridge_universal::invoke(&app, command.as_str(), args)
        }
        "list_configs" => json_result(commands::list_configs(app.state())),
        "save_config" => {
            let args = match parse::<NameArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::save_config(
                app.state(),
                app.state(),
                args.name,
                args.scope,
            ))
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
            json_result(commands::load_config(
                app.clone(),
                app.state(),
                app.state(),
                args.name,
                args.scope,
            ))
        }
        "delete_config" => {
            let args = match parse::<NameArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::delete_config(
                app.state(),
                app.state(),
                args.name,
                args.scope,
            ))
        }
        "set_config_auto_load" => {
            let args = match parse::<AutoLoadArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::set_config_auto_load(
                app.state(),
                app.state(),
                args.name,
                args.scope,
            ))
        }
        "import_config" => {
            let args = match parse::<ImportConfigArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::import_config(
                app.state(),
                args.content,
                args.replace,
            ))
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
            json_result(commands::export_workspace_dump(
                app.state(),
                args.generation,
            ))
        }
        "take_test_notifications" => json_value(commands::take_test_notifications(app.state())),
        "finish_v2_close" | "finish_v2_loading" => json_value(()),
        "shutdown" => (
            StatusCode::FORBIDDEN,
            "shutdown is only available in the desktop client",
        )
            .into_response(),
        _ => (StatusCode::NOT_FOUND, "unknown backend command").into_response(),
    }
}

mod web_bridge_http {

    use super::*;

    pub(super) fn origin_allowed(value: &str, command: &str) -> bool {
        value == "http://localhost:1111"
            || value == "http://127.0.0.1:1111"
            || command == "get_esp_preview_frame"
                && (value == "http://localhost:1120" || value == "http://127.0.0.1:1120")
    }

    pub(super) fn authorize(
        state: &WebBridgeState,
        headers: &HeaderMap,
        command: &str,
    ) -> Result<(), Box<Response>> {
        let token = headers
            .get("x-a7omic-bridge-token")
            .and_then(|value| value.to_str().ok());
        if token != Some(state.token.as_str()) {
            return Err(Box::new(
                (StatusCode::UNAUTHORIZED, "invalid bridge token").into_response(),
            ));
        }

        let origin = headers
            .get(header::ORIGIN)
            .and_then(|value| value.to_str().ok());
        if origin.is_some_and(|value| !origin_allowed(value, command)) {
            return Err(Box::new(
                (StatusCode::FORBIDDEN, "invalid bridge origin").into_response(),
            ));
        }
        Ok(())
    }

    pub(crate) fn parse<T: DeserializeOwned>(args: Value) -> Result<T, Box<Response>> {
        serde_json::from_value(args).map_err(|error| {
            (
                StatusCode::BAD_REQUEST,
                format!("invalid command arguments: {error}"),
            )
                .into_response()
                .into()
        })
    }

    pub(crate) fn json_result<T: Serialize>(result: Result<T, String>) -> Response {
        match result {
            Ok(value) => json_value(value),
            Err(error) => (StatusCode::BAD_REQUEST, error).into_response(),
        }
    }

    pub(super) fn json_value<T: Serialize>(value: T) -> Response {
        match serde_json::to_value(value) {
            Ok(value) => Json(value).into_response(),
            Err(error) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("response serialization failed: {error}"),
            )
                .into_response(),
        }
    }

    pub(super) async fn logs(State(state): State<WebBridgeState>) -> Response {
        let Some(output) = state.app.try_state::<crate::diagnostics::OutputLog>() else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                "output log is unavailable\n",
            )
                .into_response();
        };

        (
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            output.text(),
        )
            .into_response()
    }

    pub(super) async fn asset(State(state): State<WebBridgeState>, uri: Uri) -> Response {
        let requested = uri.path().trim_start_matches('/');
        let path = match requested {
            "" | "app" | "template" => "index.html",
            value => value,
        };
        let Some(asset) = state.app.asset_resolver().get(path.to_string()) else {
            return (StatusCode::NOT_FOUND, "not found").into_response();
        };
        let content_type = asset.mime_type.clone();
        ([(header::CONTENT_TYPE, content_type)], asset.bytes).into_response()
    }
}
use web_bridge_http::{asset, authorize, json_value, logs};
pub(super) use web_bridge_http::{json_result, parse};

mod web_bridge_universal {

    use axum::http::StatusCode;
    use axum::response::{IntoResponse, Response};
    use serde::Deserialize;
    use serde_json::Value;
    use tauri::Manager;

    use super::{commands, json_result, parse};

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct MacroArgs {
        action: crate::runtime::MacroAction,
        target_generation: String,
    }

    #[derive(Deserialize)]
    struct CaptureArgs {
        captured: bool,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct TeleportArgs {
        target_generation: String,
        ticket: Option<String>,
    }

    pub(super) fn invoke(app: &tauri::AppHandle, command: &str, args: Value) -> Response {
        match command {
            "panic_stop" => json_result(commands::panic_stop(app.state())),
            "set_macro_action" => {
                let args = match parse::<MacroArgs>(args) {
                    Ok(args) => args,
                    Err(error) => return *error,
                };
                json_result(commands::set_macro_action(
                    app.state(),
                    args.action,
                    args.target_generation,
                ))
            }
            "set_input_capture" => {
                let args = match parse::<CaptureArgs>(args) {
                    Ok(args) => args,
                    Err(error) => return *error,
                };
                json_result(commands::set_input_capture(
                    app.state(),
                    app.state(),
                    args.captured,
                ))
            }
            "set_camera_teleport" => {
                let args = match parse::<TeleportArgs>(args) {
                    Ok(args) => args,
                    Err(error) => return *error,
                };
                json_result(commands::set_camera_teleport(
                    app.state(),
                    args.target_generation,
                    args.ticket,
                ))
            }
            _ => (StatusCode::NOT_FOUND, "unknown Universal command").into_response(),
        }
    }
}

#[cfg(test)]
#[path = "web_bridge_tests.rs"]
mod tests;
