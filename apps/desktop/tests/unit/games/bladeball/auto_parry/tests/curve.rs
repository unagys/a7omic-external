use super::{CurveObservation, CurveResult, CurveTracker, CurveUrgency};
use crate::shared::math::Vec3;
use std::time::{Duration, Instant};

fn observation(now: Instant, angle: f32) -> CurveObservation<'static> {

    CurveObservation {
        ball: 1,
        target: "local",
        relative: Vec3 { x: 40.0, y: 0.0, z: 0.0 },
        velocity: Some(Vec3 { x: -200.0 * angle.cos(), y: 0.0, z: 200.0 * angle.sin() }),
        radius: 3.0,
        coherent: true,
        now,
    }

}

#[test]
fn straight_inbound_has_no_startup_curve_hold() {

    let result = CurveTracker::default().observe(observation(Instant::now(), 0.0));
    assert!(result.valid);
    assert!(!result.curved);
    assert!(!result.rejected);
    assert!(!result.hold(true, false, None, 0.02));

}

#[test]
fn physical_curve_is_detected_before_reported_direction_catches_up() {

    let start = Instant::now();
    let mut tracker = CurveTracker::default();
    tracker.observe(observation(start, 0.0));
    let mut turned = observation(start + Duration::from_millis(16), 0.0);
    turned.relative.x = 37.8;
    turned.relative.z = 2.4;
    let result = tracker.observe(turned);
    assert!(result.curved && result.rejected, "{result:?}");
    assert!(result.velocity.unwrap().z > 140.0);
    let repeated = tracker.observe(CurveObservation { now: start + Duration::from_millis(20), ..turned });
    assert!(repeated.curved && repeated.rejected);
    assert!((repeated.sample_age_ms - 4.0).abs() < 0.001);

}

#[test]
fn duplicate_reads_preserve_the_turn_and_its_timestamp() {

    let mut tracker = CurveTracker::default();
    let start = Instant::now();
    tracker.observe(observation(start, 0.0));
    let turned = tracker.observe(observation(start + Duration::from_millis(16), 0.6));
    assert!(turned.curved && turned.rejected);
    for delta in 1..=60 {

        let repeat = tracker.observe(observation(start + Duration::from_millis(16 + delta), 0.6));
        assert!(repeat.curved && repeat.rejected);
        assert_eq!(repeat.turn_rate, turned.turn_rate);
        assert!((repeat.sample_age_ms - delta as f32).abs() < 0.001);

    }

}

#[test]
fn stale_replicas_cannot_become_a_fresh_emergency_override() {

    let mut tracker = CurveTracker::default();
    let start = Instant::now();
    tracker.observe(observation(start, 0.0));
    tracker.observe(observation(start + Duration::from_millis(16), 0.6));
    let stale = tracker.observe(observation(start + Duration::from_millis(120), 0.6));
    assert!(!stale.valid);
    assert!(stale.hold(true, false, Some(0.001), 0.02));
    assert!(!stale.hold(true, true, None, 0.02));

}

#[test]
fn backwards_and_sideways_motion_hold_in_every_plane() {

    for velocity in [
        Vec3 { x: 200.0, y: 0.0, z: 0.0 },
        Vec3 { x: 0.0, y: 200.0, z: 0.0 },
        Vec3 { x: 0.0, y: 0.0, z: -200.0 },
    ] {

        let mut sample = observation(Instant::now(), 0.0);
        sample.velocity = Some(velocity);
        let result = CurveTracker::default().observe(sample);
        assert!(result.rejected && result.hold(true, false, None, 0.02));
        assert!(!result.hold(false, false, None, 0.02));

    }

}

#[test]
fn distant_turn_away_holds_but_an_inbound_curve_can_release() {

    let mut tracker = CurveTracker::default();
    let start = Instant::now();
    tracker.observe(observation(start, 0.0));
    let outward = tracker.observe(observation(start + Duration::from_millis(16), 0.6));
    assert!(outward.hold(true, false, None, 0.02));
    let inbound = tracker.observe(observation(start + Duration::from_millis(32), 0.0));
    assert!(inbound.curved);
    assert!(!inbound.rejected);

}

