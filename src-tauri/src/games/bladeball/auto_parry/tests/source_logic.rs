use std::time::{Duration, Instant};

use crate::games::bladeball::auto_parry::source_logic::{
    CurveObservation, CurveTracker, auto_spam_target_check, external2_parry_distance,
    legacy_accuracy_percent, parry_distance, speed_divisor_multiplier,
};
use crate::shared::math::Vec3;

#[test]
fn accuracy_matches_the_lua_slider_mapping() {
    assert!((speed_divisor_multiplier(0.0) - 0.697_171_7).abs() < 0.000_1);
    assert!((speed_divisor_multiplier(80.0) - 0.98).abs() < 0.001);
    assert!((speed_divisor_multiplier(100.0) - 1.050_707).abs() < 0.000_1);
    assert_eq!(legacy_accuracy_percent(0.98), 80);
    assert!(parry_distance(400.0, Some(50.0), 0.7) > parry_distance(400.0, Some(50.0), 1.05));
}

#[test]
fn stationary_target_keeps_the_source_close_range() {
    assert!((parry_distance(0.0, Some(50.0), 1.0) - 14.5).abs() < 0.001);
}

#[test]
fn external2_distance_matches_the_decompiled_speed_band() {
    let expected = 400.0 / (2.4 + 390.5 * 0.002) + 5.0;

    assert!((external2_parry_distance(400.0, Some(50.0), 1.0) - expected).abs() < 0.001);
    assert_eq!(external2_parry_distance(0.0, Some(50.0), 1.0), 20.0);
    assert!(
        external2_parry_distance(400.0, Some(50.0), 2.0)
            < external2_parry_distance(400.0, Some(50.0), 1.0)
    );
    assert!(
        external2_parry_distance(400.0, Some(50.0), 1.0)
            < external2_parry_distance(400.0, Some(50.0), 0.5)
    );
}

#[test]
fn common_ping_uses_the_source_speed_band() {
    assert_eq!(auto_spam_target_check(100.0, Some(50.0)), 26.0);
    assert_eq!(auto_spam_target_check(400.0, Some(50.0)), 70.0);
    assert_eq!(auto_spam_target_check(100.0, None), 30.3);
}

#[test]
fn close_ball_overrides_curve_hold() {
    let now = Instant::now();
    let mut tracker = CurveTracker::default();
    let result = tracker.observe(CurveObservation {
        ball: 1,
        velocity: Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        },
        distance: 5.0,
        ball_position: Vec3 {
            x: 5.0,
            y: 0.0,
            z: 0.0,
        },
        player_position: Vec3::default(),
        ping_ms: 50.0,
        now,
    });

    assert!(!result.curved);
}

#[test]
fn external2_straight_inbound_is_not_a_curve_rejection() {
    let now = Instant::now();
    let mut protected = CurveTracker::default();
    let observation = CurveObservation {
        ball: 1,
        velocity: Vec3 {
            x: -200.0,
            y: 0.0,
            z: 0.0,
        },
        distance: 100.0,
        ball_position: Vec3 {
            x: 100.0,
            y: 0.0,
            z: 0.0,
        },
        player_position: Vec3::default(),
        ping_ms: 50.0,
        now,
    };
    let protected_result = protected.observe_external2(observation, "local", true);
    let mut unprotected = CurveTracker::default();
    let unprotected_result = unprotected.observe_external2(observation, "local", false);

    assert!(!protected_result.curved);
    assert!(!protected_result.rejected);
    assert!(!unprotected_result.curved);
    assert!(!unprotected_result.rejected);
}

#[test]
fn external2_dot_protection_rejects_sideways_motion() {
    let now = Instant::now();
    let observation = CurveObservation {
        ball: 1,
        velocity: Vec3 {
            x: 0.0,
            y: 0.0,
            z: 200.0,
        },
        distance: 100.0,
        ball_position: Vec3 {
            x: 100.0,
            y: 0.0,
            z: 0.0,
        },
        player_position: Vec3::default(),
        ping_ms: 50.0,
        now,
    };
    let mut protected = CurveTracker::default();
    let protected = protected.observe_external2(observation, "local", true);
    let mut unprotected = CurveTracker::default();
    let unprotected = unprotected.observe_external2(observation, "local", false);

    assert!(protected.rejected);
    assert!(!unprotected.rejected);
}

#[test]
fn external2_curve_uses_direction_change_over_time() {
    let now = Instant::now();
    let mut tracker = CurveTracker::default();
    let first = tracker.observe_external2(
        CurveObservation {
            ball: 1,
            velocity: Vec3 {
                x: -200.0,
                y: 0.0,
                z: 0.0,
            },
            distance: 100.0,
            ball_position: Vec3 {
                x: 100.0,
                y: 0.0,
                z: 0.0,
            },
            player_position: Vec3::default(),
            ping_ms: 50.0,
            now,
        },
        "local",
        true,
    );
    let second = tracker.observe_external2(
        CurveObservation {
            ball: 1,
            velocity: Vec3 {
                x: -160.0,
                y: 0.0,
                z: 120.0,
            },
            distance: 80.0,
            ball_position: Vec3 {
                x: 80.0,
                y: 0.0,
                z: 0.0,
            },
            player_position: Vec3::default(),
            ping_ms: 50.0,
            now: now + Duration::from_millis(16),
        },
        "local",
        true,
    );

    assert!(!first.curved);
    assert!(second.curved);
}
