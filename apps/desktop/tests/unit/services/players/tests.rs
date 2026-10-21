#![allow(non_upper_case_globals)]
use std::sync::Arc;

use parking_lot::Mutex;

use super::*;

fn sample_time(id: u64) -> SampleTime {

    static base: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let at = *base.get_or_init(std::time::Instant::now) + std::time::Duration::from_nanos(id);

    SampleTime { id, at, unix_ms: id }

}

#[test]
fn roster_polling_stays_at_twenty_hertz() {

    assert_eq!(roster_poll_interval, std::time::Duration::from_millis(50));

}

#[test]
fn equal_wall_times_do_not_let_delayed_roster_replace_newer_motion() {

    let mut service = PlayerService::default();
    let first = SampleTime { unix_ms: 100, ..sample_time(1) };
    let discovery = SampleTime { unix_ms: 100, ..sample_time(2) };
    let motion = SampleTime { unix_ms: 100, ..sample_time(3) };
    service.commit_roster(vec![player(10, 100)], first).unwrap();
    let before = service.snapshot();
    let position = Vec3 { x: 42.0, y: 0.0, z: 0.0 };
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(position),
        ..Default::default()
    };
    service.commit_motion(&[sample], motion);

    let mut metadata = player(10, 100);
    metadata.health = 50.0;
    service.commit_roster(vec![metadata], discovery).unwrap();
    let snapshot = service.snapshot();

    assert_eq!(snapshot.players[0].position, Some(position));
    assert_eq!(snapshot.players[0].health, 50.0);
    assert_eq!(snapshot.players[0].sample_time, Some(motion));
    assert_eq!(snapshot.sample_time, Some(motion));

}

#[test]
fn newer_motion_survives_wall_clock_rollback() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], SampleTime { unix_ms: 100, ..sample_time(1) }).unwrap();
    let before = service.snapshot();
    let position = Vec3 { x: 42.0, y: 0.0, z: 0.0 };
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(position),
        ..Default::default()
    };
    let capture = SampleTime { unix_ms: 50, ..sample_time(2) };

    service.commit_motion(&[sample], capture);
    let snapshot = service.snapshot();

    assert_eq!(snapshot.players[0].position, Some(position));
    assert_eq!(snapshot.sample_time, Some(capture));
    assert_eq!(snapshot.updated_at_ms, 50);
    assert_eq!(snapshot.sequence, before.sequence + 1);

}

#[test]
fn replayed_capture_does_not_clone_publish_or_emit_events() {

    let mut service = PlayerService::default();
    let capture = SampleTime { unix_ms: 100, ..sample_time(2) };
    service.commit_roster(vec![player(10, 100)], capture).unwrap();
    let before = service.snapshot();
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    let events = Arc::new(Mutex::new(Vec::new()));
    let observed = Arc::clone(&events);
    let _connection = service.on_player_position_moved.connect(move |event| observed.lock().push(event.updated_at_ms));

    service.commit_motion(&[sample], SampleTime { unix_ms: 200, ..capture });
    service.commit_roster(vec![player(10, 101)], SampleTime { unix_ms: 300, ..sample_time(1) }).unwrap();
    let snapshot = service.snapshot();

    assert!(Arc::ptr_eq(&snapshot.players, &before.players));
    assert_eq!(snapshot.sequence, before.sequence);
    assert_eq!(snapshot.players[0].character_address, 100);
    assert!(events.lock().is_empty());

}

#[test]
fn clear_fence_rejects_captures_started_before_the_reset() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    service.clear(sample_time(3));
    let cleared = service.snapshot();

    service.commit_roster(vec![player(10, 100)], SampleTime { unix_ms: 100, ..sample_time(2) }).unwrap();
    service.commit_roster(vec![player(10, 100)], SampleTime { unix_ms: 200, ..sample_time(3) }).unwrap();
    let rejected = service.snapshot();

    assert!(rejected.players.is_empty());
    assert!(Arc::ptr_eq(&cleared.players, &rejected.players));
    assert_eq!(cleared.sequence, rejected.sequence);
    assert_eq!(rejected.sample_time, None);

    service.commit_roster(vec![player(10, 100)], SampleTime { unix_ms: 50, ..sample_time(4) }).unwrap();
    assert_eq!(service.snapshot().players.len(), 1);

}

