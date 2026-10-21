use crate::services::players::PlayerKey;

use super::*;

fn player(generation: u64, sequence: u64, sampled_at_ms: u64, x: f32, local: bool) -> PlayerData {

    let position = Vec3 { x, y: 2.0, z: 3.0 };

    PlayerData {
        key: PlayerKey { player_address: 10, generation },
        position: Some(position),
        parts: [("HumanoidRootPart".to_string(), position)].into(),
        control: crate::services::players::PlayerControlState { profile_actor: local, ..Default::default() },
        sequence,
        updated_at_ms: sampled_at_ms,
        ..Default::default()
    }

}

#[test]
fn returns_the_requested_historical_pose() {

    let now = Instant::now();
    let mut backtrack = Backtrack::default();
    let settings = UniversalBacktrackSettings {
        binding: crate::settings::BoundFeatureSettings { enabled: true, ..Default::default() },
        interval_ms: 100,
        use_tick: false,
        ..Default::default()
    };
    let now_ms = unix_ms();

    backtrack.update(&[player(1, 1, now_ms - 140, 10.0, false)], Vec3::default(), &settings, false, now);
    let resolved = backtrack
        .update(&[player(1, 2, now_ms, 30.0, false)], Vec3::default(), &settings, true, now + Duration::from_millis(1))
        .unwrap();

    assert_eq!(resolved[0].position.unwrap().x, 10.0);
    assert_eq!(backtrack.state.status, "active");
    assert_eq!(backtrack.state.historical_players, 1);

}

#[test]
fn character_generation_never_reuses_old_history() {

    let now = Instant::now();
    let now_ms = unix_ms();
    let mut backtrack = Backtrack::default();
    let settings = UniversalBacktrackSettings {
        binding: crate::settings::BoundFeatureSettings { enabled: true, ..Default::default() },
        interval_ms: 100,
        use_tick: false,
        ..Default::default()
    };

    backtrack.update(&[player(1, 1, now_ms - 140, 10.0, false)], Vec3::default(), &settings, false, now);
    let resolved = backtrack.update(
        &[player(2, 2, now_ms, 30.0, false)],
        Vec3::default(),
        &settings,
        true,
        now + Duration::from_millis(1),
    );

    assert!(resolved.is_none());
    assert_eq!(backtrack.state.status, "warming_up");

}

#[test]
fn local_actor_is_not_tracked_or_replaced() {

    let now = Instant::now();
    let now_ms = unix_ms();
    let mut backtrack = Backtrack::default();
    let settings = UniversalBacktrackSettings {
        binding: crate::settings::BoundFeatureSettings { enabled: true, ..Default::default() },
        interval_ms: 100,
        use_tick: false,
        ..Default::default()
    };

    backtrack.update(&[player(1, 1, now_ms - 140, 10.0, true)], Vec3::default(), &settings, false, now);
    let resolved = backtrack.update(
        &[player(1, 2, now_ms, 30.0, true)],
        Vec3::default(),
        &settings,
        true,
        now + Duration::from_millis(1),
    );

    assert!(resolved.is_none());
    assert_eq!(backtrack.state.tracked_players, 0);
    assert_eq!(backtrack.state.historical_players, 0);
    assert!(backtrack.render_players.is_empty());

}

#[test]
fn high_refresh_sampling_keeps_the_full_backtrack_window() {

    let mut backtrack = Backtrack::default();
    let now_ms = unix_ms();
    let first_ms = now_ms - 1_500;

    for index in 0..=750_u64 {

        let sampled_at_ms = first_ms + index * 2;

        backtrack.sample(&[player(1, index + 1, sampled_at_ms, index as f32, false)], 1_000, sampled_at_ms);

    }

    let history = backtrack.histories.values().next().expect("player history should exist");

    assert!(backtrack.ready(1_000, now_ms));
    assert!(history.len() <= __history_limit);
    assert!(history.len() >= 370);
    assert_eq!(history.back().unwrap().sampled_at_ms, now_ms);

}
