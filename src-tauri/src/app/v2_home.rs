use serde::{Deserialize, Serialize};
use tauri::Emitter;

mod roblox;

#[cfg(test)]
mod tests;

use roblox::{
    V2PlayerDto, V2ServerPlayerDto, game_details, player_details, server_player_avatars,
    server_player_details,
};

use crate::auth_services::AuthControl;
use crate::runtime::RuntimeControl;
use crate::runtime::session::{
    HomePlayerAction, HomePlayerActions, HomePlayerSelector, HomeSnapshot,
};
use crate::services::players::PlayerRosterStatus;
use crate::settings::{
    AppSettings, BoundFeaturePatch, PlayerModsPatch, UniversalModifierPatch,
    UniversalPlayerModsPatch,
};
use crate::state::{GameProfile, SharedState};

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
    player_mods: V2HomePlayerModsDto,
    player_roster: V2PlayerRosterDto,
    player_actions: V2PlayerActionsDto,
}

#[derive(Debug, Serialize)]
pub(crate) struct V2HomePlayerModsDto {
    walkspeed_enabled: bool,
    walkspeed: f32,
    jump_power_enabled: bool,
    jump_power: f32,
    camera_fov_enabled: bool,
    camera_fov_degrees: f32,
    noclip_enabled: bool,
    fly_enabled: bool,
    fly_speed: f32,
    spinbot_enabled: bool,
    spinbot_speed: f32,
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

#[derive(Serialize)]
struct V2PlayerRosterDto {
    generation: u64,
    updated_at_ms: Option<u64>,
    status: &'static str,
    error: Option<String>,
    players: Vec<V2ServerPlayerDto>,
}

#[derive(Deserialize)]
pub(crate) struct V2PlayerSelectorDto {
    user_id: Option<u64>,
    name: String,
    player_generation: String,
    target_generation: String,
}

#[tauri::command]
pub(crate) fn get_v2_boot_state(state: tauri::State<'_, SharedState>) -> V2BootStateDto {
    let snapshot = state.snapshot();
    let detected = snapshot
        .target_version
        .or_else(crate::platform::process::target_version);

    V2BootStateDto {
        roblox_running: detected.is_some(),
        roblox_version: detected.unwrap_or_else(|| crate::offsets::__client_version.to_string()),
    }
}

#[tauri::command]
pub(crate) async fn get_v2_home_state(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<V2HomeStateDto, String> {
    let snapshot = state.snapshot();
    let roblox_version = snapshot
        .target_version
        .or_else(crate::platform::process::target_version);
    let fallback_name = snapshot.selected_game.map(game_label).map(str::to_string);
    let runtime_before = runtime.home_snapshot().ok();
    let universe_id = snapshot
        .target_universe_id
        .or_else(|| runtime_before.as_ref().and_then(|value| value.universe_id));
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .map_err(|error| error.to_string())?;
    let (game, player, server_avatars) = tokio::join!(
        game_details(&client, universe_id, fallback_name),
        player_details(&client, runtime_before.as_ref(), universe_id),
        server_player_avatars(&client, runtime_before.as_ref()),
    );
    let (game_name, thumbnail_url, server_capacity) = game;
    let latest = state.snapshot();
    if latest.target_generation != snapshot.target_generation {
        return Err(
            "target session changed while loading Home; refresh the player list".to_string(),
        );
    }
    let runtime = runtime.home_snapshot();
    let runtime_error = runtime.as_ref().err().cloned();
    let runtime = runtime.ok();
    let server_players = server_player_details(runtime.as_ref(), &server_avatars);
    let player_mods = get_home_player_mods(&latest.settings, latest.selected_game);
    Ok(V2HomeStateDto {
        target_generation: snapshot.target_generation,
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
        player_roster: player_roster_dto(runtime.as_ref(), runtime_error, server_players),
        player_actions: runtime
            .as_ref()
            .map(|value| value.player_actions.clone().into())
            .unwrap_or_default(),
    })
}

fn player_roster_dto(
    runtime: Option<&HomeSnapshot>,
    unavailable: Option<String>,
    players: Vec<V2ServerPlayerDto>,
) -> V2PlayerRosterDto {
    let Some(runtime) = runtime else {
        return V2PlayerRosterDto {
            generation: 0,
            updated_at_ms: None,
            status: "unavailable",
            error: unavailable,
            players,
        };
    };
    let roster = &runtime.player_roster;
    V2PlayerRosterDto {
        generation: roster.sequence,
        updated_at_ms: (roster.updated_at_ms != 0).then_some(roster.updated_at_ms),
        status: match roster.status {
            PlayerRosterStatus::Loading => "loading",
            PlayerRosterStatus::Ready => "ready",
            PlayerRosterStatus::Empty => "empty",
            PlayerRosterStatus::Stale => "stale",
            PlayerRosterStatus::Error => "error",
        },
        error: roster.error.clone(),
        players,
    }
}

#[tauri::command]
pub(crate) fn update_v2_home_mods(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    patch: PlayerModsPatch,
) -> Result<V2HomePlayerModsDto, String> {
    auth.require_active()?;
    let player_mods = update_home_mods(state.inner(), patch, AppSettings::save)?;
    app.emit("app://state", &state.snapshot())
        .map_err(|error| error.to_string())?;
    Ok(player_mods)
}

fn update_home_mods(
    state: &SharedState,
    patch: PlayerModsPatch,
    save: impl FnOnce(&AppSettings) -> Result<(), String>,
) -> Result<V2HomePlayerModsDto, String> {
    state
        .commit_settings_with(
            None,
            |current| {
                let mut next = current.settings.clone();
                next.universal
                    .player_mods
                    .apply(to_universal_mods_patch(patch))?;
                let player_mods = get_home_player_mods(&next, current.selected_game);
                Ok((next, player_mods))
            },
            save,
        )
        .map(|(_, player_mods)| player_mods)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn set_v2_player_action(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    action: String,
    player: V2PlayerSelectorDto,
    enabled: bool,
) -> Result<V2PlayerActionsDto, String> {
    auth.require_active()?;
    let name = player.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err("player name is invalid".to_string());
    }
    let action = parse_player_action(&action)?;
    runtime
        .set_home_player_action(
            action,
            HomePlayerSelector {
                user_id: player.user_id,
                name: name.to_string(),
                player_generation: player
                    .player_generation
                    .parse()
                    .map_err(|_| "player generation is invalid".to_string())?,
                target_generation: player.target_generation,
            },
            enabled,
        )
        .map(Into::into)
}

fn game_label(profile: GameProfile) -> &'static str {
    match profile {
        GameProfile::Universal => "Universal",
        GameProfile::ViolenceDistrict => "Violence District",
    }
}

fn parse_player_action(value: &str) -> Result<HomePlayerAction, String> {
    match value {
        "teleport" => Ok(HomePlayerAction::Teleport),
        "spectate" => Ok(HomePlayerAction::Spectate),
        "track" => Ok(HomePlayerAction::Track),
        _ => Err("player action is invalid".to_string()),
    }
}

fn get_home_player_mods(
    settings: &AppSettings,
    profile: Option<GameProfile>,
) -> V2HomePlayerModsDto {
    let _ = profile;
    let mods = &settings.universal.player_mods;
    V2HomePlayerModsDto {
        walkspeed_enabled: mods.walkspeed.binding.enabled,
        walkspeed: mods.walkspeed.value,
        jump_power_enabled: mods.jump_power.binding.enabled,
        jump_power: mods.jump_power.value,
        camera_fov_enabled: mods.camera_fov.binding.enabled,
        camera_fov_degrees: mods.camera_fov.value,
        noclip_enabled: mods.noclip.enabled,
        fly_enabled: mods.fly.binding.enabled,
        fly_speed: mods.fly.value,
        spinbot_enabled: mods.spinbot.binding.enabled,
        spinbot_speed: mods.spinbot.value,
    }
}

fn to_universal_mods_patch(patch: PlayerModsPatch) -> UniversalPlayerModsPatch {
    let PlayerModsPatch {
        walkspeed_enabled,
        walkspeed,
        jump_power_enabled,
        jump_power,
        camera_fov_enabled,
        camera_fov_degrees,
        noclip_enabled,
        fly_enabled,
        fly_speed,
        spinbot_enabled,
        spinbot_speed,
    } = patch;
    UniversalPlayerModsPatch {
        walkspeed: modifier_patch(walkspeed_enabled, walkspeed),
        jump_power: modifier_patch(jump_power_enabled, jump_power),
        camera_fov: modifier_patch(camera_fov_enabled, camera_fov_degrees),
        noclip: binding_patch(noclip_enabled),
        fly: modifier_patch(fly_enabled, fly_speed),
        spinbot: modifier_patch(spinbot_enabled, spinbot_speed),
    }
}

fn modifier_patch(enabled: Option<bool>, value: Option<f32>) -> Option<UniversalModifierPatch> {
    if enabled.is_none() && value.is_none() {
        return None;
    }
    Some(UniversalModifierPatch {
        binding: binding_patch(enabled),
        value,
    })
}

fn binding_patch(enabled: Option<bool>) -> Option<BoundFeaturePatch> {
    enabled.map(|enabled| BoundFeaturePatch {
        enabled: Some(enabled),
        ..Default::default()
    })
}

impl From<HomePlayerActions> for V2PlayerActionsDto {
    fn from(value: HomePlayerActions) -> Self {
        Self {
            spectate: value.spectate,
            track: value.track,
        }
    }
}