#[test]
fn clearing_an_empty_service_still_fences_inflight_discovery() {

    let mut service = PlayerService::default();
    let pending = SampleTime::capture().unwrap();
    service.clear(SampleTime::barrier(50));
    let before = service.snapshot();

    service.commit_roster(vec![player(10, 100)], pending).unwrap();
    let rejected = service.snapshot();

    assert!(rejected.players.is_empty());
    assert_eq!(rejected.sequence, before.sequence);

    service.commit_roster(vec![player(10, 100)], SampleTime::capture().unwrap()).unwrap();
    assert_eq!(service.snapshot().players.len(), 1);

}

#[test]
fn cleared_player_identity_cannot_be_rejuvenated_by_a_motion_completion() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let before = service.snapshot();
    let stale = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    service.clear(sample_time(2));
    let cleared = service.snapshot();

    service.commit_motion(std::slice::from_ref(&stale), sample_time(3));
    assert!(service.snapshot().players.is_empty());
    assert_eq!(service.snapshot().sequence, cleared.sequence);

    service.commit_roster(vec![player(10, 100)], sample_time(4)).unwrap();
    let replacement = service.snapshot();
    service.commit_motion(&[stale], sample_time(5));
    let rejected = service.snapshot();

    assert_ne!(replacement.players[0].key, before.players[0].key);
    assert!(Arc::ptr_eq(&replacement.players, &rejected.players));
    assert_eq!(rejected.sequence, replacement.sequence);

}

#[test]
fn partial_motion_retains_the_oldest_monotonic_age_separately_from_wall_time() {

    let mut service = PlayerService::default();
    let initial = SampleTime { unix_ms: 100, ..sample_time(1) };
    service.commit_roster(vec![player(10, 100), player(20, 200)], initial).unwrap();
    let before = service.snapshot();
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(Vec3::default()),
        ..Default::default()
    };
    let latest = SampleTime { unix_ms: 50, ..sample_time(2) };

    service.commit_motion(&[sample], latest);
    let snapshot = service.snapshot();

    assert_eq!(snapshot.players[0].sample_time, Some(latest));
    assert_eq!(snapshot.players[1].sample_time, Some(initial));
    assert_eq!(snapshot.sample_time, Some(initial));
    assert_eq!(snapshot.updated_at_ms, 50);

}
use crate::shared::math::Vec3;

