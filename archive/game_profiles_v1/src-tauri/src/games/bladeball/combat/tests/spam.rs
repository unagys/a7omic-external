#[test]
fn close_class_spam_rejects_target_other_gap() {
    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: false,
        snapshot_consistent: true,
        distance: Some(4.0),
        derived_speed: Some(220.0),
        pass_phase: "outbound_proof".to_string(),
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &settings);

    assert!(!class_spam_ready(&ball, Some(8.0), windows, true));
    assert!(class_spam_ready(
        &BallTelemetryDto {
            local_target: true,
            ..ball.clone()
        },
        Some(8.0),
        windows,
        true
    ));
    assert!(!class_spam_ready(&ball, Some(45.0), windows, true));
    assert!(!class_spam_ready(&ball, Some(8.0), None, true));
    assert!(!class_spam_ready(&ball, Some(8.0), windows, false));
}

#[test]
fn contact_rescue_is_delayed_and_bounded() {
    let start = Instant::now();
    let ball = BallTelemetryDto {
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        clash_ready: true,
        distance: Some(3.0),
        conservative_tti_ms: Some(0.0),
        pass_phase: "committed".to_string(),
        pass_generation: 12,
        ..Default::default()
    };
    let rescue = ClashRescue {
        generation: Some(12),
        action_at: Some(start),
        seeded: true,
        completed_generation: None,
    };

    assert!(!clash_rescue_ready(
        rescue,
        &ball,
        Some(12.0),
        true,
        start + Duration::from_millis(13),
    ));
    assert!(clash_rescue_ready(
        rescue,
        &ball,
        Some(12.0),
        true,
        start + __CONTACT_RESCUE_DELAY,
    ));
    assert!(clash_rescue_ready(
        ClashRescue {
            completed_generation: Some(12),
            ..rescue
        },
        &ball,
        Some(12.0),
        true,
        start + __CONTACT_RESCUE_DELAY,
    ));
    assert!(!clash_rescue_ready(
        rescue,
        &ball,
        Some(12.0),
        true,
        start + __CONTACT_RESCUE_WINDOW + Duration::from_millis(1),
    ));
    assert!(!clash_rescue_ready(
        rescue,
        &BallTelemetryDto {
            pass_phase: "outbound_proof".to_string(),
            ..ball
        },
        Some(12.0),
        true,
        start + __CONTACT_RESCUE_DELAY,
    ));
}

#[test]
fn close_high_speed_clash_gets_one_rescue_before_contact() {
    let start = Instant::now();
    let ball = BallTelemetryDto {
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(30.0),
        stable_speed: Some(330.0),
        conservative_tti_ms: Some(40.0),
        pass_phase: "committed".to_string(),
        pass_generation: 7,
        ..Default::default()
    };
    let rescue = ClashRescue {
        generation: Some(7),
        action_at: Some(start),
        seeded: true,
        completed_generation: None,
    };

    assert!(clash_rescue_seed(&ball, Some(12.0)));
    assert!(clash_rescue_ready(
        rescue,
        &ball,
        Some(12.0),
        true,
        start + __CONTACT_RESCUE_DELAY,
    ));
    assert!(!clash_rescue_seed(&ball, Some(16.0)));
}

#[test]
fn source_auto_spam_requires_two_recent_parries_and_both_distances() {
    let ball = BallTelemetryDto {
        local_alive: true,
        real_ball: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(38.0),
        speed: Some(200.0),
        ping_ms: Some(50.0),
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &AppSettings::default());

    assert!(!source_auto_spam_ready(&ball, Some(20.0), windows, 1));
    assert!(source_auto_spam_ready(&ball, Some(20.0), windows, 2));
    assert!(!source_auto_spam_ready(&ball, Some(50.0), windows, 2));
    assert!(!source_auto_spam_ready(
        &BallTelemetryDto {
            local_target: false,
            ..ball.clone()
        },
        Some(20.0),
        windows,
        2,
    ));
    assert!(!source_auto_spam_ready(
        &BallTelemetryDto {
            distance: Some(80.0),
            ..ball
        },
        Some(20.0),
        windows,
        2,
    ));
}

#[test]
fn external2_auto_spam_falls_back_to_recent_parries() {
    assert!(source_spam_ready(false, true, true));
    assert!(source_spam_ready(true, false, true));
    assert!(!source_spam_ready(false, true, false));
    assert!(!source_spam_ready(false, false, true));
}

#[test]
fn source_parry_counter_expires_after_half_a_second() {
    let start = Instant::now();
    let mut engine = CombatEngine::default();
    engine.record_recent_parries(start, 3, __SOURCE_PARRY_WINDOW);
    assert_eq!(engine.recent_parries.len(), 3);

    engine.prune_recent_parries(start + Duration::from_millis(499), __SOURCE_PARRY_WINDOW);
    assert_eq!(engine.recent_parries.len(), 3);
    engine.prune_recent_parries(start + __SOURCE_PARRY_WINDOW, __SOURCE_PARRY_WINDOW);
    assert!(engine.recent_parries.is_empty());
}
use super::*;
