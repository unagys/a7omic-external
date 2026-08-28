use std::time::{Duration, Instant};

use crate::games::bladeball::auto_parry::source_logic::{
    CurveObservation, CurveTracker, auto_spam_target_check, external2_parry_distance,
    parry_distance, speed_divisor_multiplier,
};
use crate::shared::math::Vec3;

#[test]
fn accuracy_matches_the_lua_slider_mapping() {
    assert!((speed_divisor_multiplier(0) - 0.697_171_7).abs() < 0.000_1);
    assert!((speed_divisor_multiplier(80) - 0.98).abs() < 0.001);
    assert!((speed_divisor_multiplier(100) - 1.050_707).abs() < 0.000_1);
    assert!(parry_distance(400.0, Some(50.0), 0) > parry_distance(400.0, Some(50.0), 100));
}

#[test]
fn stationary_target_keeps_the_source_close_range() {
    assert!((parry_distance(0.0, Some(50.0), 100) - 14.5).abs() < 0.001);
}

#[test]
fn external2_distance_matches_the_decompiled_speed_band() {
    let expected = 400.0 / (2.4 + 390.5 * 0.002) + 5.0;

    assert!((external2_parry_distance(400.0, Some(50.0), 1.0) - expected).abs() < 0.001);
    assert_eq!(external2_parry_distance(0.0, Some(50.0), 1.0), 20.0);
    assert_eq!(external2_parry_distance(100.0, Some(50.0), 0.0), 25.0);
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
fn external2_curve_gate_matches_the_recovered_close_override() {
    let now = Instant::now();
    let mut protected = CurveTracker::default();
    let observation = CurveObservation {
        ball: 1,
        velocity: Vec3 {
            x: -200.0,
            y: 0.0,
            z: 0.0,
        },
        distance: 28.0,
        ball_position: Vec3 {
            x: 28.0,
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
    assert!(unprotected_result.curved);
    assert!(unprotected_result.rejected);
}

#[test]
fn external2_curve_rejection_releases_inside_the_recovered_distance_gate() {
    let now = Instant::now();
    let mut tracker = CurveTracker::default();
    let far = tracker.observe_external2(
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
        false,
    );
    let close = tracker.observe_external2(
        CurveObservation {
            ball: 1,
            velocity: Vec3 {
                x: -200.0,
                y: 0.0,
                z: 0.0,
            },
            distance: 20.0,
            ball_position: Vec3 {
                x: 20.0,
                y: 0.0,
                z: 0.0,
            },
            player_position: Vec3::default(),
            ping_ms: 50.0,
            now: now + Duration::from_millis(10),
        },
        "local",
        false,
    );

    assert!(far.rejected);
    assert!(!close.rejected);
}