fn player(player_address: usize, character_address: usize) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address, generation: 0 },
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
    let _added = service.on_player_added.connect(move |event| added_events.lock().push(event.player.key));
    let changed = Arc::new(Mutex::new(Vec::new()));
    let changed_events = Arc::clone(&changed);
    let _changed = service.on_player_character_changed.connect(move |event| changed_events.lock().push(event.clone()));
    let removed = Arc::new(Mutex::new(Vec::new()));
    let removed_events = Arc::clone(&removed);
    let _removed = service.on_player_removed.connect(move |event| removed_events.lock().push(event.player.key));

    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    service.commit_roster(vec![player(10, 101)], sample_time(2)).unwrap();
    service.commit_roster(Vec::new(), sample_time(3)).unwrap();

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
    let _ability = track!(service.on_player_ability_changed, "ability");
    let _forcefield = track!(service.on_player_forcefield_changed, "forcefield");
    let _identity = track!(service.on_player_identity_changed, "identity");

    let initial = player(10, 100);
    service.commit_roster(vec![initial.clone()], sample_time(1)).unwrap();
    service.commit_roster(vec![initial.clone()], sample_time(2)).unwrap();
    assert!(calls.lock().is_empty());

    let mut changed = initial;
    changed.position = Some(Vec3 { x: 1.0, y: 2.0, z: 3.0 });
    changed.root_velocity = Some(Vec3 { x: 4.0, y: 5.0, z: 6.0 });
    changed.health = 50.0;
    changed.teammate = true;
    changed.equipped_tool = Some("Sword".to_string());
    changed.equipped_ability = Some("Dash".to_string());
    changed.forcefield = true;
    changed.display_name = "Changed".to_string();
    service.commit_roster(vec![changed], sample_time(3)).unwrap();

    let mut actual = calls.lock().clone();
    actual.sort_unstable();
    assert_eq!(
        actual,
        vec![
            "ability",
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
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let calls = Arc::new(Mutex::new(0));
    let motion_calls = Arc::clone(&calls);
    let _connection = service.on_player_position_moved.connect(move |_| *motion_calls.lock() += 1);

    service.commit_motion(
        &[PlayerMotionSample {
            key: PlayerKey { player_address: 10, generation: 1 },
            character_address: 99,
            parts_generation: 1,
            position: Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
            ..Default::default()
        }],
        sample_time(2),
    );
    service.commit_motion(
        &[PlayerMotionSample {
            key: PlayerKey { player_address: 99, generation: 1 },
            character_address: 100,
            parts_generation: 1,
            position: Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
            ..Default::default()
        }],
        sample_time(3),
    );
    service.commit_motion(
        &[PlayerMotionSample {
            key: PlayerKey { player_address: 10, generation: 1 },
            character_address: 100,
            parts_generation: 1,
            position: Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
            ..Default::default()
        }],
        sample_time(4),
    );

    assert_eq!(*calls.lock(), 1);

}

#[test]
fn invalid_roster_never_erases_the_last_good_snapshot() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();

    let invalid = player(0, 0);
    assert!(service.commit_roster(vec![invalid], sample_time(2)).is_err());

    assert_eq!(service.snapshot().players.len(), 1);
    assert_eq!(service.snapshot().players[0].key.player_address, 10);

}

#[test]
fn roster_order_and_retained_snapshots_survive_membership_changes() {

    let mut service = PlayerService::default();
    let roster = vec![player(30, 300), player(10, 100), player(20, 200)];
    service.commit_roster(roster, sample_time(1)).unwrap();
    let initial = service.snapshot();
    let initial_players = initial.players.to_vec();
    assert_eq!(initial.players.iter().map(|player| player.key.player_address).collect::<Vec<_>>(), vec![10, 20, 30]);

    let roster = vec![player(20, 200), player(30, 300), player(10, 101)];
    service.commit_roster(roster, sample_time(2)).unwrap();
    let respawned = service.snapshot();
    assert_eq!(respawned.players.iter().map(|player| player.key.player_address).collect::<Vec<_>>(), vec![10, 20, 30]);
    assert_ne!(respawned.players[0].key, initial.players[0].key);
    assert_eq!(respawned.players[1].key, initial.players[1].key);
    assert_eq!(respawned.players[2].key, initial.players[2].key);
    service.commit_roster(vec![player(40, 400), player(20, 200)], sample_time(3)).unwrap();
    let replaced = service.snapshot();
    assert_eq!(replaced.players.iter().map(|player| player.key.player_address).collect::<Vec<_>>(), vec![20, 40]);

    service.commit_motion(
        &[PlayerMotionSample {
            key: replaced.players[1].key,
            character_address: 400,
            parts_generation: replaced.players[1].parts_generation,
            position: Some(Vec3 { x: 45.0, y: 0.0, z: 0.0 }),
            ..Default::default()
        }],
        sample_time(4),
    );
    assert_eq!(service.snapshot().players[1].position, Some(Vec3 { x: 45.0, y: 0.0, z: 0.0 }));
    assert_eq!(replaced.players[1].position, Some(Vec3::default()));
    service.clear(sample_time(5));
    assert!(service.snapshot().players.is_empty());
    assert_eq!(initial.players.as_ref(), initial_players.as_slice());
    assert_eq!(initial.sequence, 1);
    assert_eq!(initial.updated_at_ms, 1);
    assert_eq!(respawned.players[0].character_address, 101);

}

