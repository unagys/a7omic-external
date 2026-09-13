use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

use tauri::{Emitter, Manager};

#[path = "v2_home/__custom_teams.rs"]
mod custom_teams;
#[path = "v2_home/__overlay_data.rs"]
mod overlay_data;
mod roblox;

#[cfg(test)]
mod tests;

pub(crate) use custom_teams::*;
pub(crate) use overlay_data::*;

use roblox::{
    V2PlayerDto, V2ServerListDto, V2ServerPlayerDto, game_details, life_state_label,
    player_details, public_servers, server_player_avatars, server_player_details,
};

use crate::auth_services::AuthControl;
use crate::runtime::RuntimeControl;
use crate::runtime::session::{
    HomePlayerAction, HomePlayerActions, HomePlayerSelector, HomeSnapshot, WaypointPositionDto,
    WaypointTeleportDto,
};
use crate::services::players::PlayerRosterStatus;
use crate::settings::{
    AppSettings, BoundFeaturePatch, PlayerModsPatch, UniversalModifierPatch,
    UniversalPlayerModsPatch,
};
use crate::state::{ConnectionStatus, GameProfile, SharedState};

const __server_launch_monitor_interval: Duration = Duration::from_millis(500);
const __server_launch_monitor_timeout: Duration = Duration::from_secs(120);
const __server_launch_rescan_delay: Duration = Duration::from_millis(1_250);
const __server_launch_rescan_cooldown: Duration = Duration::from_secs(2);
const __server_launch_rescan_limit: usize = 48;

#[derive(Serialize)]
pub(crate) struct V2HomeStateDto {
    target_generation: Option<String>,
    place_id: Option<String>,
    job_id: Option<String>,
    server_region: Option<String>,
    session_started_at_ms: Option<u64>,
    session_elapsed_ms: Option<u64>,
    game_name: Option<String>,
    thumbnail_url: Option<String>,
    roblox_version: Option<String>,
    a7mc_version: &'static str,
    auth_active: bool,
    player: Option<V2PlayerDto>,
    player_count: Option<usize>,
    server_capacity: Option<u32>,
    ping_ms: Option<f32>,
    character: V2CharacterDto,
    player_mods: V2HomePlayerModsDto,
    player_roster: V2PlayerRosterDto,
    player_actions: V2PlayerActionsDto,
    waypoints: Vec<V2WaypointDto>,
    custom_teams: Vec<V2CustomTeamDto>,
}

#[derive(Debug, Serialize)]
pub(crate) struct V2HomePlayerModsDto {
    walkspeed_enabled: bool,
    walkspeed: f32,
    jump_power_enabled: bool,
    jump_power: f32,
    infinite_jump_enabled: bool,
    anti_fling_enabled: bool,
    camera_fov_enabled: bool,
    camera_fov_degrees: f32,
    noclip_enabled: bool,
    fly_enabled: bool,
    fly_speed: f32,
    spinbot_enabled: bool,
    spinbot_speed: f32,
}

#[derive(Debug, Serialize)]
pub(crate) struct V2CharacterDto {
    rig: Option<&'static str>,
    humanoid: bool,
    root_part: bool,
    health: Option<f32>,
    max_health: Option<f32>,
    state: &'static str,
}

