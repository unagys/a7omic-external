use axum::response::Response;
use serde::Deserialize;
use serde_json::Value;
use tauri::Manager;

use super::commands;
use crate::diagnostics::ExplorerRequestDto;

#[derive(Deserialize)]
struct ExplorerArgs {
    request: ExplorerRequestDto,
}

pub(super) fn invoke(app: &tauri::AppHandle, args: Value) -> Response {

    let args = match super::web_bridge::parse::<ExplorerArgs>(args) {

        Ok(args) => args,
        Err(error) => return *error,

    };

    super::web_bridge::json_result(commands::get_v2_explorer_state(app.state(), args.request))

}