#[test]
fn every_retained_motion_generation_stays_immutable_and_fresh() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let changes = Arc::new(Mutex::new(0));
    let position_changes = Arc::clone(&changes);
    let _connection = service.on_player_position_moved.connect(move |_| *position_changes.lock() += 1);
    let publications = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&publications);
    let _snapshot_connection =
        service.on_snapshot_updated.connect(move |snapshot| captured.lock().push(snapshot.clone()));

    for timestamp in 2..8 {
        service.commit_motion(
            &[PlayerMotionSample {
                key: PlayerKey { player_address: 10, generation: 1 },
                character_address: 100,
                parts_generation: 1,
                position: Some(Vec3::default()),
                ..Default::default()
            }],
            sample_time(timestamp),
        );
    }
    assert_eq!(*changes.lock(), 0);
    let snapshots = publications.lock();
    assert_eq!(snapshots.len(), 6);
    for (index, snapshot) in snapshots.iter().enumerate() {

        let expected = index as u64 + 2;
        assert_eq!(snapshot.sequence, expected);
        assert_eq!(snapshot.updated_at_ms, expected);
        assert_eq!(snapshot.players[0].sequence, expected);
        assert_eq!(snapshot.players[0].updated_at_ms, expected);
        if index > 0 {
            assert!(!Arc::ptr_eq(&snapshots[index - 1].players, &snapshot.players));
        }

    }

}

#[test]
fn rejected_motion_preserves_payload_and_publication_freshness() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let before = service.snapshot();
    service.commit_motion(
        &[PlayerMotionSample {
            key: PlayerKey { player_address: 10, generation: 1 },
            character_address: 99,
            parts_generation: 1,
            ..Default::default()
        }],
        sample_time(2),
    );
    let after = service.snapshot();
    assert!(Arc::ptr_eq(&before.players, &after.players));
    assert_eq!(after.sequence, before.sequence);
    assert_eq!(after.updated_at_ms, before.updated_at_ms);

}

#[test]
fn removal_and_clear_never_reuse_a_player_generation() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let first = service.snapshot().players[0].key;
    service.commit_roster(Vec::new(), sample_time(2)).unwrap();
    service.commit_roster(vec![player(10, 100)], sample_time(3)).unwrap();
    let second = service.snapshot().players[0].key;
    assert_ne!(first, second, "removal must invalidate an address even when its character address is reused");

    service.clear(sample_time(4));
    service.commit_roster(vec![player(10, 100)], sample_time(5)).unwrap();
    assert_ne!(second, service.snapshot().players[0].key, "session clear must invalidate cached identities");

}

#[test]
fn stable_player_keys_survive_unrelated_address_churn() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100), player(20, 200)], sample_time(1)).unwrap();
    let initial = service.snapshot();
    let stable = initial.players[0].key;
    let retired = initial.players[1].key;

    for tick in 2..258 {

        let address = 1_000 + tick as usize;
        let roster = vec![player(address, address + 10_000), player(10, 100)];
        service.commit_roster(roster, sample_time(tick)).unwrap();
        assert_eq!(service.snapshot().players[0].key, stable);

    }
    service.commit_roster(vec![player(20, 200), player(10, 100)], sample_time(258)).unwrap();
    let current = service.snapshot();
    assert_eq!(current.players[0].key, stable);
    assert_ne!(current.players[1].key, retired);
    assert_eq!(initial.players[1].key, retired);

}

#[test]
fn stale_motion_after_churn_and_clear_cannot_reclaim_an_identity() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let stale = PlayerMotionSample {
        key: service.snapshot().players[0].key,
        character_address: 100,
        parts_generation: service.snapshot().players[0].parts_generation,
        position: Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };

    for tick in 2..258 {

        let address = 1_000 + tick as usize;
        service.commit_roster(vec![player(address, address + 10_000)], sample_time(tick)).unwrap();

    }
    service.clear(sample_time(258));
    service.commit_roster(vec![player(10, 100)], sample_time(259)).unwrap();
    let current = service.snapshot();
    service.commit_motion(std::slice::from_ref(&stale), sample_time(260));
    let rejected = service.snapshot();
    assert_ne!(current.players[0].key, stale.key);
    assert_eq!(rejected.sequence, current.sequence);
    assert_eq!(rejected.players[0].position, Some(Vec3::default()));

    let fresh = PlayerMotionSample {
        key: current.players[0].key,
        parts_generation: current.players[0].parts_generation,
        ..stale
    };
    service.commit_motion(&[fresh], sample_time(261));
    assert_eq!(service.snapshot().players[0].position, Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }));

}

