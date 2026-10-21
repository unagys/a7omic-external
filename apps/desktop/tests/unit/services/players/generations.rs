#![allow(non_upper_case_globals)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::*;

fn sample_time(id: u64) -> SampleTime {

    static base: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let at = *base.get_or_init(std::time::Instant::now) + std::time::Duration::from_nanos(id);

    SampleTime { id, at, unix_ms: id }

}

fn player(address: usize, character_address: usize) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: address, generation: 0 },
        character_address,
        ..Default::default()
    }

}

#[test]
fn initial_roster_preserves_shared_seed_and_stable_keys() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(20, 200), player(10, 100)], sample_time(1)).unwrap();
    let initial = service.snapshot();

    assert!(initial.players.iter().all(|player| player.key.generation == 1));
    service.commit_roster(vec![player(10, 100), player(20, 200)], sample_time(2)).unwrap();
    assert_eq!(service.generation, 1);

    let roster = vec![player(10, 100), player(20, 201), player(30, 300)];
    service.commit_roster(roster, sample_time(3)).unwrap();
    let updated = service.snapshot();
    assert_eq!(updated.players[0].key, initial.players[0].key);
    assert_eq!(updated.players[1].key.generation, 2);
    assert_eq!(updated.players[2].key.generation, 2);
    assert_eq!(initial.players[1].character_address, 200);

}

#[test]
fn changed_part_layout_rotates_only_parts_generation_for_the_same_character() {

    let mut service = PlayerService::default();
    let mut actor = player(10, 100);
    actor.part_addresses.insert("HumanoidRootPart".to_string(), 1_000);
    service.commit_roster(vec![actor.clone()], sample_time(1)).unwrap();
    let before = service.snapshot().players[0].clone();

    actor.part_addresses.insert("HumanoidRootPart".to_string(), 2_000);
    service.commit_roster(vec![actor.clone()], sample_time(2)).unwrap();
    let after = service.snapshot().players[0].clone();

    assert_eq!(after.key, before.key);
    assert_eq!(after.character_address, before.character_address);
    assert_ne!(after.parts_generation, before.parts_generation);
    assert_eq!(after.parts_generation, service.generation);

}

#[test]
fn exhausted_epoch_rejects_discovery_before_mutation_or_events() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100), player(20, 200)], sample_time(1)).unwrap();
    service.generation = u64::MAX;
    let initial = service.snapshot();
    let sequence = service.sequence;
    let events = Arc::new(AtomicUsize::new(0));
    let added = Arc::clone(&events);
    let removed = Arc::clone(&events);
    let changed = Arc::clone(&events);
    let published = Arc::clone(&events);
    let _added = service.on_player_added.connect(move |_| {
        added.fetch_add(1, Ordering::Relaxed);
    });
    let _removed = service.on_player_removed.connect(move |_| {
        removed.fetch_add(1, Ordering::Relaxed);
    });
    let _changed = service.on_player_character_changed.connect(move |_| {
        changed.fetch_add(1, Ordering::Relaxed);
    });
    let _published = service.on_snapshot_updated.connect(move |_| {
        published.fetch_add(1, Ordering::Relaxed);
    });

    let result = service.commit_roster(vec![player(10, 101), player(30, 300)], sample_time(2));

    assert_eq!(result.unwrap_err(), "player generation space exhausted");
    assert_eq!(service.generation, u64::MAX);
    assert_eq!(service.sequence, sequence);
    assert_eq!(events.load(Ordering::Relaxed), 0);
    let current = service.snapshot();
    assert!(Arc::ptr_eq(&initial.players, &current.players));
    assert_eq!(current.sequence, initial.sequence);
    assert_eq!(current.updated_at_ms, initial.updated_at_ms);
    assert_eq!(service.indices.len(), 2);
    assert_eq!(service.indices[&20], 1);

}

#[test]
fn exhausted_epoch_still_samples_stable_membership() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let initial_key = service.snapshot().players[0].key;
    service.generation = u64::MAX;

    service.commit_roster(vec![player(10, 100)], sample_time(2)).unwrap();

    assert_eq!(service.generation, u64::MAX);
    assert_eq!(service.snapshot().players[0].key, initial_key);
    assert_eq!(service.snapshot().updated_at_ms, 2);

}

#[test]
fn exhausted_epoch_rejects_a_part_layout_change_before_mutation() {

    let mut service = PlayerService::default();
    let mut initial = player(10, 100);
    initial.part_addresses.insert("Head".to_string(), 1_000);
    service.commit_roster(vec![initial.clone()], sample_time(1)).unwrap();
    service.generation = u64::MAX;
    let before = service.snapshot();
    let sequence = service.sequence;
    let roster_capture_id = service.roster_capture_id;
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&calls);
    let _connection = service.on_snapshot_updated.connect(move |_| {
        observed.fetch_add(1, Ordering::Relaxed);
    });

    initial.part_addresses.insert("Head".to_string(), 2_000);
    let result = service.commit_roster(vec![initial], sample_time(2));

    assert_eq!(result.unwrap_err(), "player generation space exhausted");
    assert_eq!(service.generation, u64::MAX);
    assert_eq!(service.sequence, sequence);
    assert_eq!(service.roster_capture_id, roster_capture_id);
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    assert!(Arc::ptr_eq(&before.players, &service.snapshot().players));

}
