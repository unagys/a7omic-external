#[test]
fn frozen_position_projects_with_zoomies_and_snaps_on_replication() {

    let now = Instant::now();
    let mut tracker = CommandTracker::default();
    let observed = Vec3 { x: 20.0, y: 0.0, z: 0.0 };
    let velocity = Vec3 { x: -200.0, y: 0.0, z: 0.0 };
    assert_eq!(
        tracker.project(1, observed, Some(velocity), now),
        (observed, false)
    );
    let (projected, active) = tracker.project(1, observed, Some(velocity), now + Duration::from_millis(20));
    assert!(active);
    assert!((projected.x - 16.0).abs() < 0.01);

    let replicated = Vec3 { x: 15.0, y: 0.0, z: 0.0 };
    assert_eq!(
        tracker.project(
            1,
            replicated,
            Some(velocity),
            now + Duration::from_millis(25)
        ),
        (replicated, false)
    );
    assert_eq!(
        tracker.project(
            1,
            replicated,
            Some(velocity),
            now + Duration::from_millis(146)
        ),
        (replicated, false)
    );

}

#[test]
fn zoomies_toi_requires_an_inbound_intersection() {

    let geometry = CollisionGeometry::sphere(6.0);
    let relative = Vec3 { x: 26.0, y: 0.0, z: 0.0 };
    let inbound = Vec3 { x: -200.0, y: 0.0, z: 0.0 };
    let outbound = Vec3 { x: 200.0, y: 0.0, z: 0.0 };

    assert!(
        (command_time_to_impact(relative, Some(inbound), geometry).unwrap() - 0.1).abs() < 0.001
    );
    assert!(command_time_to_impact(relative, Some(outbound), geometry).is_none());

}