#[test]
fn stale_motion_cannot_update_a_readded_or_respawned_player() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let stale = PlayerMotionSample {
        key: service.snapshot().players[0].key,
        character_address: 100,
        parts_generation: service.snapshot().players[0].parts_generation,
        position: Some(Vec3 { x: 30.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    service.commit_roster(Vec::new(), sample_time(2)).unwrap();
    service.commit_roster(vec![player(10, 100)], sample_time(3)).unwrap();
    let readded = service.snapshot();
    service.commit_motion(std::slice::from_ref(&stale), sample_time(4));
    assert_eq!(service.snapshot().sequence, readded.sequence);
    assert_eq!(service.snapshot().players[0].health, 100.0);

    let current = PlayerMotionSample {
        key: readded.players[0].key,
        parts_generation: readded.players[0].parts_generation,
        ..stale.clone()
    };
    service.commit_motion(&[current], sample_time(5));
    assert_eq!(service.snapshot().players[0].position, Some(Vec3 { x: 30.0, y: 0.0, z: 0.0 }));
    service.commit_roster(vec![player(10, 101)], sample_time(6)).unwrap();
    service.commit_roster(vec![player(10, 100)], sample_time(7)).unwrap();
    let respawned = service.snapshot();
    service.commit_motion(&[stale], sample_time(8));
    assert_eq!(service.snapshot().sequence, respawned.sequence);
    assert_eq!(service.snapshot().players[0].health, 100.0);

}

#[test]
fn delayed_motion_never_rolls_back_new_roster_values() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let pending = PlayerMotionSample {
        key: service.snapshot().players[0].key,
        character_address: 100,
        parts_generation: service.snapshot().players[0].parts_generation,
        position: Some(Vec3 { x: 2.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };

    let mut fresh = player(10, 100);
    fresh.health = 50.0;
    fresh.max_health = 150.0;
    fresh.forcefield = true;
    fresh.grounded = Some(true);
    service.commit_roster(vec![fresh], sample_time(2)).unwrap();
    service.commit_motion(&[pending], sample_time(3));

    let snapshot = service.snapshot();
    let current = &snapshot.players[0];
    assert_eq!(current.health, 50.0);
    assert_eq!(current.max_health, 150.0);
    assert!(current.forcefield);
    assert_eq!(current.grounded, Some(true));
    assert_eq!(current.position, Some(Vec3 { x: 2.0, y: 0.0, z: 0.0 }));
    assert_eq!(snapshot.updated_at_ms, 3);

}

#[test]
fn delayed_motion_keeps_its_capture_age_and_does_not_advance_sequence() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(100)).unwrap();
    let before = service.snapshot();
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    let events = Arc::new(Mutex::new(Vec::new()));
    let observed = Arc::clone(&events);
    let _connection = service.on_player_position_moved.connect(move |event| observed.lock().push(event.updated_at_ms));

    service.commit_motion(std::slice::from_ref(&sample), sample_time(80));
    let rejected = service.snapshot();

    assert!(Arc::ptr_eq(&before.players, &rejected.players));
    assert_eq!(rejected.sequence, before.sequence);
    assert_eq!(rejected.updated_at_ms, 100);
    assert!(events.lock().is_empty());

    service.commit_motion(&[sample], sample_time(101));
    let accepted = service.snapshot();

    assert_eq!(accepted.sequence, before.sequence + 1);
    assert_eq!(accepted.updated_at_ms, 101);
    assert_eq!(accepted.players[0].updated_at_ms, 101);
    assert_eq!(events.lock().as_slice(), &[101]);

}

#[test]
fn motion_from_replaced_parts_cannot_reinsert_an_old_layout() {

    let mut service = PlayerService::default();
    let mut initial = player(10, 100);
    initial.part_addresses.insert("Head".to_string(), 1_000);
    initial.parts.insert("Head".to_string(), Vec3::default());
    service.commit_roster(vec![initial.clone()], sample_time(1)).unwrap();
    let before = service.snapshot();
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        parts: [(
            "Head".to_string(),
            PlayerPartMotion {
                position: Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }),
                rotation: None,
            },
        )]
        .into_iter()
        .collect(),
        ..Default::default()
    };

    initial.part_addresses.clear();
    initial.parts.clear();
    service.commit_roster(vec![initial], sample_time(2)).unwrap();
    let replaced = service.snapshot();
    service.commit_motion(&[sample], sample_time(3));
    let rejected = service.snapshot();

    assert_eq!(replaced.players[0].key, before.players[0].key);
    assert_ne!(replaced.players[0].parts_generation, before.players[0].parts_generation);
    assert!(Arc::ptr_eq(&replaced.players, &rejected.players));
    assert!(rejected.players[0].parts.is_empty());
    assert_eq!(rejected.sequence, replaced.sequence);
    assert_eq!(rejected.updated_at_ms, 2);

}