#[test]
fn only_observed_contact_or_a_fresh_physical_deadline_overrides_rejection() {

    let result = CurveResult { rejected: true, valid: true, dot: 0.9, ..Default::default() };
    assert!(result.hold(true, false, None, 0.03));
    assert!(result.hold(true, false, Some(0.06), 0.03));
    assert!(!result.hold(true, false, Some(0.02), 0.03));
    assert!(!result.hold(true, true, None, 0.03));
    assert!(
        CurveResult {
            dot: -1.0,
            ..result
        }
        .hold(true, false, Some(0.001), 0.03)
    );
    for time in [f32::NAN, f32::INFINITY, -0.01] {
        assert!(result.hold(true, false, Some(time), 0.03));
    }
    assert!(result.hold(true, false, Some(0.02), f32::NAN));

}

#[test]
fn captured_fast_curved_return_does_not_wait_until_contact() {

    let curve = CurveResult {
        curved: true,
        rejected: true,
        dot: 0.961_200_36,
        turn_rate: 5.202_720_6,
        sample_age_ms: 0.0,
        valid: true,
        ..Default::default()
    };
    let urgency = CurveUrgency {
        target_valid: true,
        snapshot_consistent: true,
        distinct_segments: 3,
        observation_age_ms: 0.0,
        closing_speed: 730.169_56,
        latest_inbound: true,
        distance: 72.141_59,
        contact_radius: 12.0,
        conservative_tti: Some(0.087_254_53),
        send_deadline: 0.14,
    };
    assert!(curve.hold(true, false, None, 0.14));
    assert!(!curve.hold_estimated(true, false, None, 0.14, urgency));
    for unsafe_case in [
        CurveUrgency { target_valid: false, ..urgency },
        CurveUrgency { snapshot_consistent: false, ..urgency },
        CurveUrgency { distinct_segments: 1, ..urgency },
        CurveUrgency { observation_age_ms: 90.0, ..urgency },
        CurveUrgency { closing_speed: 100.0, ..urgency },
        CurveUrgency { latest_inbound: false, ..urgency },
        CurveUrgency { distance: 200.0, ..urgency },
        CurveUrgency { contact_radius: f32::NAN, ..urgency },
        CurveUrgency { conservative_tti: Some(0.2), ..urgency },
    ] {
        assert!(curve.hold_estimated(true, false, None, 0.14, unsafe_case));
    }
    assert!(CurveResult { dot: -0.8, ..curve }.hold_estimated(true, false, None, 0.14, urgency));
    assert!(
        CurveResult {
            valid: false,
            ..curve
        }
        .hold_estimated(true, false, None, 0.14, urgency)
    );

}

#[test]
fn fresh_curved_return_releases_hold_before_body_contact() {

    let curve = CurveResult {
        curved: true,
        rejected: true,
        dot: 0.82,
        sample_age_ms: 8.0,
        valid: true,
        ..Default::default()
    };
    let urgency = CurveUrgency {
        target_valid: true,
        snapshot_consistent: true,
        distinct_segments: 3,
        observation_age_ms: 9.0,
        closing_speed: 600.0,
        latest_inbound: true,
        distance: 85.0,
        contact_radius: 12.0,
        conservative_tti: Some(0.14),
        send_deadline: 0.18,
    };
    assert!(curve.urgent_inbound(urgency));
    assert!(
        CurveResult {
            rejected: false,
            ..curve
        }
        .urgent_inbound(urgency)
    );
    assert!(!curve.hold_estimated(true, false, None, 0.08, urgency));
    assert!(curve.hold_estimated(
        true,
        false,
        None,
        0.08,
        CurveUrgency {
            latest_inbound: false,
            ..urgency
        }
    ));
    assert!(curve.hold_estimated(
        true,
        false,
        None,
        0.08,
        CurveUrgency {
            send_deadline: 0.10,
            ..urgency
        }
    ));
    assert!(CurveResult { dot: -0.8, ..curve }.hold_estimated(true, false, None, 0.08, urgency));

}

