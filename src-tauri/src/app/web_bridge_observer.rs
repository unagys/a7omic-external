use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::auth_services::AuthControl;
use crate::runtime::{GameObserverStartDto, RuntimeControl};

use super::web_bridge::{json_result, parse};

pub(super) fn invoke(app: &AppHandle, command: &str, args: Value) -> Response {

    match command {
        "get_bladeball_combat_receipt" => json_result(
            app.state::<AuthControl>()
                .require_active()
                .map(|_| crate::runtime::game_observer_receipt()),
        ),
        "start_game_observer" => {
            let request = match parse::<GameObserverStartDto>(args) {
                Ok(request) => request,
                Err(error) => return *error,
            };
            json_result(app.state::<RuntimeControl>().start_game_observer(request))
        }
        "stop_game_observer" => json_result(app.state::<RuntimeControl>().stop_game_observer()),
        "get_game_observer_status" => {
            json_result(app.state::<RuntimeControl>().get_game_observer_status())
        }
        _ => (StatusCode::NOT_FOUND, "unknown observer command").into_response(),
    }

}