#[test]
fn stable_layout_accepts_a_valid_sample_after_a_new_roster_publication() {

    let mut service = PlayerService::default();
    let mut initial = player(10, 100);
    initial.part_addresses.insert("Head".to_string(), 1_000);
    service.commit_roster(vec![initial.clone()], sample_time(1)).unwrap();
    let before = service.snapshot();
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };

    initial.health = 50.0;
    service.commit_roster(vec![initial], sample_time(2)).unwrap();
    service.commit_motion(&[sample], sample_time(3));
    let accepted = service.snapshot();

    assert_eq!(accepted.players[0].key, before.players[0].key);
    assert_eq!(accepted.players[0].parts_generation, before.players[0].parts_generation);
    assert_eq!(accepted.players[0].health, 50.0);
    assert_eq!(accepted.players[0].position, Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }));
    assert_eq!(accepted.updated_at_ms, 3);

}

#[test]
fn an_observed_part_address_reuse_does_not_revalidate_old_motion() {

    let mut service = PlayerService::default();
    let mut initial = player(10, 100);
    initial.part_addresses.insert("Head".to_string(), 1_000);
    service.commit_roster(vec![initial.clone()], sample_time(1)).unwrap();
    let before = service.snapshot();
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }),
        ..Default::default()
    };

    initial.part_addresses.insert("Head".to_string(), 2_000);
    service.commit_roster(vec![initial.clone()], sample_time(2)).unwrap();
    initial.part_addresses.insert("Head".to_string(), 1_000);
    service.commit_roster(vec![initial], sample_time(3)).unwrap();
    let reused = service.snapshot();
    service.commit_motion(&[sample], sample_time(4));
    let rejected = service.snapshot();

    assert_eq!(reused.players[0].key, before.players[0].key);
    assert_eq!(reused.players[0].part_addresses, before.players[0].part_addresses);
    assert_ne!(reused.players[0].parts_generation, before.players[0].parts_generation);
    assert!(Arc::ptr_eq(&reused.players, &rejected.players));
    assert_eq!(rejected.sequence, reused.sequence);

}