#[test]
fn close_measured_curve_releases_before_the_ball_reaches_the_body() {

    let curve = CurveResult {
        curved: true,
        rejected: true,
        dot: 0.57,
        sample_age_ms: 0.0,
        valid: true,
        ..Default::default()
    };
    let urgency = CurveUrgency {
        target_valid: true,
        snapshot_consistent: true,
        distinct_segments: 3,
        observation_age_ms: 0.0,
        closing_speed: 480.0,
        latest_inbound: true,
        distance: 21.0,
        contact_radius: 10.0,
        conservative_tti: Some(0.066),
        send_deadline: 0.18,
    };
    assert!(!curve.hold_estimated(true, false, None, 0.08, urgency));
    assert!(CurveResult { dot: 0.54, ..curve }.hold_estimated(true, false, None, 0.08, urgency));
    assert!(curve.hold_estimated(
        true,
        false,
        None,
        0.08,
        CurveUrgency {
            latest_inbound: false,
            ..urgency
        }
    ));
    assert!(curve.hold_estimated(
        true,
        false,
        None,
        0.08,
        CurveUrgency {
            conservative_tti: Some(0.2),
            ..urgency
        }
    ));

}

#[test]
fn body_contact_window_releases_an_inbound_curve_before_the_center_arrives() {

    let curve = CurveResult {
        curved: true,
        rejected: true,
        dot: 0.72,
        sample_age_ms: 8.0,
        valid: true,
        ..Default::default()
    };
    let urgency = CurveUrgency {
        target_valid: true,
        snapshot_consistent: true,
        distinct_segments: 3,
        observation_age_ms: 9.0,
        closing_speed: 800.0,
        latest_inbound: true,
        distance: 170.0,
        contact_radius: 14.0,
        conservative_tti: Some(0.195),
        send_deadline: 0.2,
    };
    assert!(curve.hold(true, false, None, 0.08));
    assert!(!curve.hold_estimated(true, false, None, 0.08, urgency));
    assert!(curve.hold_estimated(
        true,
        false,
        None,
        0.08,
        CurveUrgency {
            latest_inbound: false,
            ..urgency
        }
    ));
    assert!(curve.hold_estimated(
        true,
        false,
        None,
        0.08,
        CurveUrgency {
            send_deadline: 0.18,
            ..urgency
        }
    ));
    assert!(CurveResult { dot: 0.6, ..curve }.hold_estimated(true, false, None, 0.08, urgency));

}

#[test]
fn target_and_ball_changes_do_not_inherit_curvature() {

    for change_ball in [false, true] {

        let mut tracker = CurveTracker::default();
        let start = Instant::now();
        tracker.observe(observation(start, 0.0));
        assert!(
            tracker
                .observe(observation(start + Duration::from_millis(16), 0.6))
                .curved
        );
        let mut next = observation(start + Duration::from_millis(17), 0.0);
        if change_ball {
            next.ball = 2;
        } else {
            next.target = "other";
        }
        let result = tracker.observe(next);
        assert!(!result.curved && !result.rejected);
        assert_eq!(result.turn_rate, 0.0);

    }

}

#[test]
fn long_gaps_restart_motion_without_a_fake_turn() {

    let mut tracker = CurveTracker::default();
    let start = Instant::now();
    tracker.observe(observation(start, 1.0));
    let next = tracker.observe(observation(start + Duration::from_secs(1), 0.0));
    assert!(!next.curved && !next.rejected);

}

#[test]
fn invalid_samples_and_clock_reversal_do_not_poison_recovery() {

    for fault in 0..5 {

        let mut tracker = CurveTracker::default();
        let start = Instant::now();
        tracker.observe(observation(start, 0.0));
        let mut bad = observation(start + Duration::from_millis(10), 0.0);
        match fault {

            0 => bad.relative.x = f32::NAN,
            1 => bad.velocity.as_mut().unwrap().z = f32::INFINITY,
            2 => bad.coherent = false,
            3 => bad.now = start - Duration::from_millis(1),
            _ => bad.radius = f32::NAN,

        }
        let result = tracker.observe(bad);
        assert!(!result.valid && result.rejected);
        assert!(result.score.is_finite() && result.turn_rate.is_finite());
        assert!(
            !tracker
                .observe(observation(start + Duration::from_millis(20), 0.0))
                .rejected
        );

    }

}

