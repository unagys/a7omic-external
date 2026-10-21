use super::*;
use std::sync::Arc;
#[cfg(test)]
use crate::runtime::session::EngineSession;
use crate::shared::math::Vec3;

fn sample(at_ms: u64, speed: f32, distance: f32, targeted: bool) -> RecorderSample {

    RecorderSample {
        at_ms,
        focused: true,
        ball: BallTelemetryDto {
            ball_id: Some("ball".to_string()),
            real_ball: true,
            local_target: targeted,
            local_alive: true,
            speed: Some(speed),
            stable_speed: Some(speed),
            closing_speed: targeted.then_some(speed),
            distance: Some(distance),
            time_to_impact_ms: Some(90.0),
            approach_dot: Some(1.0),
            pass_generation: at_ms,
            ..Default::default()
        },
        world: RecorderWorldDto {
            local_position: Vec3::default(),
            local_position_available: true,
            ping_ms: Some(42.0),
            players: vec![RecorderPlayerDto {
                name: "Enemy".to_string(),
                equipped_ability: Some("Phantom".to_string()),
                distance: 10.0,
                position: None,
                velocity: None,
            }],
        },
    }

}

#[test]
fn builds_speed_aware_profile_and_counts_preparry() {

    let samples = VecDeque::from([
        Arc::new(sample(100, 120.0, 14.0, true)),
        Arc::new(sample(500, 520.0, 31.0, true)),
        Arc::new(sample(900, 0.0, 0.0, false)),
    ]);
    let parries = vec![
        InputEvent {
            at_ms: 100,
            action: "parry".to_string(),
            down: true,
        },
        InputEvent {
            at_ms: 500,
            action: "parry".to_string(),
            down: true,
        },
        InputEvent {
            at_ms: 900,
            action: "parry".to_string(),
            down: true,
        },
    ];
    let profile = analyze("test", &samples, &parries);

    assert_eq!(profile.parry_count, 3);
    assert_eq!(profile.targeted_parries, 2);
    assert_eq!(profile.preparries, 1);
    assert_eq!(profile.median_distance, Some(31.0));
    assert_eq!(profile.distance_low, Some(14.0));
    assert_eq!(profile.distance_high, Some(31.0));
    assert_eq!(profile.speed_bands[0].median_distance, Some(14.0));
    assert_eq!(profile.speed_bands[2].median_distance, Some(31.0));

}

#[test]
fn matches_events_to_the_same_sample_at_ring_boundaries() {

    let samples = VecDeque::from([
        Arc::new(sample(100, 120.0, 11.0, true)),
        Arc::new(sample(100, 120.0, 22.0, true)),
        Arc::new(sample(200, 120.0, 33.0, true)),
    ]);

    for (at_ms, distance) in [(50, 11.0), (100, 22.0), (150, 22.0), (250, 33.0)] {

        let event = InputEvent { at_ms, action: "parry".to_string(), down: true };
        let profile = analyze("test", &samples, &[event]);

        assert_eq!(profile.median_distance, Some(distance));

    }

}

#[test]
fn ignores_mouse_clicks_without_a_ball_or_nearby_enemy() {

    let mut idle = sample(100, 0.0, 80.0, false);
    idle.ball.real_ball = false;
    idle.ball.time_to_impact_ms = None;
    idle.world.players.clear();
    let samples = VecDeque::from([Arc::new(idle)]);
    let clicks = vec![InputEvent {
        at_ms: 100,
        action: "primary_action".to_string(),
        down: true,
    }];

    let profile = analyze("test", &samples, &clicks);

    assert_eq!(profile.parry_count, 0);
    assert_eq!(profile.targeted_parries, 0);
    assert_eq!(profile.preparries, 0);

}