#[test]
fn a_delayed_same_layout_roster_keeps_newer_motion_and_updates_metadata() {

    let mut service = PlayerService::default();
    let mut initial = player(10, 100);
    initial.part_addresses.insert("Head".to_string(), 1_000);
    initial.parts.insert("Head".to_string(), Vec3::default());
    service.commit_roster(vec![initial.clone()], sample_time(100)).unwrap();
    let before = service.snapshot();
    let position = Vec3 { x: 42.0, y: 0.0, z: 0.0 };
    let velocity = Vec3 { x: 4.0, y: 0.0, z: 0.0 };
    service.commit_motion(
        &[PlayerMotionSample {
            key: before.players[0].key,
            character_address: 100,
            parts_generation: before.players[0].parts_generation,
            position: Some(position),
            root_velocity: Some(velocity),
            distance: Some(42.0),
            parts: [("Head".to_string(), PlayerPartMotion { position: Some(position), rotation: None })]
                .into_iter()
                .collect(),
            ..Default::default()
        }],
        sample_time(102),
    );
    let motion = service.snapshot();
    let calls = Arc::new(Mutex::new(0));
    let observed = Arc::clone(&calls);
    let _connection = service.on_player_position_moved.connect(move |_| *observed.lock() += 1);

    initial.health = 50.0;
    service.commit_roster(vec![initial], sample_time(101)).unwrap();
    let combined = service.snapshot();

    assert_eq!(combined.players[0].health, 50.0);
    assert_eq!(motion.players[0].health, 100.0);
    assert_eq!(combined.players[0].position, Some(position));
    assert_eq!(combined.players[0].root_velocity, Some(velocity));
    assert_eq!(combined.players[0].distance, Some(42.0));
    assert_eq!(combined.players[0].parts["Head"], position);
    assert_eq!(combined.players[0].updated_at_ms, 102);
    assert_eq!(combined.updated_at_ms, 102);
    assert_eq!(*calls.lock(), 0);

}

#[test]
fn an_older_roster_cannot_reclaim_a_newer_discovery_owner() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(20)).unwrap();
    let before = service.snapshot();
    let publications = Arc::new(Mutex::new(0));
    let observed = Arc::clone(&publications);
    let _connection = service.on_snapshot_updated.connect(move |_| *observed.lock() += 1);

    service.commit_roster(vec![player(10, 200), player(20, 300)], sample_time(10)).unwrap();
    let rejected = service.snapshot();

    assert!(!service.roster_is_current(sample_time(10)));
    assert!(Arc::ptr_eq(&before.players, &rejected.players));
    assert_eq!(rejected.sequence, before.sequence);
    assert_eq!(rejected.updated_at_ms, 20);
    assert_eq!(rejected.players[0].character_address, 100);
    assert_eq!(*publications.lock(), 0);

}

#[test]
fn partial_motion_publication_does_not_refresh_unsampled_players() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100), player(20, 200)], sample_time(10)).unwrap();
    let before = service.snapshot();
    service.commit_motion(
        &[PlayerMotionSample {
            key: before.players[0].key,
            character_address: 100,
            parts_generation: before.players[0].parts_generation,
            position: Some(Vec3 { x: 42.0, y: 0.0, z: 0.0 }),
            ..Default::default()
        }],
        sample_time(20),
    );
    let partial = service.snapshot();

    assert_eq!(partial.players[0].updated_at_ms, 20);
    assert_eq!(partial.players[1].updated_at_ms, 10);
    assert_eq!(partial.updated_at_ms, 10);

}

fn player_with_parts() -> PlayerSnapshot {

    let mut value = player(10, 100);
    for (name, address) in [("Head", 1_000), ("LeftHand", 2_000)] {

        value.part_addresses.insert(name.to_string(), address);
        value.parts.insert(name.to_string(), Vec3::default());
        value.part_rotations.insert(name.to_string(), crate::shared::math::Mat3::default());

    }
    value

}

#[test]
fn failed_selected_parts_are_removed_without_erasing_unselected_parts() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player_with_parts()], sample_time(1)).unwrap();
    let before = service.snapshot();
    let original = &before.players[0];
    let sample = PlayerMotionSample {
        key: original.key,
        character_address: original.character_address,
        parts_generation: original.parts_generation,

        parts: [("Head".to_string(), PlayerPartMotion::default())].into_iter().collect(),
        rotations_requested: true,
        ..Default::default()
    };

    service.commit_motion(&[sample], sample_time(2));
    let failed = service.snapshot();

    assert!(!failed.players[0].parts.contains_key("Head"));
    assert!(!failed.players[0].part_rotations.contains_key("Head"));
    assert_eq!(failed.players[0].parts["LeftHand"], original.parts["LeftHand"]);
    assert_eq!(failed.players[0].part_rotations["LeftHand"], original.part_rotations["LeftHand"]);
    assert!(original.parts.contains_key("Head"));
    assert_eq!(failed.updated_at_ms, 2);

}