#[test]
fn positional_motion_works_without_reported_velocity() {

    let mut tracker = CurveTracker::default();
    let start = Instant::now();
    let mut sample = observation(start, 0.0);
    sample.velocity = None;
    assert!(!tracker.observe(sample).valid);
    sample.relative.x -= 2.0;
    sample.now += Duration::from_millis(10);
    let result = tracker.observe(sample);
    assert!(result.valid && !result.rejected);
    assert_eq!(result.dot, 1.0);

}

#[test]
fn stopped_ball_does_not_inherit_a_turn() {

    let mut tracker = CurveTracker::default();
    let start = Instant::now();
    tracker.observe(observation(start, 0.0));
    tracker.observe(observation(start + Duration::from_millis(16), 0.6));
    let mut stopped = observation(start + Duration::from_millis(32), 0.6);
    stopped.velocity = Some(Vec3::default());
    let result = tracker.observe(stopped);
    assert!(!result.curved);
    assert_eq!(result.turn_rate, 0.0);
    assert_eq!(result.score, 0.0);

}

#[test]
fn angular_filter_is_consistent_across_sampling_rates() {

    let start = Instant::now();
    let mut rates = Vec::new();
    for hz in [60, 120, 240, 480, 1_000] {

        let mut tracker = CurveTracker::default();
        let mut result = CurveResult::default();
        for frame in 0..=hz / 5 {

            let seconds = frame as f32 / hz as f32;
            result = tracker.observe(observation(start + Duration::from_secs_f32(seconds), seconds * 3.0));

        }
        assert!(result.curved && result.rejected, "hz={hz}: {result:?}");
        rates.push(result.turn_rate);

    }
    for rate in rates {
        assert!((rate - 3.0).abs() < 0.02, "rate={rate}");
    }

}

#[test]
fn fast_straight_balls_and_small_direction_noise_do_not_hold() {

    let start = Instant::now();
    for speed in [10.0, 100.0, 500.0, 2_000.0, 10_000.0] {

        let mut tracker = CurveTracker::default();
        for index in 0..100 {

            let angle: f32 = if index % 2 == 0 { 0.001 } else { -0.001 };
            let mut sample = observation(start + Duration::from_millis(index * 2), angle);
            sample.velocity = Some(Vec3 { x: -speed * angle.cos(), y: 0.0, z: speed * angle.sin() });
            assert!(
                !tracker.observe(sample).rejected,
                "speed={speed}, sample={index}"
            );

        }

    }

}

#[test]
fn hysteresis_does_not_flip_at_the_direction_boundary() {

    let start = Instant::now();
    let mut tracker = CurveTracker::default();
    for (index, approach) in [0.15_f32, 0.21, 0.19, 0.30].into_iter().enumerate() {

        let result = tracker.observe(observation(start + Duration::from_millis(index as u64 * 16), approach.acos()));
        assert!(result.rejected);

    }
    assert!(
        !tracker
            .observe(observation(start + Duration::from_millis(80), 0.0))
            .rejected
    );

}

#[test]
fn vertical_and_horizontal_curves_have_the_same_result() {

    let start = Instant::now();
    let mut horizontal = CurveTracker::default();
    let mut vertical = CurveTracker::default();
    for index in 0..20 {

        let sample = observation(start + Duration::from_millis(index * 8), index as f32 * 0.04);
        let a = horizontal.observe(sample);
        let mut rotated = sample;
        let velocity = rotated.velocity.as_mut().unwrap();
        std::mem::swap(&mut velocity.y, &mut velocity.z);
        let b = vertical.observe(rotated);
        assert_eq!(a.rejected, b.rejected);
        assert_eq!(a.curved, b.curved);
        assert!((a.turn_rate - b.turn_rate).abs() < 0.001);

    }

}

