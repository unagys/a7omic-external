use super::*;
use std::collections::HashMap;
use std::sync::Arc;

use crate::services::players::{
    PlayerControlState, PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus,
    PlayerSnapshot,
};
use crate::shared::shared_math::Vec3;

#[test]
fn player_actions_use_a_closed_command_set() {
    assert_eq!(parse_player_action("fling"), Ok(HomePlayerAction::Fling));
    assert_eq!(parse_player_action("ignore"), Ok(HomePlayerAction::Ignore));
    assert_eq!(
        parse_player_action("priority"),
        Ok(HomePlayerAction::Priority)
    );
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
fn server_inputs_are_bounded_and_launch_uris_are_canonical() {
    assert_eq!(parse_server_sort(None), Ok("Asc"));
    assert_eq!(parse_server_sort(Some("DESC")), Ok("Desc"));
    assert!(parse_server_sort(Some("fastest")).is_err());
    assert_eq!(normalize_server_cursor(Some("  ".to_string())), Ok(None));
    assert_eq!(
        normalize_server_cursor(Some("abc+/=_-123".to_string())),
        Ok(Some("abc+/=_-123".to_string()))
    );
    assert!(normalize_server_cursor(Some("bad cursor".to_string())).is_err());
    assert_eq!(
        server_launch_uri(1818, "ABCDEF12-3456-4789-ABCD-EF1234567890").unwrap(),
        "roblox://experiences/start?placeId=1818&gameInstanceId=abcdef12-3456-4789-abcd-ef1234567890"
    );
    assert!(server_launch_uri(0, "abcdef12-3456-4789-abcd-ef1234567890").is_err());
    assert!(server_launch_uri(1818, "wrong").is_err());
}

#[test]
fn rejoin_waits_for_a_real_runtime_transition_and_settled_snapshot() {
    assert!(!server_launch_complete(false, true, true));
    assert!(!server_launch_rescan_needed(false, true, true));

    assert!(!server_launch_complete(true, true, false));
    assert!(server_launch_rescan_needed(true, true, true));

    assert!(!server_launch_complete(true, false, false));
    assert!(!server_launch_rescan_needed(true, true, false));

    assert!(server_launch_complete(true, false, true));
    assert!(!server_launch_rescan_needed(true, true, false));
}

#[test]
fn unavailable_runtime_is_not_reported_as_an_empty_roster() {
    let roster = player_roster_dto(None, Some("game is not attached".to_string()), Vec::new());

    assert_eq!(roster.status, "unavailable");
    assert_eq!(roster.error.as_deref(), Some("game is not attached"));
}

#[test]
fn home_character_and_roster_publish_current_player_facts() {
    let mut parts = HashMap::new();
    parts.insert("UpperTorso".to_string(), Vec3::default());
    let player = PlayerSnapshot {
        key: PlayerKey {
            player_address: 55,
            generation: 8,
        },
        character_address: 66,
        user_id: Some(245),
        name: "alpha".to_string(),
        display_name: "Alpha".to_string(),
        team_name: Some("Red".to_string()),
        health: 82.5,
        max_health: 100.0,
        life_state: PlayerLifeState::Alive,
        control: PlayerControlState {
            friend: true,
            priority: true,
            custom_team_id: Some("abcdef12-3456-4789-abcd-ef1234567890".to_string()),
            custom_team_name: Some("allies".to_string()),
            custom_ally: true,
            ..Default::default()
        },
        distance: 30.0,
        position: Some(Vec3::default()),
        parts,
        ..Default::default()
    };
    let runtime = HomeSnapshot {
        universe_id: Some(1),
        place_id: Some(2),
        job_id: Some("abcdef12-3456-4789-abcd-ef1234567890".to_string()),
        server_region: Some("United States".to_string()),
        session_started_at_ms: 5,
        session_elapsed_ms: 10,
        user_id: Some(245),
        name: "alpha".to_string(),
        display_name: "Alpha".to_string(),
        player_count: 1,
        ping_ms: Some(25.0),
        local_player: Some(player.clone()),
        player_roster: PlayerRosterSnapshot {
            sequence: 8,
            updated_at_ms: 10,
            status: PlayerRosterStatus::Ready,
            error: None,
            players: Arc::from([player]),
        },
        player_actions: HomePlayerActions::default(),
    };

    let character = character_dto(Some(&runtime));
    assert_eq!(character.rig, Some("R15"));
    assert!(character.humanoid);
    assert!(character.root_part);
    assert_eq!(character.health, Some(82.5));
    assert_eq!(character.max_health, Some(100.0));
    assert_eq!(character.state, "alive");

    let players =
        serde_json::to_value(server_player_details(Some(&runtime), &HashMap::new())).unwrap();
    assert_eq!(players[0]["player_generation"], "8");
    assert_eq!(players[0]["health"], 82.5);
    assert_eq!(players[0]["max_health"], 100.0);
    assert_eq!(players[0]["distance"], 30.0);
    assert_eq!(players[0]["team_name"], "Red");
    assert_eq!(players[0]["friend"], true);
    assert_eq!(players[0]["priority"], true);
    assert_eq!(players[0]["ignored"], false);
    assert_eq!(
        players[0]["custom_team_id"],
        "abcdef12-3456-4789-abcd-ef1234567890"
    );
    assert_eq!(players[0]["custom_team_name"], "allies");
    assert_eq!(players[0]["custom_ally"], true);
    assert_eq!(players[0]["teammate"], true);
    assert_eq!(players[0]["life_state"], "alive");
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
            infinite_jump_enabled: Some(true),
            anti_fling_enabled: Some(true),
            fly_enabled: Some(false),
            fly_speed: Some(80.0),
            ..Default::default()
        }))
        .unwrap();

    let mods = get_home_player_mods(&settings, Some(GameProfile::Universal));
    assert!(mods.walkspeed_enabled);
    assert_eq!(mods.walkspeed, 64.0);
    assert!(mods.infinite_jump_enabled);
    assert!(mods.anti_fling_enabled);
    assert!(!mods.fly_enabled);
    assert_eq!(mods.fly_speed, 80.0);
    assert!(!mods.jump_power_enabled);
    assert_eq!(mods.jump_power, 50.0);
    let value = serde_json::to_value(&mods).unwrap();
    assert!(value.get("jump").is_none());
    assert!(value.get("jump_mode").is_none());
}

