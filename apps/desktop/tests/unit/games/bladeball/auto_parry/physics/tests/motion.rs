#[test]
fn repeated_polls_do_not_create_zero_velocity() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    assert!(tracker.push(1, point(20.0), Vec3::default(), point(-100.0), start));
    assert!(!tracker.push(
        1,
        point(20.0),
        Vec3::default(),
        point(-100.0),
        start + Duration::from_millis(4),
    ));
    assert!(tracker.push(
        1,
        point(19.0),
        Vec3::default(),
        point(-100.0),
        start + Duration::from_millis(10),
    ));
    let estimate = tracker.estimate(start + Duration::from_millis(10)).unwrap();
    assert!(estimate.closing_high > 90.0);
    assert_eq!(estimate.distinct_segments, 1);

}

#[test]
fn player_only_polls_do_not_shorten_the_ball_interval() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    assert!(tracker.push(1, point(20.0), point(0.0), point(-100.0), start));
    assert!(tracker.push(
        1,
        point(20.0),
        point(0.2),
        point(-100.0),
        start + Duration::from_millis(5),
    ));
    assert!(tracker.push(
        1,
        point(19.0),
        point(0.4),
        point(-100.0),
        start + Duration::from_millis(10),
    ));
    let estimate = tracker.estimate(start + Duration::from_millis(10)).unwrap();
    assert!((estimate.derived_speed - 100.0).abs() < 0.01);
    assert!((estimate.closing_high - 140.0).abs() < 0.01);
    assert_eq!(estimate.distinct_segments, 2);
    assert!((estimate.replication_interval_ms - 10.0).abs() < 0.01);

}

#[test]
fn local_only_motion_preserves_ball_displacement_age() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    assert!(tracker.push(1, point(20.0), point(0.0), point(-100.0), start));
    for at_ms in [10, 20, 30, 40] {
        assert!(tracker.push(
            1,
            point(20.0),
            point(at_ms as f32 * 0.1),
            point(-100.0),
            start + Duration::from_millis(at_ms),
        ));
    }

    let now = start + Duration::from_millis(40);
    assert_eq!(tracker.observation_age_ms(now), Some(0.0));
    assert_eq!(tracker.ball_displacement_age_ms(now), Some(40.0));
    assert!(tracker.push(
        1,
        point(19.0),
        point(4.0),
        point(-100.0),
        now + Duration::from_millis(10)
    ));
    assert_eq!(
        tracker.ball_displacement_age_ms(now + Duration::from_millis(10)),
        Some(0.0)
    );

}

#[test]
fn dense_player_motion_cannot_evict_sparse_ball_updates() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    assert!(tracker.push(1, point(20.0), point(0.0), point(-100.0), start));
    for at_ms in 1..50 {
        tracker.push(1, point(20.0), point(at_ms as f32 * 0.02), point(-100.0), start + Duration::from_millis(at_ms));
    }
    assert!(tracker.push(
        1,
        point(15.0),
        point(1.0),
        point(-100.0),
        start + Duration::from_millis(50),
    ));

    let estimate = tracker.estimate(start + Duration::from_millis(50)).unwrap();

    assert!((estimate.derived_speed - 100.0).abs() < 0.01);
    assert!((estimate.replication_interval_ms - 50.0).abs() < 0.01);
    assert!(estimate.closing_high > 110.0);

}

#[test]
fn twenty_hertz_ball_updates_keep_motion_and_curve_evidence() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    tracker.push(1, Vec3 { x: 30.0, y: 0.0, z: 0.0 }, Vec3::default(), Vec3::default(), start);
    tracker.push(
        1,
        Vec3 { x: 25.0, y: 0.0, z: 0.0 },
        Vec3::default(),
        Vec3::default(),
        start + Duration::from_millis(50),
    );
    tracker.push(
        1,
        Vec3 { x: 19.0, y: 1.0, z: 0.0 },
        Vec3::default(),
        Vec3::default(),
        start + Duration::from_millis(100),
    );

    let estimate = tracker.estimate(start + Duration::from_millis(140)).unwrap();
    assert_eq!(estimate.distinct_segments, 2);
    assert!((estimate.replication_interval_ms - 50.0).abs() < 0.01);
    assert!((estimate.observation_age_ms - 40.0).abs() < 0.01);
    assert!(estimate.incoming());
    assert!(length(estimate.lateral_acceleration) > 1.0);

}

#[test]
fn burst_then_freeze_reports_the_recent_replication_gap() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    tracker.push(1, point(30.0), Vec3::default(), Vec3::default(), start);
    tracker.push(1, point(29.5), Vec3::default(), Vec3::default(), start + Duration::from_millis(5));
    tracker.push(1, point(29.0), Vec3::default(), Vec3::default(), start + Duration::from_millis(10));
    tracker.push(1, point(28.5), Vec3::default(), Vec3::default(), start + Duration::from_millis(15));
    tracker.push(1, point(18.5), Vec3::default(), Vec3::default(), start + Duration::from_millis(115));

    let estimate = tracker.estimate(start + Duration::from_millis(115)).unwrap();
    assert!((estimate.replication_interval_ms - 100.0).abs() < 0.01);
    assert!(estimate.incoming());

}

