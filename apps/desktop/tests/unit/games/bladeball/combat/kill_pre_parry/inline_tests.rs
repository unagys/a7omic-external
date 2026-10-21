use std::sync::Arc;

use super::*;

fn player(
    player_address: usize,
    generation: u64,
    name: &str,
    health: f32,
    sequence: u64,
    updated_at_ms: u64,
) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address, generation },
        address: player_address,
        character_address: player_address + 1,
        name: name.to_string(),
        health,
        max_health: 100.0,
        updated_at_ms,
        sequence,
        ..Default::default()
    }

}

fn roster(sequence: u64, updated_at_ms: u64, players: Vec<PlayerSnapshot>) -> PlayerRosterSnapshot {

    PlayerRosterSnapshot {
        sequence,
        updated_at_ms,
        sample_time: None,
        players: Arc::from(players),
    }

}

fn local_hit() -> BallTelemetryDto {

    BallTelemetryDto {
        ball_id: Some("ball-a".to_string()),
        target: Some("Victim".to_string()),
        from: Some("Local".to_string()),
        local_player: Some("Local".to_string()),
        real_ball: true,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 4,
        ..Default::default()
    }

}

#[test]
fn attributed_death_arms_one_fast_next_pass() {

    let start = Instant::now();
    let mut state = KillPreParry::default();
    state.observe(
        true,
        1,
        &roster(1, 10_000, vec![player(2, 1, "Victim", 100.0, 1, 10_000)]),
        &local_hit(),
        10_000,
        start,
    );
    state.observe(
        true,
        1,
        &roster(2, 10_010, vec![player(2, 1, "Victim", 0.0, 2, 10_010)]),
        &local_hit(),
        10_010,
        start + Duration::from_millis(10),
    );

    assert!(state.armed());
    assert_eq!(state.victim(), Some("Victim"));
    let mut next = BallTelemetryDto {
        ball_id: Some("ball-a".to_string()),
        real_ball: true,
        local_target: true,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 5,
        stable_speed: Some(149.0),
        ..Default::default()
    };
    assert!(!state.ready(&next, 150.0, false, None, start));
    assert_eq!(state.reason(), "below_minimum_speed");
    next.stable_speed = Some(150.0);
    assert!(state.ready(&next, 150.0, false, None, start));
    state.consume("fired");
    assert!(!state.ready(&next, 150.0, false, None, start));

}

#[test]
fn unrelated_death_and_respawn_never_arm() {

    let start = Instant::now();
    let mut state = KillPreParry::default();
    let mut other_hit = local_hit();
    other_hit.from = Some("Other".to_string());
    state.observe(
        true,
        1,
        &roster(1, 10_000, vec![player(2, 1, "Victim", 100.0, 1, 10_000)]),
        &other_hit,
        10_000,
        start,
    );
    state.observe(
        true,
        1,
        &roster(2, 10_010, vec![player(2, 1, "Victim", 0.0, 2, 10_010)]),
        &other_hit,
        10_010,
        start + Duration::from_millis(10),
    );
    assert!(!state.armed());

    state.observe(
        true,
        1,
        &roster(3, 10_020, vec![player(2, 2, "Victim", 0.0, 1, 10_020)]),
        &local_hit(),
        10_020,
        start + Duration::from_millis(20),
    );
    assert!(!state.armed());

}

#[test]
fn roster_refresh_reuses_storage_and_drops_departed_players() {

    let start = Instant::now();
    let mut state = KillPreParry::default();
    state.observe(
        true,
        1,
        &roster(1, 10_000, vec![player(2, 1, "Victim", 100.0, 1, 10_000)]),
        &local_hit(),
        10_000,
        start,
    );
    let capacity = state.players.capacity();

    state.observe(
        true,
        1,
        &roster(2, 10_010, vec![player(2, 1, "Victim", 100.0, 2, 10_010)]),
        &local_hit(),
        10_010,
        start + Duration::from_millis(10),
    );
    assert_eq!(state.players.capacity(), capacity);

    state.observe(true, 1, &roster(3, 10_020, Vec::new()), &local_hit(), 10_020, start + Duration::from_millis(20));
    assert!(state.players.is_empty());
    assert_eq!(state.players.capacity(), capacity);

    state.observe(
        true,
        1,
        &roster(4, 10_030, vec![player(2, 1, "Victim", 0.0, 3, 10_030)]),
        &local_hit(),
        10_030,
        start + Duration::from_millis(30),
    );
    assert!(!state.armed());

}

#[test]
fn guard_and_same_pass_block_the_pre_parry() {

    let start = Instant::now();
    let mut state = KillPreParry {
        armed: Some(ArmedKill {
            victim: "Victim".to_string(),
            ball_id: "ball-a".to_string(),
            pass_generation: 4,
            expires_at: start + Duration::from_secs(1),
        }),
        ..Default::default()
    };
    let same = BallTelemetryDto {
        ball_id: Some("ball-a".to_string()),
        real_ball: true,
        local_target: true,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 4,
        stable_speed: Some(500.0),
        ..Default::default()
    };
    assert!(!state.ready(&same, 150.0, false, None, start));
    let next = BallTelemetryDto { pass_generation: 5, ..same };
    assert!(!state.ready(&next, 150.0, false, Some("ability_takeover_hold"), start,));
    assert_eq!(state.reason(), "ability_takeover_hold");

}
