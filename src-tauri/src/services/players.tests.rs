use std::sync::Arc;

use parking_lot::Mutex;

use super::*;

#[test]
fn roster_polling_stays_at_twenty_hertz() {
    assert_eq!(__roster_poll_interval, std::time::Duration::from_millis(50));
}
use crate::shared::shared_math::Vec3;

#[test]
#[ignore = "manual cpu timing"]
fn native_stationary_motion_cpu_timing() {
    use crate::shared::shared_math::Mat3;
    use std::hint::black_box;
    use std::time::Instant;

    let mut service = PlayerService::default();
    let players = (1..=16)
        .map(|address| {
            let mut player = player(address, address + 100);
            for part in 0..15 {
                player.parts.insert(format!("part-{part}"), Vec3::default());
                player
                    .part_rotations
                    .insert(format!("part-{part}"), Mat3::default());
            }
            player
        })
        .collect::<Vec<_>>();
    let samples = players
        .iter()
        .map(|player| PlayerMotionSample {
            player_address: player.key.player_address,
            character_address: player.character_address,
            position: player.position,
            full_pose: true,
            parts: player.parts.clone(),
            part_rotations: player.part_rotations.clone(),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    service.commit_roster(players, 1).unwrap();
    let mut times = Vec::with_capacity(128);
    let mut timestamp = 2;
    for batch in 0..144 {
        let start = Instant::now();
        for _ in 0..64 {
            service.commit_motion(black_box(&samples), timestamp);
            timestamp += 1;
        }
        if batch >= 16 {
            times.push(start.elapsed().as_nanos() / 64);
        }
    }
    times.sort_unstable();
    let snapshot = service.snapshot();
    assert_eq!(snapshot.players.len(), 16);
    assert!(
        snapshot
            .players
            .iter()
            .all(|player| player.updated_at_ms == timestamp - 1)
    );
    eprintln!(
        "native_stationary_motion players=16 parts_per_player=15 iterations=8192 p50_ns={} p95_ns={}",
        times[63], times[121]
    );
}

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
fn characterless_players_remain_visible_until_their_character_spawns() {
    let mut service = PlayerService::default();
    let mut waiting = player(10, 0);
    waiting.position = None;

    service.commit_roster(vec![waiting.clone()], 1_000).unwrap();
    let initial = service.snapshot().players[0].clone();
    assert_eq!(initial.character_address, 0);
    assert_eq!(service.snapshot().status, PlayerRosterStatus::Ready);

    service.commit_roster(vec![waiting], 1_010).unwrap();
    assert_eq!(service.snapshot().players[0].key, initial.key);

    service.commit_roster(vec![player(10, 100)], 1_020).unwrap();
    let spawned = service.snapshot().players[0].clone();
    assert_ne!(spawned.key, initial.key);
    assert_eq!(spawned.character_address, 100);
}

#[test]
fn characterless_players_cannot_retain_world_addresses() {
    let mut service = PlayerService::default();
    let mut invalid = player(10, 0);
    invalid.position = None;
    invalid.address = 100;

    assert!(service.commit_roster(vec![invalid], 1_000).is_err());
}

#[test]
fn local_actor_has_a_fresh_generation_without_entering_the_esp_roster() {
    let mut service = PlayerService::default();
    service.commit_local(Some(player(10, 100)), 1_000);
    let initial = service.local().unwrap();
    assert_ne!(initial.key.generation, 0);
    assert_ne!(initial.sequence, 0);
    assert_eq!(initial.updated_at_ms, 1_000);
    assert!(service.snapshot().players.is_empty());

    service.commit_local(Some(player(10, 100)), 1_010);
    assert_eq!(service.local().unwrap().key, initial.key);
    service.commit_local(Some(player(10, 200)), 1_020);
    assert_ne!(service.local().unwrap().key, initial.key);
    let respawned = service.local().unwrap().key;
    service.commit_local(None, 1_030);
    assert!(service.local().is_none());
    service.commit_local(Some(player(10, 200)), 1_040);
    assert_ne!(service.local().unwrap().key, respawned);
    service.clear(1_050);
    assert!(service.local().is_none());
}

#[test]
fn local_actor_keeps_team_only_across_the_same_character_generation() {
    let mut service = PlayerService::default();
    let mut killer = player(10, 100);
    killer.team_name = Some("Killer".into());
    service.commit_local(Some(killer), 1_000);
    let initial = service.local().unwrap();

    service.commit_local(Some(player(10, 100)), 1_010);
    let refreshed = service.local().unwrap();
    assert_eq!(refreshed.key, initial.key);
    assert_eq!(refreshed.team_name.as_deref(), Some("Killer"));

    let mut reassigned = player(10, 100);
    reassigned.team_name = Some("Survivors".into());
    service.commit_local(Some(reassigned), 1_015);
    let reassigned = service.local().unwrap();
    assert_eq!(reassigned.key, refreshed.key);
    assert_eq!(reassigned.team_name.as_deref(), Some("Survivors"));

    service.commit_local(Some(player(10, 200)), 1_020);
    let respawned = service.local().unwrap();
    assert_ne!(respawned.key, reassigned.key);
    assert_eq!(respawned.team_name, None);

    let mut replacement = player(20, 200);
    replacement.team_name = Some("Survivors".into());
    service.commit_local(Some(replacement), 1_030);
    let replaced = service.local().unwrap();
    assert_ne!(replaced.key, respawned.key);
    assert_eq!(replaced.team_name.as_deref(), Some("Survivors"));

    service.commit_local(None, 1_040);
    service.commit_local(Some(player(20, 200)), 1_050);
    let rejoined = service.local().unwrap();
    assert_ne!(rejoined.key, replaced.key);
    assert_eq!(rejoined.team_name, None);
}

#[test]
fn local_motion_updates_the_shared_pose_without_rediscovering_the_roster() {
    let mut service = PlayerService::default();
    service.commit_local(Some(player(10, 100)), 1_000);
    let previous = service.local_snapshot().unwrap();
    let position = Vec3 {
        x: 4.0,
        y: 3.0,
        z: 2.0,
    };
    let rotation = crate::shared::shared_math::Mat3 {
        data: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0],
    };
    let sample = PlayerMotionSample {
        player_address: 10,
        character_address: 100,
        position: Some(position),
        full_pose: true,
        parts: [("HumanoidRootPart".to_string(), position)].into(),
        part_rotations: [("HumanoidRootPart".to_string(), rotation)].into(),
        ..Default::default()
    };
    assert!(service.commit_local_motion(previous.key, &sample, 1_002));
    let current = service.local_snapshot().unwrap();
    assert_eq!(current.key, previous.key);
    assert_eq!(current.position, Some(position));
    assert_eq!(current.part_rotations["HumanoidRootPart"], rotation);
    assert_eq!(current.updated_at_ms, 1_002);
    assert_eq!(
        current.health, 100.0,
        "motion cannot overwrite roster health with an unread default"
    );
    assert!(current.sequence > previous.sequence);
    assert_eq!(
        previous.position,
        Some(Vec3::default()),
        "already published frames stay immutable"
    );
    assert!(service.snapshot().players.is_empty());

    let mut invalid = sample.clone();
    invalid.position.as_mut().unwrap().x = f32::NAN;
    assert!(!service.commit_local_motion(current.key, &invalid, 1_003));
    assert!(!service.commit_local_motion(current.key, &sample, 999));
    service.commit_local(Some(player(10, 200)), 1_004);
    assert!(!service.commit_local_motion(current.key, &sample, 1_005));
    service.commit_local(None, 1_006);
    service.commit_local(Some(player(10, 100)), 1_007);
    assert!(
        !service.commit_local_motion(current.key, &sample, 1_008),
        "reused addresses do not revive the old generation"
    );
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
    let motion = PlayerMotionSample {
        player_address: changed.key.player_address,
        character_address: changed.character_address,
        position: changed.position,
        root_velocity: changed.root_velocity,
        ..Default::default()
    };
    service.commit_roster(vec![changed], 3).unwrap();
    service.commit_motion(&[motion.clone()], 4);
    service.commit_motion(&[motion], 5);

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
fn same_character_roster_refresh_keeps_the_latest_motion_pose() {
    let mut service = PlayerService::default();
    let mut initial = player(10, 100);
    initial.position = Some(Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    });
    service.commit_roster(vec![initial], 100).unwrap();

    let motion_position = Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    };
    service.commit_motion(
        &[PlayerMotionSample {
            player_address: 10,
            character_address: 100,
            position: Some(motion_position),
            root_velocity: Some(Vec3 {
                x: 2.0,
                y: 0.0,
                z: 0.0,
            }),
            full_pose: true,
            parts: [("Head".to_string(), motion_position)].into(),
            part_rotations: [("Head".to_string(), Default::default())].into(),
            ..Default::default()
        }],
        150,
    );

    let mut structural = player(10, 100);
    structural.position = Some(Vec3 {
        x: 5.0,
        y: 0.0,
        z: 0.0,
    });
    structural.health = 60.0;
    structural.team_name = Some("Killer".into());
    service.commit_roster(vec![structural], 200).unwrap();

    let current = &service.snapshot().players[0];
    assert_eq!(current.position, Some(motion_position));
    assert_eq!(current.root_velocity.unwrap().x, 2.0);
    assert_eq!(current.parts["Head"], motion_position);
    assert_eq!(current.health, 60.0);
    assert_eq!(current.team_name.as_deref(), Some("Killer"));
    assert_eq!(current.updated_at_ms, 150);
    assert_eq!(current.state_updated_at_ms, 200);

    service.commit_motion(
        &[PlayerMotionSample {
            player_address: 10,
            character_address: 100,
            position: Some(Vec3 {
                x: 15.0,
                y: 0.0,
                z: 0.0,
            }),
            ..Default::default()
        }],
        175,
    );
    let current = &service.snapshot().players[0];
    assert_eq!(current.position.unwrap().x, 15.0);
    assert_eq!(current.updated_at_ms, 175);
    assert_eq!(current.state_updated_at_ms, 200);
    assert_eq!(current.health, 60.0);
    assert_eq!(service.snapshot().updated_at_ms, 200);

    let mut respawned = player(10, 200);
    respawned.position = Some(Vec3 {
        x: 25.0,
        y: 0.0,
        z: 0.0,
    });
    service.commit_roster(vec![respawned], 250).unwrap();
    assert_eq!(service.snapshot().players[0].position.unwrap().x, 25.0);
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

#[test]
fn motion_cannot_refresh_local_or_remote_state_evidence() {
    let mut service = PlayerService::default();
    let initial = player(10, 100);
    service.commit_local(Some(initial.clone()), 100);
    service.commit_roster(vec![initial], 100).unwrap();
    let local = service.local().unwrap();
    let motion = PlayerMotionSample {
        player_address: 10,
        character_address: 100,
        position: Some(Vec3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }),
        ..Default::default()
    };
    assert!(service.commit_local_motion(local.key, &motion, 500));
    service.commit_motion(&[motion], 500);
    assert_eq!(service.local().unwrap().updated_at_ms, 500);
    assert_eq!(service.local().unwrap().state_updated_at_ms, 100);
    assert_eq!(service.snapshot().players[0].updated_at_ms, 500);
    assert_eq!(service.snapshot().players[0].state_updated_at_ms, 100);
    service.commit_local(Some(player(10, 100)), 600);
    assert_eq!(service.local().unwrap().state_updated_at_ms, 600);
}

