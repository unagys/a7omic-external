use serde::{Deserialize, Serialize};

mod actions;
mod modifiers;
mod roblox;

pub(crate) use actions::{__cmd__set_v2_player_action, __tauri_command_name_set_v2_player_action, set_v2_player_action};
#[cfg(test)]
use actions::parse_player_action;
use modifiers::get_home_player_mods;
#[cfg(test)]
use modifiers::to_universal_mods_patch;
pub(crate) use modifiers::{__cmd__update_v2_home_mods, __tauri_command_name_update_v2_home_mods, update_v2_home_mods};
use roblox::{V2PlayerDto, V2ServerPlayerDto, game_details, player_details, server_player_details};

use crate::auth_services::AuthControl;
use crate::runtime::RuntimeControl;
use crate::runtime::session::{HomePlayerAction, HomePlayerActions, HomePlayerSelector};
use crate::settings::PlayerModsSettings;
#[cfg(test)]
use crate::settings::{AppSettings, PlayerModsPatch};
use crate::state::SharedState;
#[cfg(test)]
use crate::state::GameProfile;

#[derive(Serialize)]
pub(crate) struct V2HomeStateDto {
    target_generation: Option<String>,
    game_name: Option<String>,
    thumbnail_url: Option<String>,
    roblox_version: Option<String>,
    a7mc_version: &'static str,

    auth_active: bool,
    player: Option<V2PlayerDto>,

    player_count: Option<usize>,
    server_capacity: Option<u32>,
    ping_ms: Option<f32>,

    player_mods: PlayerModsSettings,
    server_players: Vec<V2ServerPlayerDto>,
    player_actions: V2PlayerActionsDto,
}

#[derive(Serialize)]
pub(crate) struct V2BootStateDto {
    roblox_running: bool,
    roblox_version: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct V2PlayerActionsDto {
    spectate: Option<String>,
    track: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct V2PlayerSelectorDto {
    user_id: Option<u64>,
    name: String,
    player_address: Option<String>,
    bot: Option<bool>,
    player_generation: String,
    target_generation: String,
}

#[tauri::command]
pub(crate) fn get_v2_boot_state(state: tauri::State<'_, SharedState>) -> V2BootStateDto {

    let snapshot = state.snapshot();
    let detected = snapshot.target_version.or_else(crate::platform::process::target_version);

    V2BootStateDto {
        roblox_running: boot_ready(detected.as_deref()),
        roblox_version: detected.unwrap_or_else(|| crate::offsets::CLIENT_VERSION.to_string()),
    }

}

fn boot_ready(detected: Option<&str>) -> bool {

    detected.is_some()

}

#[tauri::command]
pub(crate) async fn get_v2_home_state(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<V2HomeStateDto, String> {

    let snapshot = state.snapshot();
    let roblox_version = snapshot.target_version.or_else(crate::platform::process::target_version);
    let fallback_name = snapshot.selected_game.map(crate::runtime::profile_label).map(str::to_string);
    let runtime = runtime.home_snapshot().ok();
    let universe_id = snapshot.target_universe_id.or_else(|| runtime.as_ref().and_then(|value| value.universe_id));

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .map_err(|error| error.to_string())?;

    let (game, player, server_players) = tokio::join!(
        game_details(&client, universe_id, fallback_name),
        player_details(&client, runtime.as_ref(), universe_id),
        server_player_details(&client, runtime.as_ref()),
    );
    let (game_name, thumbnail_url, server_capacity) = game;

    let latest = state.snapshot();
    let player_mods = get_home_player_mods(&latest.settings, latest.selected_game);

    Ok(V2HomeStateDto {
        target_generation: runtime.as_ref().map(|value| value.target_generation.clone()),
        game_name,
        thumbnail_url,
        roblox_version,
        a7mc_version: env!("CARGO_PKG_VERSION"),

        auth_active: auth.is_active(),
        player,

        player_count: runtime.as_ref().map(|value| value.player_count),
        server_capacity,
        ping_ms: runtime.as_ref().and_then(|value| value.ping_ms),

        player_mods,
        server_players,
        player_actions: runtime.as_ref().map(|value| value.player_actions.clone().into()).unwrap_or_default(),
    })

}

impl From<HomePlayerActions> for V2PlayerActionsDto {
    fn from(value: HomePlayerActions) -> Self {

        Self { spectate: value.spectate, track: value.track }

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/inline_tests.rs"]
mod tests;