#[test]
fn physical_turn_guard_keeps_contact_without_inventing_a_moderate_return() {

    let mut motion = estimate(Vec3 { x: 35.0, y: 0.0, z: 0.0 }, -35.0, 0.35, 0.01);
    motion.relative = Vec3 { x: 12.0, y: 0.0, z: 0.0 };
    let mut ball = BallState {
        address: 1,
        name: String::new(),
        target: "local".to_string(),
        from: None,
        position: motion.relative,
        reported_velocity: motion.observed_ball_velocity,
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: -35.0, y: 0.0, z: 0.0 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let geometry = CollisionGeometry::sphere(6.0);
    assert!(waiting_for_physical_turn(
        &ball, motion, geometry, 0.1, false
    ));
    ball.command_velocity.as_mut().unwrap().x = -200.0;
    assert!(waiting_for_physical_turn(
        &ball, motion, geometry, 0.1, false
    ));
    ball.command_velocity.as_mut().unwrap().y = 400.0;
    assert!(waiting_for_physical_turn(
        &ball, motion, geometry, 0.1, false
    ));
    ball.command_velocity.as_mut().unwrap().y = 0.0;
    ball.command_velocity.as_mut().unwrap().x = -35.0;
    motion.observed_ball_velocity.x = -35.0;
    assert!(!waiting_for_physical_turn(
        &ball, motion, geometry, 0.1, false
    ));
    motion.observed_ball_velocity.x = 35.0;
    motion.player_velocity.x = 100.0;
    assert!(waiting_for_physical_turn(
        &ball, motion, geometry, 0.1, false
    ));
    motion.player_velocity.x = 0.0;
    motion.relative.x = 5.0;
    assert!(!waiting_for_physical_turn(
        &ball, motion, geometry, 0.1, false
    ));
    motion.relative.x = 12.0;
    ball.command_velocity.as_mut().unwrap().x = 35.0;
    assert!(waiting_for_physical_turn(
        &ball, motion, geometry, 0.1, false
    ));
    motion.observed_ball_velocity.x = -100.0;
    ball.reported_velocity.x = -100.0;
    assert!(!waiting_for_physical_turn(
        &ball, motion, geometry, 0.1, false
    ));

}

#[test]
fn fast_reentry_uses_measured_distance_drop_before_stale_outward_velocity() {

    let mut motion = estimate(Vec3 { x: 1056.0, y: 0.0, z: 0.0 }, 333.0, -4.0, 0.012);
    motion.relative.x = 97.0;
    let mut ball = BallState {
        address: 1,
        name: String::new(),
        target: "local".to_string(),
        from: Some("other".to_string()),
        position: motion.relative,
        reported_velocity: motion.observed_ball_velocity,
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: -1056.0, y: 0.0, z: 0.0 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let geometry = CollisionGeometry::sphere(6.0);
    assert!(!waiting_for_physical_turn(
        &ball, motion, geometry, 0.12, false
    ));
    motion.latest.distance_delta = 4.0;
    assert!(waiting_for_physical_turn(
        &ball, motion, geometry, 0.12, false
    ));
    motion.latest.distance_delta = -4.0;
    ball.command_velocity.as_mut().unwrap().x = 1056.0;
    assert!(waiting_for_physical_turn(
        &ball, motion, geometry, 0.12, false
    ));

}

#[test]
fn aligned_fast_physical_return_beats_stale_outbound_command() {

    let geometry = CollisionGeometry::sphere(6.0);
    let mut motion = estimate(Vec3 { x: 88.67911, y: 20.05699, z: 384.03815 }, 164.02252, -1.0647, 0.004);
    motion.relative = Vec3 { x: -19.44168, y: -7.517044, z: -29.585974 };
    motion.observed_ball_velocity = Vec3 { x: 14.245805, y: 2.1905763, z: 44.687508 };
    motion.player_velocity = Vec3::default();
    motion.distinct_segments = 2;
    let ball = BallState {
        address: 1,
        name: "ball".to_string(),
        target: "local".to_string(),
        from: Some("other".to_string()),
        position: Vec3::default(),
        command_velocity: Some(Vec3 { x: -285.94305, y: -66.59569, z: -395.98193 }),
        reported_velocity: Vec3 { x: 88.67911, y: 20.05699, z: 384.03815 },
        reported_velocity_valid: true,
        radius: 1.5,
        snapshot_consistent: true,
    };

    assert!(!waiting_for_physical_turn(
        &ball, motion, geometry, 0.107, false
    ));
    assert!(!waiting_for_physical_turn(
        &ball, motion, geometry, 0.040, false
    ));

}

#[test]
fn targeted_deadline_covers_a_homing_path_before_linear_contact() {

    let mut motion = estimate(Vec3 { x: -100.0, y: 100.0, z: 0.0 }, 100.0, -1.0, 0.01);
    motion.distinct_segments = 1;
    let geometry = CollisionGeometry::sphere(8.0);
    let linear = physics::predict(motion, geometry, 0.12);
    let targeted = targeted_time_to_impact(motion, None, geometry).unwrap();

    assert!(linear.time_to_impact.is_none());
    assert!((targeted - 0.084_85).abs() < 0.001);

}

#[test]
fn targeted_deadline_avoids_lateral_speed_without_fast_homing_command() {

    let mut motion = estimate(Vec3 { x: -57.0, y: 108.0, z: 0.0 }, 57.0, -0.57, 0.01);
    motion.relative = Vec3 { x: 31.0, y: 0.0, z: 0.0 };
    let geometry = CollisionGeometry::sphere(6.5);
    let command = Vec3 { x: -28.0, y: 0.0, z: 0.0 };

    assert!(target_speed_evidence(motion, Some(command)).unwrap() > 120.0);
    assert!(targeted_time_to_impact(motion, Some(command), geometry).unwrap() > 0.4);

}

#[test]
fn targeted_deadline_uses_bounded_zoomies_speed_after_positional_proof() {

    let mut motion = estimate(Vec3 { x: -350.0, y: 0.0, z: 0.0 }, 350.0, -3.5, 0.01);
    motion.relative = Vec3 { x: 50.0, y: 0.0, z: 0.0 };
    let geometry = CollisionGeometry::sphere(8.0);
    let command = Vec3 { x: -900.0, y: 0.0, z: 0.0 };
    let targeted = targeted_time_to_impact(motion, Some(command), geometry).unwrap();

    assert!((targeted - 0.074_01).abs() < 0.001);

}

#[test]
fn accelerating_homing_return_uses_confirmed_physical_acceleration() {

    let physical = Vec3 { x: -323.0, y: 0.0, z: 0.0 };
    let mut motion = estimate(physical, 323.0, -5.0, 0.016);
    motion.relative.x = 143.0;
    motion.closing_acceleration_high = 4_800.0;
    let command = Vec3 { x: -851.0, y: 0.0, z: 0.0 };
    let geometry = CollisionGeometry::sphere(8.0);
    let accelerated = targeted_time_to_impact(motion, Some(command), geometry).unwrap();
    assert!(accelerated <= 0.19, "{accelerated}");

    motion.latest.distance_delta = 1.0;
    let outward = targeted_time_to_impact(motion, Some(command), geometry).unwrap();
    assert!(outward > 0.24, "{outward}");

    motion.latest.distance_delta = -5.0;
    motion.observed_ball_velocity = Vec3 { x: 0.0, y: 0.0, z: 323.0 };
    let sideways = targeted_time_to_impact(motion, Some(command), geometry).unwrap();
    assert!(sideways > 0.24, "{sideways}");

}

#[test]
fn fresh_inbound_displacement_beats_stale_smoothed_closing() {

    let mut motion = estimate(Vec3 { x: -1_740.0, y: 0.0, z: 0.0 }, 388.0, -20.0, 0.021);
    motion.relative.x = 112.0;
    motion.latest.closing = 1_740.0;
    let command = Vec3 { x: -275.0, y: 0.0, z: 591.0 };
    let geometry = CollisionGeometry::sphere(8.0);
    let inbound = targeted_time_to_impact(motion, Some(command), geometry).unwrap();
    assert!(inbound < 0.15, "{inbound}");

    motion.latest.distance_delta = 3.0;
    let outward = targeted_time_to_impact(motion, Some(command), geometry).unwrap();
    assert!(outward > 0.24, "{outward}");

    motion.latest.distance_delta = -20.0;
    motion.observed_ball_velocity = Vec3 { x: 0.0, y: 0.0, z: 1_740.0 };
    let sideways = targeted_time_to_impact(motion, Some(command), geometry).unwrap();
    assert!(sideways > 0.24, "{sideways}");

}

#[test]
fn measured_curve_turn_can_use_the_faster_homing_command() {

    let mut motion = estimate(Vec3 { x: 308.0, y: 46.0, z: 50.0 }, 220.0, -4.4, 0.019);
    motion.relative = Vec3 { x: -80.5, y: -1.7, z: -116.4 };
    motion.confidence = 0.4;
    let command = Vec3 { x: 449.0, y: 17.0, z: 987.0 };
    let geometry = CollisionGeometry::sphere(8.0);
    let time = confirmed_homing_time(motion, Some(command), geometry, 0.732, 0.0).unwrap();
    assert!(time > 0.10 && time < 0.16, "{time}");

    assert!(confirmed_homing_time(motion, Some(command), geometry, 0.36, 0.0).is_none());
    motion.latest.distance_delta = 4.4;
    assert!(confirmed_homing_time(motion, Some(command), geometry, 0.732, 0.0).is_none());
    motion.latest.distance_delta = -4.4;
    motion.observed_ball_velocity = Vec3 { x: 0.0, y: 0.0, z: -315.0 };
    assert!(confirmed_homing_time(motion, Some(command), geometry, 0.732, 0.0).is_none());

}

#[test]
fn first_measured_curve_return_uses_homing_speed() {

    let observed = Vec3 { x: -68.5, y: -2.4, z: -74.7 };
    let mut motion = estimate(observed, 101.0, -1.95, 0.016);
    motion.relative = Vec3 { x: 30.6, y: -0.4, z: 54.3 };
    motion.latest.closing = 122.0;
    let command = Vec3 { x: -172.2, y: -40.7, z: -273.1 };
    let geometry = CollisionGeometry::sphere(8.0);
    let time = confirmed_homing_time(motion, Some(command), geometry, 0.97, 0.0).unwrap();
    assert!(time < 0.19, "{time}");

    motion.latest.distance_delta = -1.0;
    assert!(confirmed_homing_time(motion, Some(command), geometry, 0.97, 0.0).is_none());

}

#[test]
fn measured_return_uses_fresh_physical_direction_when_command_is_stale() {

    let velocity = Vec3 { x: 389.1, y: 30.6, z: -718.4 };
    let mut motion = estimate(velocity, 0.0, -13.0, 0.018);
    motion.relative = Vec3 { x: -107.2, y: -1.8, z: 74.2 };
    motion.confidence = 0.42;
    let mut curve = CurveResult {
        valid: true,
        dot: 0.89,
        velocity: Some(velocity),
        ..Default::default()
    };
    let geometry = CollisionGeometry::sphere(8.0);
    let time = measured_return_time(motion, curve, geometry).unwrap();
    assert!(time > 0.15 && time < 0.18, "{time}");

    motion.latest.distance_delta = 1.0;
    assert!(measured_return_time(motion, curve, geometry).is_none());
    motion.latest.distance_delta = -13.0;
    curve.dot = 0.2;
    assert!(measured_return_time(motion, curve, geometry).is_none());

}

#[test]
fn targeted_deadline_uses_bounded_homing_speed_after_outbound_motion() {

    let mut motion = estimate(Vec3 { x: 100.0, y: 0.0, z: 0.0 }, -100.0, 1.0, 0.01);
    motion.closing_high = 0.0;
    motion.latest.closing = -100.0;
    motion.relative = Vec3 { x: 50.0, y: 0.0, z: 0.0 };

    let targeted =
        targeted_time_to_impact(motion, Some(Vec3 { x: -900.0, y: 0.0, z: 0.0 }), CollisionGeometry::sphere(8.0))
            .unwrap();

    assert!((targeted - 0.233_33).abs() < 0.001);

}

#[test]
fn targeted_deadline_rejects_raw_speed_without_a_distinct_motion_segment() {

    let mut motion = estimate(Vec3 { x: -100.0, y: 0.0, z: 0.0 }, 100.0, -1.0, 0.01);
    motion.distinct_segments = 0;

    assert!(
        targeted_time_to_impact(
            motion,
            Some(Vec3 {
                x: -900.0,
                y: 0.0,
                z: 0.0,
            }),
            CollisionGeometry::sphere(8.0),
        )
        .is_none()
    );

}

#[test]
fn targeted_deadline_rejects_sideways_and_outbound_motion() {

    let geometry = CollisionGeometry::sphere(8.0);
    let mut sideways = estimate(Vec3 { x: 0.0, y: 0.0, z: 300.0 }, 0.0, 0.0, 0.01);
    sideways.relative = Vec3 { x: 50.0, y: 0.0, z: 0.0 };
    sideways.closing_high = 0.0;
    let mut outbound = estimate(Vec3 { x: 300.0, y: 0.0, z: 0.0 }, -300.0, 3.0, 0.01);
    outbound.relative = sideways.relative;
    outbound.closing_high = 0.0;

    assert!(targeted_time_to_impact(sideways, None, geometry).is_none());
    assert!(targeted_time_to_impact(outbound, None, geometry).is_none());

}
use super::*;
