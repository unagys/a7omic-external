use serde::{Deserialize, Serialize};

mod roblox;

use roblox::{V2PlayerDto, V2ServerPlayerDto, game_details, player_details, server_player_details};

use crate::auth_services::AuthControl;
use crate::runtime::RuntimeControl;
use crate::runtime::session::{HomePlayerAction, HomePlayerActions, HomePlayerSelector};
use crate::settings::{
    AppSettings, BoundFeaturePatch, PlayerModsPatch, PlayerModsSettings, UniversalModifierPatch,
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
    let roblox_version = snapshot
        .target_version
        .or_else(crate::platform::process::target_version);
    let fallback_name = snapshot.selected_game.map(game_label).map(str::to_string);
    let runtime = runtime.home_snapshot().ok();
    let universe_id = snapshot
        .target_universe_id
        .or_else(|| runtime.as_ref().and_then(|value| value.universe_id));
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
        target_generation: runtime
            .as_ref()
            .map(|value| value.target_generation.clone()),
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
        player_actions: runtime
            .as_ref()
            .map(|value| value.player_actions.clone().into())
            .unwrap_or_default(),
    })
}

#[tauri::command]
pub(crate) fn update_v2_home_mods(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    patch: PlayerModsPatch,
) -> Result<PlayerModsSettings, String> {
    auth.require_active()?;
    let player_mods = state.update(|current| {
        match current.selected_game {
            Some(GameProfile::Universal) => current
                .settings
                .universal
                .player_mods
                .apply(to_universal_mods_patch(patch))?,
            Some(GameProfile::ViolenceDistrict) => current
                .settings
                .violence_district
                .player_mods
                .apply(to_universal_mods_patch(patch))?,
            Some(GameProfile::BladeBall | GameProfile::Hypershoot) | None => {
                current.settings.player_mods.apply(patch)?
            }
        }
        current.settings_revision = current.settings_revision.wrapping_add(1).max(1);
        Ok::<PlayerModsSettings, String>(get_home_player_mods(
            &current.settings,
            current.selected_game,
        ))
    })?;
    state.snapshot().settings.save()?;
    Ok(player_mods)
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
                player_generation: player.player_generation,
                target_generation: player.target_generation,
            },
            enabled,
        )
        .map(Into::into)
}

fn game_label(profile: GameProfile) -> &'static str {
    match profile {
        GameProfile::BladeBall => "Blade Ball",
        GameProfile::Hypershoot => "Hypershoot",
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
) -> PlayerModsSettings {
    match profile {
        Some(GameProfile::Universal) => settings.universal.player_mods.as_player_mods(),
        Some(GameProfile::ViolenceDistrict) => {
            settings.violence_district.player_mods.as_player_mods()
        }
        Some(GameProfile::BladeBall | GameProfile::Hypershoot) | None => {
            settings.player_mods.clone()
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_readiness_only_requires_a_detected_target() {
        assert!(boot_ready(Some("version-ddf602d9cfe44005")));
        assert!(boot_ready(Some("version-c5aecda2245e4fae")));
        assert!(!boot_ready(None));
    }

    #[test]
    fn player_actions_use_a_closed_command_set() {
        assert_eq!(
            parse_player_action("teleport"),
            Ok(HomePlayerAction::Teleport)
        );
        assert_eq!(
            parse_player_action("spectate"),
            Ok(HomePlayerAction::Spectate)
        );
        assert_eq!(parse_player_action("track"), Ok(HomePlayerAction::Track));
        assert!(parse_player_action("write_memory").is_err());
    }

    #[test]
    fn home_mod_patch_maps_to_universal_bindings_and_values() {
        let mut settings = AppSettings::default();
        settings
            .universal
            .player_mods
            .apply(to_universal_mods_patch(PlayerModsPatch {
                walkspeed_enabled: Some(true),
                walkspeed: Some(64.0),
                fly_enabled: Some(false),
                fly_speed: Some(80.0),
                ..Default::default()
            }))
            .unwrap();

        let mods = get_home_player_mods(&settings, Some(GameProfile::Universal));
        assert!(mods.walkspeed_enabled);
        assert_eq!(mods.walkspeed, 64.0);
        assert!(!mods.fly_enabled);
        assert_eq!(mods.fly_speed, 80.0);
        assert_eq!(mods.jump_power, 50.0);
    }
}