#[derive(Serialize)]
pub(crate) struct V2BootStateDto {
    roblox_running: bool,
    roblox_version: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct V2ServerLaunchDto {
    target_generation: String,
    place_id: String,
    server_id: String,
    rejoin: bool,
    launch_requested: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct V2WaypointDto {
    id: String,
    name: String,
    place_id: String,
    position: crate::shared::shared_math::Vec3,
    created_at_ms: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct V2PlayerActionsDto {
    fling: Option<String>,
    fling_sequence: u64,
    fling_status: String,
    fling_error: Option<String>,
    spectate: Option<String>,
    track: Option<String>,
    priority: Vec<String>,
    ignored: Vec<String>,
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
        place_id: runtime
            .as_ref()
            .and_then(|value| value.place_id)
            .map(|value| value.to_string()),
        job_id: runtime.as_ref().and_then(|value| value.job_id.clone()),
        server_region: runtime
            .as_ref()
            .and_then(|value| value.server_region.clone()),
        session_started_at_ms: runtime.as_ref().map(|value| value.session_started_at_ms),
        session_elapsed_ms: runtime.as_ref().map(|value| value.session_elapsed_ms),
        game_name,
        thumbnail_url,
        roblox_version,
        a7mc_version: env!("CARGO_PKG_VERSION"),
        auth_active: auth.is_active(),
        player,
        player_count: runtime.as_ref().map(|value| value.player_count),
        server_capacity,
        ping_ms: runtime.as_ref().and_then(|value| value.ping_ms),
        character: character_dto(runtime.as_ref()),
        player_mods,
        player_roster: player_roster_dto(runtime.as_ref(), runtime_error, server_players),
        player_actions: runtime
            .as_ref()
            .map(|value| value.player_actions.clone().into())
            .unwrap_or_default(),
        waypoints: waypoint_dtos(&latest.settings),
        custom_teams: custom_team_dtos(&latest.settings),
    })
}

#[tauri::command]
pub(crate) async fn get_v2_server_list(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
    target_generation: String,
    cursor: Option<String>,
    sort_order: Option<String>,
    exclude_full_games: Option<bool>,
) -> Result<V2ServerListDto, String> {
    auth.require_active()?;
    require_target_generation(&state.snapshot(), &target_generation)?;
    let runtime_before = runtime.home_snapshot()?;
    let place_id = runtime_before
        .place_id
        .ok_or_else(|| "current Roblox Place ID is unavailable".to_string())?;
    let cursor = normalize_server_cursor(cursor)?;
    let sort_order = parse_server_sort(sort_order.as_deref())?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .map_err(|error| error.to_string())?;
    let list = public_servers(
        &client,
        target_generation.clone(),
        place_id,
        runtime_before.job_id,
        cursor,
        sort_order,
        exclude_full_games.unwrap_or(false),
    )
    .await?;

    require_target_generation(&state.snapshot(), &target_generation)?;
    Ok(list)
}

#[tauri::command]
pub(crate) fn launch_v2_server(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
    target_generation: String,
    server_id: Option<String>,
) -> Result<V2ServerLaunchDto, String> {
    auth.require_active()?;
    require_target_generation(&state.snapshot(), &target_generation)?;
    let snapshot = runtime.home_snapshot()?;
    let place_id = snapshot
        .place_id
        .ok_or_else(|| "current Roblox Place ID is unavailable".to_string())?;
    let current = snapshot.job_id.as_deref();
    let server_id = match server_id {
        Some(server_id) => normalize_server_id(&server_id)?,
        None => current
            .map(normalize_server_id)
            .transpose()?
            .ok_or_else(|| "current Roblox Job ID is unavailable".to_string())?,
    };
    let uri = server_launch_uri(place_id, &server_id)?;

    require_target_generation(&state.snapshot(), &target_generation)?;
    crate::platform::shell::open_uri(&uri)?;
    monitor_v2_server_launch(app, target_generation.clone(), place_id, server_id.clone());
    Ok(V2ServerLaunchDto {
        target_generation,
        place_id: place_id.to_string(),
        rejoin: current.is_some_and(|current| current.eq_ignore_ascii_case(&server_id)),
        server_id,
        launch_requested: true,
    })
}

fn monitor_v2_server_launch(
    app: tauri::AppHandle,
    source_generation: String,
    place_id: u64,
    server_id: String,
) {
    tauri::async_runtime::spawn_blocking(move || {
        let started = Instant::now();
        let mut rescans = 0usize;
        let mut last_rescan = None;
        let mut launch_transition_observed = false;
        while started.elapsed() < __server_launch_monitor_timeout {
            std::thread::sleep(__server_launch_monitor_interval);
            let Some(auth) = app.try_state::<AuthControl>() else {
                return;
            };
            if !auth.is_active() {
                return;
            }
            let Some(state) = app.try_state::<SharedState>() else {
                return;
            };
            let snapshot = state.snapshot();
            if snapshot
                .target_place_id
                .is_some_and(|current| current != place_id)
            {
                return;
            }
            let attached = snapshot.connection == ConnectionStatus::Attached
                && snapshot.target_identity_verified;
            let Some(runtime) = app.try_state::<RuntimeControl>() else {
                return;
            };
            let current_job_id = runtime
                .home_snapshot()
                .ok()
                .and_then(|current| current.job_id);
            let expected_server_attached = attached
                && current_job_id
                    .as_deref()
                    .is_some_and(|current| current.eq_ignore_ascii_case(&server_id));
            let source_is_current =
                snapshot.target_generation.as_deref() == Some(source_generation.as_str());
            if !attached || !source_is_current || !expected_server_attached {
                launch_transition_observed = true;
            }
            if server_launch_complete(
                launch_transition_observed,
                source_is_current,
                expected_server_attached,
            ) {
                return;
            }
            let cooldown_elapsed = last_rescan
                .is_none_or(|last: Instant| last.elapsed() >= __server_launch_rescan_cooldown);
            if rescans < __server_launch_rescan_limit
                && started.elapsed() >= __server_launch_rescan_delay
                && cooldown_elapsed
                && server_launch_rescan_needed(
                    launch_transition_observed,
                    attached,
                    source_is_current,
                )
            {
                rescans = rescans.saturating_add(1);
                last_rescan = Some(Instant::now());
                let _ = runtime.rescan_game();
            }
        }
    });
}

fn server_launch_complete(
    transition_observed: bool,
    source_is_current: bool,
    expected_server_attached: bool,
) -> bool {
    transition_observed && !source_is_current && expected_server_attached
}

fn server_launch_rescan_needed(
    transition_observed: bool,
    attached: bool,
    source_is_current: bool,
) -> bool {
    transition_observed && (!attached || source_is_current)
}

#[tauri::command]
pub(crate) fn get_v2_waypoints(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<Vec<V2WaypointDto>, String> {
    auth.require_active()?;

    Ok(waypoint_dtos(&state.snapshot().settings))
}

#[tauri::command]
pub(crate) fn save_v2_waypoint(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
    target_generation: String,
    name: String,
) -> Result<V2WaypointDto, String> {
    auth.require_active()?;
    require_waypoint_target(&state.snapshot(), &target_generation)?;
    let position = runtime.waypoint_position(target_generation.clone())?;
    let waypoint = save_waypoint_settings(
        state.inner(),
        &target_generation,
        name,
        position,
        AppSettings::save,
    )?;
    app.emit("app://state", &state.snapshot())
        .map_err(|error| error.to_string())?;

    Ok(waypoint)
}

#[tauri::command]
pub(crate) fn delete_v2_waypoint(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    waypoint_id: String,
) -> Result<Vec<V2WaypointDto>, String> {
    auth.require_active()?;
    let waypoint_id = normalize_waypoint_uuid(&waypoint_id, "waypoint ID")?;
    let waypoints = delete_waypoint_settings(state.inner(), &waypoint_id, AppSettings::save)?;
    app.emit("app://state", &state.snapshot())
        .map_err(|error| error.to_string())?;

    Ok(waypoints)
}

#[tauri::command(async)]
pub(crate) fn set_v2_waypoint_teleport(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    runtime: tauri::State<'_, RuntimeControl>,
    target_generation: String,
    waypoint_id: String,
    ticket: Option<String>,
) -> Result<WaypointTeleportDto, String> {
    auth.require_active()?;
    require_waypoint_target(&state.snapshot(), &target_generation)?;
    let waypoint_id = normalize_waypoint_uuid(&waypoint_id, "waypoint ID")?;
    let ticket = ticket
        .map(|ticket| normalize_waypoint_uuid(&ticket, "waypoint ticket"))
        .transpose()?;
    let waypoint = state
        .read(|current| {
            current
                .settings
                .universal
                .utilities
                .waypoints
                .iter()
                .find(|waypoint| waypoint.id == waypoint_id)
                .cloned()
        })
        .ok_or_else(|| "waypoint no longer exists".to_string())?;

    runtime.waypoint_teleport(
        waypoint.id,
        waypoint.place_id,
        waypoint.position,
        ticket,
        target_generation,
    )
}

fn waypoint_dtos(settings: &AppSettings) -> Vec<V2WaypointDto> {
    settings
        .universal
        .utilities
        .waypoints
        .iter()
        .map(Into::into)
        .collect()
}

fn save_waypoint_settings(
    state: &SharedState,
    target_generation: &str,
    name: String,
    position: WaypointPositionDto,
    save: impl FnOnce(&AppSettings) -> Result<(), String>,
) -> Result<V2WaypointDto, String> {
    let name = normalize_waypoint_name(&name)?;
    let waypoint = crate::settings::UniversalWaypointSettings {
        id: uuid::Uuid::new_v4().hyphenated().to_string(),
        name,
        place_id: position.place_id,
        position: position.position,
        created_at_ms: crate::shared::time::unix_ms().max(1),
    };
    state
        .commit_settings_with(
            None,
            |current| {
                require_waypoint_target(current, target_generation)?;
                let mut next = current.settings.clone();
                if next.universal.utilities.waypoints.len() >= 32 {
                    return Err("Universal waypoints are limited to 32 entries".to_string());
                }
                next.universal.utilities.waypoints.push(waypoint.clone());

                Ok((next, V2WaypointDto::from(&waypoint)))
            },
            save,
        )
        .map(|(_, waypoint)| waypoint)
        .map_err(|error| error.to_string())
}

fn delete_waypoint_settings(
    state: &SharedState,
    waypoint_id: &str,
    save: impl FnOnce(&AppSettings) -> Result<(), String>,
) -> Result<Vec<V2WaypointDto>, String> {
    state
        .commit_settings_with(
            None,
            |current| {
                let mut next = current.settings.clone();
                let before = next.universal.utilities.waypoints.len();
                next.universal
                    .utilities
                    .waypoints
                    .retain(|waypoint| waypoint.id != waypoint_id);
                if next.universal.utilities.waypoints.len() == before {
                    return Err("waypoint no longer exists".to_string());
                }
                let waypoints = waypoint_dtos(&next);

                Ok((next, waypoints))
            },
            save,
        )
        .map(|(_, waypoints)| waypoints)
        .map_err(|error| error.to_string())
}

fn require_waypoint_target(
    state: &crate::state::AppStateDto,
    target_generation: &str,
) -> Result<(), String> {
    if target_generation.is_empty()
        || target_generation.len() > 64
        || state.target_generation.as_deref() != Some(target_generation)
    {
        return Err("target session changed; refresh the waypoint state".to_string());
    }
    if !state
        .selected_game
        .is_some_and(GameProfile::uses_universal_runtime)
    {
        return Err("select Universal before using waypoints".to_string());
    }

    Ok(())
}

fn normalize_waypoint_name(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 48 || value.chars().any(char::is_control) {
        return Err("waypoint name must contain 1 to 48 visible characters".to_string());
    }

    Ok(value.to_string())
}

fn normalize_waypoint_uuid(value: &str, label: &str) -> Result<String, String> {
    uuid::Uuid::parse_str(value.trim())
        .map(|value| value.hyphenated().to_string())
        .map_err(|_| format!("{label} is invalid"))
}

fn character_dto(runtime: Option<&HomeSnapshot>) -> V2CharacterDto {
    let Some(player) = runtime.and_then(|runtime| runtime.local_player.as_ref()) else {
        return V2CharacterDto {
            rig: None,
            humanoid: false,
            root_part: false,
            health: None,
            max_health: None,
            state: "detached",
        };
    };
    let rig = if player.parts.contains_key("UpperTorso") {
        Some("R15")
    } else if player.parts.contains_key("Torso") {
        Some("R6")
    } else {
        None
    };
    V2CharacterDto {
        rig,
        humanoid: player.health.is_finite() || player.max_health.is_finite(),
        root_part: player.position.is_some() || player.parts.contains_key("HumanoidRootPart"),
        health: player.health.is_finite().then_some(player.health),
        max_health: player.max_health.is_finite().then_some(player.max_health),
        state: life_state_label(player.life_state),
    }
}

fn require_target_generation(
    state: &crate::state::AppStateDto,
    target_generation: &str,
) -> Result<(), String> {
    if target_generation.is_empty()
        || target_generation.len() > 64
        || state.target_generation.as_deref() != Some(target_generation)
    {
        return Err("target session changed; refresh the server list".to_string());
    }
    if !state
        .selected_game
        .is_some_and(GameProfile::uses_universal_runtime)
    {
        return Err("select Universal before using server actions".to_string());
    }

    Ok(())
}

fn normalize_server_cursor(cursor: Option<String>) -> Result<Option<String>, String> {
    let Some(cursor) = cursor else {
        return Ok(None);
    };
    let cursor = cursor.trim();
    if cursor.is_empty() {
        return Ok(None);
    }
    if cursor.len() > 2_048
        || !cursor
            .chars()
            .all(|value| value.is_ascii_alphanumeric() || "+/=_-".contains(value))
    {
        return Err("server list cursor is invalid".to_string());
    }

    Ok(Some(cursor.to_string()))
}

fn parse_server_sort(value: Option<&str>) -> Result<&'static str, String> {
    match value.unwrap_or("asc").trim().to_ascii_lowercase().as_str() {
        "asc" => Ok("Asc"),
        "desc" => Ok("Desc"),
        _ => Err("server sort order must be asc or desc".to_string()),
    }
}

fn normalize_server_id(value: &str) -> Result<String, String> {
    uuid::Uuid::parse_str(value.trim())
        .map(|value| value.hyphenated().to_string())
        .map_err(|_| "Roblox server ID is invalid".to_string())
}

fn server_launch_uri(place_id: u64, server_id: &str) -> Result<String, String> {
    if place_id == 0 {
        return Err("Roblox Place ID is invalid".to_string());
    }
    let server_id = normalize_server_id(server_id)?;

    Ok(format!(
        "roblox://experiences/start?placeId={place_id}&gameInstanceId={server_id}"
    ))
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
        GameProfile::Hypershot => "Hypershot",
        GameProfile::ViolenceDistrict => "Violence District",
    }
}

