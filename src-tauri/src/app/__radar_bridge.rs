use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::Value;
use tauri::Manager;

use super::web_bridge::{json_result, parse};

#[derive(Deserialize)]
struct Args {
    revision: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AvatarArgs {
    user_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FrameArgs {
    after_sequence: u64,
}

pub(super) async fn invoke(app: &tauri::AppHandle, command: &str, args: Value) -> Response {
    if command == "get_vd_radar_frame" {
        return json_result(
            super::radar_window::get_vd_radar_frame(app.clone(), app.state(), app.state()).await,
        );
    }
    if command == "get_vd_radar_frame_bytes" {
        let args = match parse::<FrameArgs>(args) {
            Ok(args) => args,
            Err(error) => return *error,
        };
        return match super::radar_window::frame_bytes(
            app.clone(),
            app.state(),
            app.state(),
            args.after_sequence,
        )
        .await
        {
            Ok(bytes) => (
                [(axum::http::header::CONTENT_TYPE, "application/octet-stream")],
                bytes,
            )
                .into_response(),
            Err(error) => json_result::<()>(Err(error)),
        };
    }
    if command == "get_vd_radar_avatar" {
        let args = match parse::<AvatarArgs>(args) {
            Ok(args) => args,
            Err(error) => return *error,
        };
        return match super::radar_window::avatar_bytes(app.state(), app.state(), args.user_id).await
        {
            Ok(bytes) => (
                [(axum::http::header::CONTENT_TYPE, "application/octet-stream")],
                bytes,
            )
                .into_response(),
            Err(error) => json_result::<()>(Err(error)),
        };
    }
    let args = match parse::<Args>(args) {
        Ok(args) => args,
        Err(error) => return *error,
    };
    if command == "get_vd_radar_map" {
        return match super::radar_window::map_bytes(app.state(), app.state(), args.revision).await {
            Ok(bytes) => (
                [(axum::http::header::CONTENT_TYPE, "application/octet-stream")],
                bytes,
            )
                .into_response(),
            Err(error) => json_result::<()>(Err(error)),
        };
    }
    json_result(
        super::radar_window::get_vd_radar_geometry(app.state(), app.state(), args.revision).await,
    )
}
