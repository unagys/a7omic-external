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
        "set_freecam_teleport" => {
            let args = match parse::<TeleportArgs>(args) {
                Ok(args) => args,
                Err(error) => return *error,
            };
            json_result(commands::set_freecam_teleport(
                app.state(),
                args.target_generation,
                args.ticket,
            ))
        }
        _ => (StatusCode::NOT_FOUND, "unknown Universal command").into_response(),
    }

}