fn parse_player_action(value: &str) -> Result<HomePlayerAction, String> {
    match value {
        "fling" => Ok(HomePlayerAction::Fling),
        "ignore" => Ok(HomePlayerAction::Ignore),
        "priority" => Ok(HomePlayerAction::Priority),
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
        infinite_jump_enabled: mods.infinite_jump.enabled,
        anti_fling_enabled: mods.anti_fling.enabled,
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
        infinite_jump_enabled,
        anti_fling_enabled,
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
        infinite_jump: binding_patch(infinite_jump_enabled),
        anti_fling: binding_patch(anti_fling_enabled),
        click_tp: None,
        hitbox_extender: None,
        backtrack: None,
        target_hovering: None,
        desync: None,
        timer: None,
        camera_fov: modifier_patch(camera_fov_enabled, camera_fov_degrees),
        noclip: binding_patch(noclip_enabled),
        fly: modifier_patch(fly_enabled, fly_speed),
        float: None,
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
            fling: value.fling,
            fling_sequence: value.fling_sequence,
            fling_status: value.fling_status,
            fling_error: value.fling_error,
            spectate: value.spectate,
            track: value.track,
            priority: value.priority.into_iter().collect(),
            ignored: value.ignored.into_iter().collect(),
        }
    }
}

impl From<&crate::settings::UniversalWaypointSettings> for V2WaypointDto {
    fn from(value: &crate::settings::UniversalWaypointSettings) -> Self {
        Self {
            id: value.id.clone(),
            name: value.name.clone(),
            place_id: value.place_id.to_string(),
            position: value.position,
            created_at_ms: value.created_at_ms,
        }
    }
}
