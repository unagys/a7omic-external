use std::sync::Arc;

use parking_lot::Mutex;

use super::*;

#[test]
fn roster_polling_stays_at_twenty_hertz() {
    assert_eq!(ROSTER_POLL_INTERVAL, std::time::Duration::from_millis(50));
}
use crate::shared::shared_math::Vec3;

fn player(player_address: usize, character_address: usize) -> PlayerSnapshot {
    PlayerSnapshot {
        key: PlayerKey {
            player_address,
            generation: 0,
        },
        address: character_address,
        character_address,
        name: format!("player-{player_address}"),
        display_name: format!("Player {player_address}"),
        health: 100.0,
        max_health: 100.0,
        position: Some(Vec3::default()),
        ..Default::default()
    }
}

#[test]
fn roster_add_remove_and_respawn_have_stable_generations() {
    let mut service = PlayerService::default();
    let added = Arc::new(Mutex::new(Vec::new()));
    let added_events = Arc::clone(&added);
    let _added = service
        .on_player_added
        .connect(move |event| added_events.lock().push(event.player.key));
    let changed = Arc::new(Mutex::new(Vec::new()));
    let changed_events = Arc::clone(&changed);
    let _changed = service
        .on_player_character_changed
        .connect(move |event| changed_events.lock().push(event.clone()));
    let removed = Arc::new(Mutex::new(Vec::new()));
    let removed_events = Arc::clone(&removed);
    let _removed = service
        .on_player_removed
        .connect(move |event| removed_events.lock().push(event.player.key));

    service.commit_roster(vec![player(10, 100)], 1).unwrap();
    service.commit_roster(vec![player(10, 101)], 2).unwrap();
    service.commit_roster(Vec::new(), 3).unwrap();

    assert_eq!(
        added.lock().as_slice(),
        &[PlayerKey {
            player_address: 10,
            generation: 1
        }]
    );
    assert_eq!(changed.lock()[0].previous.generation, 1);
    assert_eq!(changed.lock()[0].current.generation, 2);
    assert_eq!(removed.lock()[0].generation, 2);
}

#[test]
fn every_cached_field_emits_only_on_an_actual_diff() {
    let mut service = PlayerService::default();
    let calls = Arc::new(Mutex::new(Vec::new()));
    macro_rules! track {
        ($signal:expr, $name:literal) => {{
            let calls = Arc::clone(&calls);
            $signal.connect(move |_| calls.lock().push($name))
        }};
    }

    let _position = track!(service.on_player_position_moved, "position");
    let _velocity = track!(service.on_player_velocity_changed, "velocity");
    let _health = track!(service.on_player_health_changed, "health");
    let _team = track!(service.on_player_team_changed, "team");
    let _tool = track!(service.on_player_tool_changed, "tool");
    let _forcefield = track!(service.on_player_forcefield_changed, "forcefield");
    let _identity = track!(service.on_player_identity_changed, "identity");

    let initial = player(10, 100);
    service.commit_roster(vec![initial.clone()], 1).unwrap();
    service.commit_roster(vec![initial.clone()], 2).unwrap();
    assert!(calls.lock().is_empty());

    let mut changed = initial;
    changed.position = Some(Vec3 {
        x: 1.0,
        y: 2.0,
        z: 3.0,
    });
    changed.root_velocity = Some(Vec3 {
        x: 4.0,
        y: 5.0,
        z: 6.0,
    });
    changed.health = 50.0;
    changed.teammate = true;
    changed.equipped_tool = Some("Sword".to_string());
    changed.forcefield = true;
    changed.display_name = "Changed".to_string();
    service.commit_roster(vec![changed], 3).unwrap();

    let mut actual = calls.lock().clone();
    actual.sort_unstable();
    assert_eq!(
        actual,
        vec![
            "forcefield",
            "health",
            "identity",
            "position",
            "team",
            "tool",
            "velocity"
        ]
    );
}

#[test]
fn motion_updates_ignore_unknown_or_stale_characters() {
    let mut service = PlayerService::default();
    let mut current = player(10, 100);
    current.parts = std::collections::HashMap::from([
        ("Head".to_string(), Vec3::default()),
        ("StalePart".to_string(), Vec3::default()),
    ]);
    current.part_rotations = std::collections::HashMap::from([
        ("Head".to_string(), Default::default()),
        ("StalePart".to_string(), Default::default()),
    ]);
    service.commit_roster(vec![current], 1).unwrap();
    let calls = Arc::new(Mutex::new(0));
    let motion_calls = Arc::clone(&calls);
    let _connection = service
        .on_player_position_moved
        .connect(move |_| *motion_calls.lock() += 1);

    service.commit_motion(
        &[PlayerMotionSample {
            player_address: 10,
            character_address: 99,
            position: Some(Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            }),
            ..Default::default()
        }],
        2,
    );
    service.commit_motion(
        &[PlayerMotionSample {
            player_address: 99,
            character_address: 100,
            position: Some(Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            }),
            ..Default::default()
        }],
        3,
    );
    service.commit_motion(
        &[PlayerMotionSample {
            player_address: 10,
            character_address: 100,
            position: Some(Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            }),
            full_pose: true,
            parts: std::collections::HashMap::from([("Head".to_string(), Vec3::default())]),
            part_rotations: std::collections::HashMap::from([(
                "Head".to_string(),
                Default::default(),
            )]),
            ..Default::default()
        }],
        4,
    );

    assert_eq!(*calls.lock(), 1);
    let snapshot = service.snapshot();
    assert_eq!(snapshot.players[0].parts.len(), 1);
    assert_eq!(snapshot.players[0].part_rotations.len(), 1);
    assert!(!snapshot.players[0].parts.contains_key("StalePart"));
    assert!(!snapshot.players[0].part_rotations.contains_key("StalePart"));
}

#[test]
fn invalid_roster_never_erases_the_last_good_snapshot() {
    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], 1).unwrap();

    let invalid = player(0, 0);
    assert!(service.commit_roster(vec![invalid], 2).is_err());

    assert_eq!(service.snapshot().players.len(), 1);
    assert_eq!(service.snapshot().players[0].key.player_address, 10);
}