#[test]
fn failed_rotation_does_not_discard_a_successful_position() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player_with_parts()], sample_time(1)).unwrap();
    let before = service.snapshot();
    let position = Vec3 { x: 42.0, y: 0.0, z: 0.0 };
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,

        parts: [("Head".to_string(), PlayerPartMotion { position: Some(position), rotation: None })]
            .into_iter()
            .collect(),
        rotations_requested: true,
        ..Default::default()
    };

    service.commit_motion(&[sample], sample_time(2));
    let partial = service.snapshot();

    assert_eq!(partial.players[0].parts["Head"], position);
    assert!(!partial.players[0].part_rotations.contains_key("Head"));
    assert!(partial.players[0].part_rotations.contains_key("LeftHand"));

}

#[test]
fn core_only_sampling_preserves_unrequested_rotations() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player_with_parts()], sample_time(1)).unwrap();
    let before = service.snapshot();
    let sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,

        parts: [("Head".to_string(), PlayerPartMotion::default())].into_iter().collect(),
        rotations_requested: false,
        ..Default::default()
    };

    service.commit_motion(&[sample], sample_time(2));
    let partial = service.snapshot();

    assert!(!partial.players[0].parts.contains_key("Head"));
    assert_eq!(partial.players[0].part_rotations, before.players[0].part_rotations);
    assert_eq!(partial.players[0].parts["LeftHand"], before.players[0].parts["LeftHand"]);

}

#[test]
fn a_later_successful_part_read_recovers_a_failed_sample() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player_with_parts()], sample_time(1)).unwrap();
    let before = service.snapshot();
    let mut sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,

        parts: [("Head".to_string(), PlayerPartMotion::default())].into_iter().collect(),
        rotations_requested: true,
        ..Default::default()
    };
    service.commit_motion(std::slice::from_ref(&sample), sample_time(2));
    let failed = service.snapshot();
    let position = Vec3 { x: 42.0, y: 0.0, z: 0.0 };
    let rotation = crate::shared::math::Mat3 { data: [1.0; 9] };

    sample
        .parts
        .insert("Head".to_string(), PlayerPartMotion { position: Some(position), rotation: Some(rotation) });
    service.commit_motion(&[sample], sample_time(3));
    let recovered = service.snapshot();

    assert!(!failed.players[0].parts.contains_key("Head"));
    assert_eq!(recovered.players[0].parts["Head"], position);
    assert_eq!(recovered.players[0].part_rotations["Head"], rotation);
    assert_eq!(recovered.updated_at_ms, 3);

}

#[test]
fn unavailable_distance_removes_a_previous_numeric_sample_and_can_recover() {

    let mut service = PlayerService::default();
    let mut initial = player(10, 100);
    initial.distance = Some(42.0);
    service.commit_roster(vec![initial], sample_time(1)).unwrap();
    let before = service.snapshot();
    let mut sample = PlayerMotionSample {
        key: before.players[0].key,
        character_address: 100,
        parts_generation: before.players[0].parts_generation,
        position: Some(Vec3::default()),
        distance: None,
        ..Default::default()
    };

    service.commit_motion(std::slice::from_ref(&sample), sample_time(2));
    let failed = service.snapshot();
    assert_eq!(failed.players[0].distance, None);
    assert_eq!(failed.players[0].updated_at_ms, 2);
    assert_eq!(before.players[0].distance, Some(42.0));

    sample.distance = Some(4.0);
    service.commit_motion(&[sample], sample_time(3));
    assert_eq!(service.snapshot().players[0].distance, Some(4.0));
    assert_eq!(failed.players[0].distance, None);

}