#[test]
fn remote_motion_preserves_newer_roster_state() {
    let mut service = PlayerService::default();
    let mut initial = player(10, 100);
    initial.health = 0.0;
    service.commit_roster(vec![initial], 100).unwrap();
    let motion = PlayerMotionSample {
        player_address: 10,
        character_address: 100,
        position: Some(Vec3 {
            x: 2.0,
            y: 0.0,
            z: 0.0,
        }),
        ..Default::default()
    };
    let mut updated = player(10, 100);
    updated.health = 75.0;
    updated.max_health = 150.0;
    updated.forcefield = true;
    updated.grounded = Some(true);
    service.commit_roster(vec![updated], 200).unwrap();

    service.commit_motion(&[motion], 210);

    let current = &service.snapshot().players[0];
    assert_eq!(current.position.unwrap().x, 2.0);
    assert_eq!(current.health, 75.0);
    assert_eq!(current.max_health, 150.0);
    assert!(current.forcefield);
    assert_eq!(current.grounded, Some(true));
    assert_eq!(current.state_updated_at_ms, 200);
    assert_eq!(current.updated_at_ms, 210);
}

#[test]
fn local_roster_completion_cannot_rewind_a_newer_motion_sample() {
    let mut service = PlayerService::default();
    service.commit_local(Some(player(10, 100)), 100);
    let key = service.local().unwrap().key;
    let position = Vec3 {
        x: 20.0,
        y: 0.0,
        z: 0.0,
    };
    let motion = PlayerMotionSample {
        player_address: 10,
        character_address: 100,
        position: Some(position),
        full_pose: true,
        parts: [("HumanoidRootPart".to_string(), position)].into(),
        ..Default::default()
    };
    assert!(service.commit_local_motion(key, &motion, 200));
    let mut pending = player(10, 100);
    pending.health = 60.0;
    pending.position = Some(Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    });
    service.commit_local(Some(pending), 150);
    let current = service.local().unwrap();
    assert_eq!(current.position, Some(position));
    assert_eq!(current.parts["HumanoidRootPart"], position);
    assert_eq!(current.updated_at_ms, 200);
    assert_eq!(current.state_updated_at_ms, 150);
    assert_eq!(current.health, 60.0);

    let mut fresh = player(10, 100);
    fresh.position = Some(Vec3 {
        x: 25.0,
        y: 0.0,
        z: 0.0,
    });
    service.commit_local(Some(fresh), 250);
    assert_eq!(service.local().unwrap().position.unwrap().x, 25.0);
    assert_eq!(service.local().unwrap().updated_at_ms, 250);
}

