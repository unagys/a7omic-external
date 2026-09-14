#[test]
fn frozen_position_projects_with_zoomies_and_snaps_on_replication() {
    let now = Instant::now();
    let mut tracker = CommandTracker::default();
    let observed = Vec3 {
        x: 20.0,
        y: 0.0,
        z: 0.0,
    };
    let velocity = Vec3 {
        x: -200.0,
        y: 0.0,
        z: 0.0,
    };
    assert_eq!(
        tracker.project(1, observed, Some(velocity), now),
        (observed, false)
    );
    let (projected, active) =
        tracker.project(1, observed, Some(velocity), now + Duration::from_millis(20));
    assert!(active);
    assert!((projected.x - 16.0).abs() < 0.01);

    let replicated = Vec3 {
        x: 15.0,
        y: 0.0,
        z: 0.0,
    };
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
    let relative = Vec3 {
        x: 26.0,
        y: 0.0,
        z: 0.0,
    };
    let inbound = Vec3 {
        x: -200.0,
        y: 0.0,
        z: 0.0,
    };
    let outbound = Vec3 {
        x: 200.0,
        y: 0.0,
        z: 0.0,
    };

    assert!(
        (command_time_to_impact(relative, Some(inbound), geometry).unwrap() - 0.1).abs() < 0.001
    );
    assert!(command_time_to_impact(relative, Some(outbound), geometry).is_none());
}

#[test]
fn targeted_deadline_covers_a_homing_path_before_linear_contact() {
    let mut motion = estimate(
        Vec3 {
            x: -100.0,
            y: 100.0,
            z: 0.0,
        },
        100.0,
        -1.0,
        0.01,
    );
    motion.distinct_segments = 1;
    let geometry = CollisionGeometry::sphere(8.0);
    let linear = physics::predict(motion, geometry, 0.12);
    let targeted = targeted_time_to_impact(motion, None, geometry).unwrap();

    assert!(linear.time_to_impact.is_none());
    assert!((targeted - 0.084_85).abs() < 0.001);
}

#[test]
fn targeted_deadline_uses_bounded_zoomies_speed_after_positional_proof() {
    let mut motion = estimate(
        Vec3 {
            x: -350.0,
            y: 0.0,
            z: 0.0,
        },
        350.0,
        -3.5,
        0.01,
    );
    motion.relative = Vec3 {
        x: 50.0,
        y: 0.0,
        z: 0.0,
    };
    let geometry = CollisionGeometry::sphere(8.0);
    let command = Vec3 {
        x: -900.0,
        y: 0.0,
        z: 0.0,
    };
    let targeted = targeted_time_to_impact(motion, Some(command), geometry).unwrap();

    assert!((targeted - 0.074_01).abs() < 0.001);
}

#[test]
fn targeted_deadline_uses_bounded_homing_speed_after_outbound_motion() {
    let mut motion = estimate(
        Vec3 {
            x: 100.0,
            y: 0.0,
            z: 0.0,
        },
        -100.0,
        1.0,
        0.01,
    );
    motion.closing_high = 0.0;
    motion.latest.closing = -100.0;
    motion.relative = Vec3 {
        x: 50.0,
        y: 0.0,
        z: 0.0,
    };

    let targeted = targeted_time_to_impact(
        motion,
        Some(Vec3 {
            x: -900.0,
            y: 0.0,
            z: 0.0,
        }),
        CollisionGeometry::sphere(8.0),
    )
    .unwrap();

    assert!((targeted - 0.233_33).abs() < 0.001);
}

#[test]
fn targeted_deadline_rejects_raw_speed_without_a_distinct_motion_segment() {
    let mut motion = estimate(
        Vec3 {
            x: -100.0,
            y: 0.0,
            z: 0.0,
        },
        100.0,
        -1.0,
        0.01,
    );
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
    let mut sideways = estimate(
        Vec3 {
            x: 0.0,
            y: 0.0,
            z: 300.0,
        },
        0.0,
        0.0,
        0.01,
    );
    sideways.relative = Vec3 {
        x: 50.0,
        y: 0.0,
        z: 0.0,
    };
    sideways.closing_high = 0.0;
    let mut outbound = estimate(
        Vec3 {
            x: 300.0,
            y: 0.0,
            z: 0.0,
        },
        -300.0,
        3.0,
        0.01,
    );
    outbound.relative = sideways.relative;
    outbound.closing_high = 0.0;

    assert!(targeted_time_to_impact(sideways, None, geometry).is_none());
    assert!(targeted_time_to_impact(outbound, None, geometry).is_none());
}
use super::*;