#[test]
fn panic_repeats_do_not_move_learned_timing() {

    let first = sample(100, 240.0, 24.0, true);
    let mut repeated = sample(140, 240.0, 8.0, true);
    repeated.ball.pass_generation = first.ball.pass_generation;
    let samples = VecDeque::from([Arc::new(first), Arc::new(repeated)]);
    let parries = vec![
        InputEvent {
            at_ms: 100,
            action: "parry".to_string(),
            down: true,
        },
        InputEvent {
            at_ms: 140,
            action: "parry".to_string(),
            down: true,
        },
    ];

    let profile = analyze("test", &samples, &parries);

    assert_eq!(profile.parry_count, 1);
    assert_eq!(profile.targeted_parries, 1);
    assert_eq!(profile.panic_repeats, 1);
    assert_eq!(profile.median_distance, Some(24.0));

}

#[test]
fn death_after_input_is_not_counted_as_a_success() {

    let attack = sample(100, 300.0, 20.0, true);
    let mut dead = sample(110, 0.0, 0.0, false);
    dead.ball.ball_id = attack.ball.ball_id.clone();
    dead.ball.local_alive = false;
    let samples = VecDeque::from([Arc::new(attack), Arc::new(dead)]);
    let parries = vec![InputEvent {
        at_ms: 100,
        action: "parry".to_string(),
        down: true,
    }];

    let profile = analyze("test", &samples, &parries);

    assert_eq!(profile.targeted_parries, 1);
    assert_eq!(profile.estimated_successes, 0);

}

#[test]
fn death_classification_explains_a_missing_parry() {

    let attack = sample(100, 300.0, 7.0, true);
    let (classification, explanation) = classify_death(Some(&attack), None);

    assert_eq!(classification, "no_parry_before_impact");
    assert!(explanation.contains("distance=Some(7.0)"));
    assert!(explanation.contains("derived_speed=None"));

}

#[test]
fn death_classification_exposes_a_feature_conflict() {

    let mut attack = sample(100, 300.0, 7.0, true);
    attack.ball.decision = "triggerbot_override".to_string();
    let (classification, explanation) = classify_death(Some(&attack), None);

    assert_eq!(classification, "feature_conflict");
    assert!(explanation.contains("decision=triggerbot_override"));

}

#[test]
fn death_tracker_ignores_one_tick_alive_pointer_flicker() {

    let mut tracker = DeathTracker::default();

    assert_eq!(tracker.update(true, 0), None);
    assert_eq!(tracker.update(true, 500), None);
    assert_eq!(tracker.update(false, 510), None);
    assert_eq!(tracker.update(true, 520), None);
    assert_eq!(tracker.update(true, 800), None);
    assert_eq!(tracker.update(false, 900), None);
    assert_eq!(tracker.update(false, 959), None);
    assert_eq!(tracker.update(false, 960), Some(900));
    assert_eq!(tracker.update(false, 1_000), None);

}

#[test]
#[ignore = "requires one live authorized Roblox target"]
fn records_live_target_end_to_end() {

    let mut session =
        EngineSession::attach(crate::auth_services::AuthService::new(crate::auth_services::AuthControl::default()))
            .expect("live target should attach");
    let mut settings = crate::settings::AppSettings::default();
    settings.esp.ability_esp = true;
    session.update_players(&settings).expect("live player cache should update");
    let telemetry = session
        .update_auto_parry(
            &crate::settings::AutoParrySettings::default(),
            crate::games::bladeball::auto_parry::FeatureActivity::default(),
            false,
            4.0,
            Instant::now(),
        )
        .expect("live telemetry should read");
    let mut recorder = GameplayRecorder::default();
    let started = recorder.start(&session).expect("recorder should start");
    recorder
        .observe(&telemetry, session.recorder_world(), true, 0x46, false)
        .expect("sample should write");
    std::thread::sleep(Duration::from_millis(400));
    let stopped = recorder.stop(Some(&session)).expect("recorder should stop");
    let directory = PathBuf::from(stopped.directory.expect("session path should exist"));

    assert!(matches!(started.status, RecorderStatus::Recording));
    assert!(matches!(stopped.status, RecorderStatus::Ready));
    assert!(!directory.join("gameplay.mp4").exists());
    assert!(directory.join("telemetry.jsonl").is_file());
    assert!(directory.join("deaths.jsonl").is_file());
    assert!(directory.join("learned_profile.json").is_file());
    assert!(directory.join("manifest.json").is_file());

}