#[test]
fn packetized_burst_contributes_without_crossing_the_current_deadline() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    for (at_ms, distance) in [(0, 30.0), (60, 27.6), (70, 26.6), (130, 24.2), (140, 23.2)] {
        tracker.push(1, point(distance), Vec3::default(), Vec3::default(), start + Duration::from_millis(at_ms));
    }

    let estimate = tracker.estimate(start + Duration::from_millis(140)).unwrap();
    let prediction = predict(estimate, CollisionGeometry::sphere(8.0), 0.080);

    assert!(estimate.latest.closing > 90.0);
    assert!(estimate.closing_high < 60.0);
    assert!(
        prediction
            .time_to_impact
            .is_some_and(|time| time > 0.080 && time < 0.180)
    );

}

#[test]
fn sustained_extreme_motion_still_reaches_the_deadline() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    tracker.push(1, point(30.0), Vec3::default(), Vec3::default(), start);
    tracker.push(1, point(24.0), Vec3::default(), Vec3::default(), start + Duration::from_millis(10));
    tracker.push(1, point(18.0), Vec3::default(), Vec3::default(), start + Duration::from_millis(20));

    let estimate = tracker.estimate(start + Duration::from_millis(20)).unwrap();
    let prediction = predict(estimate, CollisionGeometry::sphere(8.0), 0.080);

    assert!(estimate.closing_high > 500.0);
    assert!(prediction.time_to_impact.is_some_and(|time| time < 0.020));

}

#[test]
fn raw_spike_never_becomes_trusted_without_position_proof() {

    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    tracker.push(1, point(30.0), Vec3::default(), point(-60.0), start);
    tracker.push(1, point(29.4), Vec3::default(), point(-900.0), start + Duration::from_millis(10));
    tracker.push(1, point(28.8), Vec3::default(), point(-60.0), start + Duration::from_millis(20));
    let estimate = tracker.estimate(start + Duration::from_millis(20)).unwrap();
    assert!(!estimate.reported_trusted);
    assert!(estimate.closing_high < 100.0);

}

#[test]
fn one_recent_packet_burst_is_bounded_by_the_paced_path() {

    let paced = point(-250.0);
    let burst = bounded_recent_velocity(paced, point(-900.0));
    let sustained = bounded_recent_velocity(paced, point(-300.0));

    assert!((length(burst) - 462.5).abs() < 0.001);
    assert_eq!(sustained, point(-300.0));

}
use super::*;
#[test]
fn measured_speed_jump_replaces_the_slow_average_without_trusting_a_raw_spike() {

    let start = Instant::now();
    for reported_fast in [true, false] {

        let mut tracker = MotionTracker::default();
        for index in 0..=5 {
            tracker.push(
                1,
                point(50.0 - index as f32 * 0.2),
                Vec3::default(),
                point(-20.0),
                start + Duration::from_millis(index * 10),
            );
        }
        let now = start + Duration::from_millis(60);
        tracker.push(1, point(46.0), Vec3::default(), point(if reported_fast { -300.0 } else { -20.0 }), now);
        let estimate = tracker.estimate(now).unwrap();
        if reported_fast {

            assert!((estimate.relative_speed - 300.0).abs() < 0.01);
            assert!((estimate.paced_velocity.x + 300.0).abs() < 0.01);
            let prediction = predict(estimate, CollisionGeometry::sphere(4.0), 0.150);
            assert!(prediction.time_to_impact.is_some_and(|time| time <= 0.145));

        } else {
            assert!(estimate.relative_speed < 150.0);
        }

    }

}

#[test]
fn sustained_speed_jump_uses_position_proof_when_reported_speed_lags() {

    let start = Instant::now();
    for speed in [120.0, 300.0, 900.0] {

        let mut tracker = MotionTracker::default();
        for index in 0..=5 {
            tracker.push(
                1,
                point(50.0 - index as f32 * 0.2),
                Vec3::default(),
                point(-20.0),
                start + Duration::from_millis(index * 10),
            );
        }
        for (elapsed, steps) in [(60, 1.0), (70, 2.0)] {
            tracker.push(
                1,
                point(49.0 - steps * speed * 0.01),
                Vec3::default(),
                point(-20.0),
                start + Duration::from_millis(elapsed),
            );
        }
        let estimate = tracker.estimate(start + Duration::from_millis(70)).unwrap();
        assert!(!estimate.reported_trusted);
        assert!(
            (estimate.relative_speed - speed).abs() < 0.01,
            "{estimate:?}"
        );
        assert!((estimate.closing_high - speed).abs() < 0.01);

    }

}

#[test]
fn curved_speed_jump_replaces_the_slow_average_when_motion_agrees() {

    let start = Instant::now();
    for reported_fast in [true, false] {

        let mut tracker = MotionTracker::default();
        for index in 0..=5 {
            tracker.push(
                1,
                point(15.0 - index as f32 * 0.2),
                Vec3::default(),
                point(-20.0),
                start + Duration::from_millis(index * 10),
            );
        }
        let at = start + Duration::from_millis(60);
        let measured = Vec3 { x: -480.0, y: 0.0, z: 360.0 };
        tracker.push(
            1,
            Vec3 { x: 9.2, y: 0.0, z: 3.6 },
            Vec3::default(),
            if reported_fast { measured } else { point(-20.0) },
            at,
        );
        let estimate = tracker.estimate(at).unwrap();
        if reported_fast {

            assert!((estimate.relative_speed - 600.0).abs() < 0.01, "{estimate:?}");
            assert!(length(sub(estimate.paced_velocity, measured)) < 0.01);

        } else {
            assert!(estimate.relative_speed < 300.0, "unconfirmed spike: {estimate:?}");
        }

    }

}
