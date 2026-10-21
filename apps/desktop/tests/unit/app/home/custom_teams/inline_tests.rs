use std::sync::Arc;

use super::*;
use crate::services::players::{PlayerKey, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot};

fn state() -> SharedState {

    let state = SharedState::with_settings(AppSettings::default());
    state.update(|current| {

        current.selected_game = Some(GameProfile::Universal);
        current.target_generation = Some("test-session".to_string());

    });
    state

}

fn member() -> UniversalCustomTeamMemberSettings {

    UniversalCustomTeamMemberSettings { user_id: Some(245), name: "Nova".to_string(), bot: false }

}

#[test]
fn team_create_move_and_delete_are_atomic() {

    let state = state();
    let first = save_custom_team_settings(&state, None, "  allies  ".to_string(), true, |settings| {
        settings.validate_for_persistence()
    })
    .unwrap();
    let second = save_custom_team_settings(&state, None, "enemies".to_string(), false, |settings| {
        settings.validate_for_persistence()
    })
    .unwrap();

    let teams = set_custom_team_member_settings(&state, "test-session", &first.id, member(), true, |settings| settings.validate_for_persistence())
    .unwrap();
    assert_eq!(teams[0].members.len(), 1);

    let moved = set_custom_team_member_settings(&state, "test-session", &second.id, member(), true, |settings| settings.validate_for_persistence())
    .unwrap();
    assert!(
        moved
            .iter()
            .find(|team| team.id == first.id)
            .unwrap()
            .members
            .is_empty()
    );
    assert_eq!(
        moved
            .iter()
            .find(|team| team.id == second.id)
            .unwrap()
            .members
            .len(),
        1
    );

    let remaining =
        delete_custom_team_settings(&state, &first.id, |settings| {
            settings.validate_for_persistence()
        }).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, second.id);

}

#[test]
fn failed_team_save_keeps_settings_and_revision_unchanged() {

    let state = state();
    let before = state.snapshot();
    let result = save_custom_team_settings(&state, None, "allies".to_string(), true, |_| {
        Err("injected save failure".to_string())
    });

    assert_eq!(result.unwrap_err(), "injected save failure");
    let after = state.snapshot();
    assert_eq!(after.settings, before.settings);
    assert_eq!(after.settings_revision, before.settings_revision);

}

#[test]
fn player_resolution_requires_the_current_identity_and_generation() {

    let player = PlayerSnapshot {
        key: PlayerKey { player_address: 55, generation: 8 },
        user_id: Some(245),
        name: "Nova".to_string(),
        ..Default::default()
    };
    let runtime = HomeSnapshot {
        universe_id: None,
        place_id: Some(1818),
        job_id: None,
        server_region: None,
        session_started_at_ms: 1,
        session_elapsed_ms: 1,
        user_id: Some(1),
        name: "local".to_string(),
        display_name: "Local".to_string(),
        player_count: 2,
        ping_ms: None,
        local_player: None,
        player_roster: PlayerRosterSnapshot {
            sequence: 8,
            updated_at_ms: 1,
            status: PlayerRosterStatus::Ready,
            error: None,
            players: Arc::from([player]),
        },
        player_actions: HomePlayerActions::default(),
    };
    let selected = V2PlayerSelectorDto {
        user_id: Some(245),
        name: "Nova".to_string(),
        player_address: None,
        bot: None,
        player_generation: "8".to_string(),
        target_generation: "test-session".to_string(),
    };

    assert_eq!(
        resolve_custom_team_member(&runtime, &selected),
        Ok(member())
    );
    let stale = V2PlayerSelectorDto { player_generation: "7".to_string(), ..selected };
    assert!(resolve_custom_team_member(&runtime, &stale).is_err());

}
