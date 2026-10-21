use axum::response::Response;
use serde::Deserialize;
use serde_json::Value;
use tauri::Manager;

use super::{json_result, parse};
use crate::app::commands;
use crate::games::universal::avatar::{AssetBinding, AvatarEdit, AvatarSource};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadArgs {
    source: AvatarSource,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ApplyArgs {
    target_generation: String,
    directory: std::path::PathBuf,
    user_id: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProxyArgs {
    target_generation: String,
    directory: std::path::PathBuf,
    user_id: u64,
    bindings: Vec<AssetBinding>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EditArgs {
    expected_revision: String,
    edit: AvatarEdit,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RevisionArgs {
    expected_revision: String,
}

pub(super) async fn invoke(app: &tauri::AppHandle, command: &str, args: Value) -> Response {

    match command {

        "get_avatar_asset_proxy_state" => json_result(commands::get_avatar_asset_proxy_state(app.state(), app.state())),
        "start_avatar_asset_proxy" => {

            let args = match parse::<ProxyArgs>(args) { Ok(args) => args, Err(error) => return *error };
            json_result(commands::start_avatar_asset_proxy(app.state(), app.state(), app.state(), args.target_generation,
                args.directory, args.user_id, args.bindings).await)

        }
        "stop_avatar_asset_proxy" => {

            let args = match parse::<RevisionArgs>(args) { Ok(args) => args, Err(error) => return *error };
            json_result(commands::stop_avatar_asset_proxy(app.state(), app.state(), args.expected_revision).await)

        }

        "get_avatar_native_state" => json_result(commands::get_avatar_native_state(app.state(), app.state())),
        "apply_avatar_cache" => {

            let args = match parse::<ApplyArgs>(args) { Ok(args) => args, Err(error) => return *error };
            json_result(commands::apply_avatar_cache(app.state(), app.state(), app.state(), args.target_generation, args.directory, args.user_id).await)

        }
        "restore_avatar" => {

            let args = match parse::<RevisionArgs>(args) { Ok(args) => args, Err(error) => return *error };
            json_result(commands::restore_avatar(app.state(), app.state(), args.expected_revision))

        }

        "get_avatar_state" => json_result(commands::get_avatar_state(app.state(), app.state())),
        "load_avatar" => {

            let args = match parse::<LoadArgs>(args) { Ok(args) => args, Err(error) => return *error };
            json_result(commands::load_avatar(app.state(), app.state(), args.source).await)

        }
        "edit_avatar" => {

            let args = match parse::<EditArgs>(args) { Ok(args) => args, Err(error) => return *error };
            json_result(commands::edit_avatar(app.state(), app.state(), args.expected_revision, args.edit).await)

        }
        "cancel_avatar_load" => {

            let args = match parse::<RevisionArgs>(args) { Ok(args) => args, Err(error) => return *error };
            json_result(commands::cancel_avatar_load(app.state(), app.state(), args.expected_revision))

        }
        _ => json_result::<()>(Err("Unknown avatar command".to_string())),

    }

}