#[test]
fn remote_motion_rejects_older_samples_without_publishing() {
    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], 200).unwrap();
    let before = service.snapshot();
    let motion = PlayerMotionSample {
        player_address: 10,
        character_address: 100,
        position: Some(Vec3 {
            x: 50.0,
            y: 0.0,
            z: 0.0,
        }),
        ..Default::default()
    };

    service.commit_motion(&[motion], 150);

    let after = service.snapshot();
    assert_eq!(before.sequence, after.sequence);
    assert_eq!(before.updated_at_ms, after.updated_at_ms);
    assert!(Arc::ptr_eq(&before.players, &after.players));
}

#[test]
fn manual_player_status_updates_the_current_generation_immediately() {
    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], 200).unwrap();
    let key = service.snapshot().players[0].key;

    assert!(service.set_player_status(key, true, false, 210));
    let priority = service.snapshot();
    assert!(priority.players[0].control.priority);
    assert!(!priority.players[0].control.ignored);
    assert_eq!(priority.updated_at_ms, 210);

    assert!(service.set_player_status(key, false, true, 220));
    let ignored = service.snapshot();
    assert!(!ignored.players[0].control.priority);
    assert!(ignored.players[0].control.ignored);
    assert!(!service.set_player_status(
        PlayerKey {
            generation: key.generation + 1,
            ..key
        },
        false,
        false,
        230,
    ));
}

#[test]
fn custom_allies_extend_team_filtering_without_hiding_profile_actors_by_default() {
    let mut player = player(10, 100);
    player.teammate = false;
    player.control.custom_ally = true;
    assert!(player.filtered_teammate());

    player.control.custom_ally = false;
    player.teammate = true;
    player.control.profile_actor = true;
    assert!(!player.filtered_teammate());
}