#[test]
fn changed_direction_at_the_same_timestamp_is_not_hidden_by_the_old_sample() {

    let start = Instant::now();
    let mut tracker = CurveTracker::default();
    assert!(!tracker.observe(observation(start, 0.0)).rejected);
    let changed = tracker.observe(observation(start, std::f32::consts::PI));
    assert!(changed.rejected);
    assert!(changed.turn_rate.is_finite());

}

#[test]
fn extreme_finite_inputs_do_not_create_nonfinite_results() {

    let mut sample = observation(Instant::now(), 0.0);
    sample.relative.x = f32::MAX;
    sample.velocity.as_mut().unwrap().x = f32::MAX;
    let result = CurveTracker::default().observe(sample);
    assert!(!result.valid && result.rejected);
    assert!(result.score.is_finite() && result.turn_rate.is_finite() && result.dot.is_finite());

}

#[test]
fn refine_velocity_dropout_preserves_curve_evidence_and_age() {

    let start = Instant::now();
    let mut tracker = CurveTracker::default();
    tracker.observe(observation(start, 0.0));
    let turned = tracker.observe(observation(start + Duration::from_millis(16), 0.6));
    assert!(turned.rejected);

    for elapsed in [1, 8, 40, 81, 120] {

        let mut missing = observation(start + Duration::from_millis(16 + elapsed), 0.6);
        missing.velocity = None;
        let result = tracker.observe(missing);
        assert!(result.rejected, "dropout at {elapsed} ms: {result:?}");
        assert_eq!(result.turn_rate, turned.turn_rate);
        assert!((result.sample_age_ms - elapsed as f32).abs() < 0.001);
        assert_eq!(result.valid, elapsed <= 80);
        assert!(result.hold(true, false, None, 0.070));

    }

    let returned = tracker.observe(observation(start + Duration::from_millis(150), 0.0));
    assert!(returned.valid && !returned.rejected);

}

#[test]
fn refine_expired_physical_ray_cannot_release_curve_hold() {

    let result = CurveResult {
        rejected: true,
        valid: true,
        dot: 0.9,
        sample_age_ms: 30.0,
        ..Default::default()
    };
    assert!(result.hold(true, false, Some(0.020), 0.070));
    assert!(!result.hold(true, true, Some(0.020), 0.070));
    assert!(
        !CurveResult {
            sample_age_ms: 10.0,
            ..result
        }
        .hold(true, false, Some(0.020), 0.070)
    );

}

#[test]
fn nearby_incoming_curve_does_not_need_high_speed_to_release() {

    let curve = CurveResult {
        curved: true,
        rejected: true,
        valid: true,
        dot: 0.60,
        ..Default::default()
    };
    for speed in [20.0, 60.0, 180.0, 299.0] {

        let urgency = CurveUrgency {
            target_valid: true,
            snapshot_consistent: true,
            distinct_segments: 3,
            observation_age_ms: 0.0,
            closing_speed: speed,
            latest_inbound: true,
            distance: 4.0 + speed * 0.033,
            contact_radius: 4.0,
            conservative_tti: Some(0.033),
            send_deadline: 0.070,
        };
        assert!(!curve.hold_estimated(true, false, None, 0.070, urgency), "speed={speed}");
        for invalid in [
            CurveUrgency { distance: 50.0 + speed * 0.140, ..urgency },
            CurveUrgency { latest_inbound: false, ..urgency },
            CurveUrgency { observation_age_ms: 36.0, ..urgency },
            CurveUrgency { conservative_tti: Some(0.080), ..urgency },
            CurveUrgency { target_valid: false, ..urgency },
            CurveUrgency { send_deadline: f32::NAN, ..urgency },
            CurveUrgency { send_deadline: f32::INFINITY, ..urgency },
        ] {
            assert!(curve.hold_estimated(true, false, None, 0.070, invalid), "speed={speed}, {invalid:?}");
        }
        assert!(CurveResult { dot: 0.2, ..curve }.hold_estimated(true, false, None, 0.070, urgency));

    }

}