#[test]
fn failed_save_keeps_home_settings_and_revision_unchanged() {
    let state = SharedState::with_settings(AppSettings::default());
    let before = state.snapshot();
    let result = update_home_mods(
        &state,
        PlayerModsPatch {
            walkspeed_enabled: Some(true),
            walkspeed: Some(64.0),
            ..Default::default()
        },
        |_| Err("injected save failure".to_string()),
    );

    assert_eq!(result.unwrap_err(), "injected save failure");
    let after = state.snapshot();
    assert_eq!(after.settings, before.settings);
    assert_eq!(after.settings_revision, before.settings_revision);
}

#[test]
fn successful_save_commits_home_settings_once() {
    let state = SharedState::with_settings(AppSettings::default());
    let result = update_home_mods(
        &state,
        PlayerModsPatch {
            walkspeed_enabled: Some(true),
            walkspeed: Some(64.0),
            ..Default::default()
        },
        |settings| {
            assert!(settings.universal.player_mods.walkspeed.binding.enabled);
            Ok(())
        },
    )
    .unwrap();

    assert!(result.walkspeed_enabled);
    assert_eq!(state.snapshot().settings_revision, 1);
}

#[test]
fn waypoint_save_and_delete_are_atomic_and_canonical() {
    let state = SharedState::with_settings(AppSettings::default());
    state.update(|current| {
        current.selected_game = Some(GameProfile::Universal);
        current.target_generation = Some("test-session".to_string());
    });
    let waypoint = save_waypoint_settings(
        &state,
        "test-session",
        "  spawn  ".to_string(),
        WaypointPositionDto {
            place_id: 1818,
            position: Vec3 {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            },
            sampled_at_ms: 5,
        },
        |settings| settings.validate_for_persistence(),
    )
    .unwrap();

    assert_eq!(waypoint.name, "spawn");
    assert_eq!(waypoint.place_id, "1818");
    assert_eq!(waypoint.position.x, 1.0);
    assert!(uuid::Uuid::parse_str(&waypoint.id).is_ok());
    assert_eq!(state.snapshot().settings_revision, 1);

    let remaining = delete_waypoint_settings(&state, &waypoint.id, |settings| {
        settings.validate_for_persistence()
    })
    .unwrap();
    assert!(remaining.is_empty());
    assert_eq!(state.snapshot().settings_revision, 2);
}

#[test]
fn failed_waypoint_save_keeps_settings_unchanged() {
    let state = SharedState::with_settings(AppSettings::default());
    state.update(|current| {
        current.selected_game = Some(GameProfile::Universal);
        current.target_generation = Some("test-session".to_string());
    });
    let before = state.snapshot();
    let result = save_waypoint_settings(
        &state,
        "test-session",
        "spawn".to_string(),
        WaypointPositionDto {
            place_id: 1818,
            position: Vec3::default(),
            sampled_at_ms: 5,
        },
        |_| Err("injected save failure".to_string()),
    );

    assert_eq!(result.unwrap_err(), "injected save failure");
    let after = state.snapshot();
    assert_eq!(after.settings, before.settings);
    assert_eq!(after.settings_revision, before.settings_revision);
}

#[test]
fn waypoint_inputs_reject_stale_targets_and_invalid_ids() {
    let state = SharedState::with_settings(AppSettings::default());
    let position = WaypointPositionDto {
        place_id: 1818,
        position: Vec3::default(),
        sampled_at_ms: 5,
    };

    assert!(
        save_waypoint_settings(&state, "stale", "spawn".to_string(), position, |_| {
            Ok(())
        })
        .is_err()
    );
    assert!(normalize_waypoint_name("\n").is_err());
    assert!(normalize_waypoint_name(&"a".repeat(49)).is_err());
    assert_eq!(
        normalize_waypoint_uuid("ABCDEF12-3456-4789-ABCD-EF1234567890", "waypoint ID").unwrap(),
        "abcdef12-3456-4789-abcd-ef1234567890"
    );
    assert!(normalize_waypoint_uuid("wrong", "waypoint ID").is_err());
}
