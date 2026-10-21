use super::*;
use crate::shared::shared_math::Mat4;

fn perspective() -> Mat4 {

    Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -0.1, 0.0, 0.0, 1.0, 0.0],
    }

}

fn actor(center: Vec3) -> PlayerSnapshot {

    PlayerSnapshot {
        parts: [("Torso".into(), center)].into(),
        part_sizes: [("Torso".into(), Vec3 { x: 2.0, y: 2.0, z: 2.0 })].into(),
        part_rotations: [(
            "Torso".into(),
            crate::shared::shared_math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        )]
        .into(),
        ..Default::default()
    }

}

#[test]
fn rejects_actors_behind_and_outside_each_screen_edge() {

    let view = Frustum::new(perspective());
    assert!(view.intersects_player(&actor(Vec3 {
        x: 0.0,
        y: 0.0,
        z: 10.0
    })));
    for center in [
        Vec3 { x: 0.0, y: 0.0, z: -10.0 },
        Vec3 { x: -20.0, y: 0.0, z: 10.0 },
        Vec3 { x: 20.0, y: 0.0, z: 10.0 },
        Vec3 { x: 0.0, y: -20.0, z: 10.0 },
        Vec3 { x: 0.0, y: 20.0, z: 10.0 },
    ] {
        assert!(!view.intersects_player(&actor(center)), "{center:?}");
    }

}

#[test]
fn retains_partial_actors_and_bounds_crossing_the_camera() {

    let view = Frustum::new(perspective());
    assert!(view.intersects_player(&actor(Vec3 {
        x: 10.8,
        y: 0.0,
        z: 10.0
    })));
    assert!(view.intersects_player(&actor(Vec3 {
        x: 0.0,
        y: 0.0,
        z: 0.0
    })));
    assert!(view.intersects_bounds(
        Vec3 {
            x: -100.0,
            y: -100.0,
            z: 5.0
        },
        Vec3 {
            x: 100.0,
            y: 100.0,
            z: 6.0
        },
    ));

}

#[test]
fn keeps_a_rotated_limb_when_the_root_is_outside_the_view() {

    let mut player = actor(Vec3 { x: 20.0, y: 0.0, z: 10.0 });
    player.parts.insert("Arm".into(), Vec3 { x: 12.0, y: 0.0, z: 10.0 });
    player.part_sizes.insert("Arm".into(), Vec3 { x: 1.0, y: 8.0, z: 1.0 });
    player.part_rotations.insert(
        "Arm".into(),
        crate::shared::shared_math::Mat3 { data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] },
    );
    assert!(Frustum::new(perspective()).intersects_player(&player));

}

#[test]
fn camera_turn_zoom_and_aspect_changes_apply_without_cached_visibility() {

    let player = actor(Vec3 { x: 8.0, y: 0.0, z: 10.0 });
    let mut matrix = perspective();
    assert!(Frustum::new(matrix).intersects_player(&player));
    matrix.data[0] = 2.0;
    assert!(!Frustum::new(matrix).intersects_player(&player));
    matrix.data[0] = 0.5;
    assert!(Frustum::new(matrix).intersects_player(&player));
    matrix.data[14] = -1.0;
    assert!(!Frustum::new(matrix).intersects_player(&player));
    matrix.data[14] = 1.0;
    assert!(Frustum::new(matrix).intersects_player(&player));

}

#[test]
fn incomplete_bounds_or_camera_never_hide_an_actor() {

    let mut player = actor(Vec3 { x: 100.0, y: 0.0, z: 10.0 });
    assert!(Frustum::new(Mat4::default()).intersects_player(&player));
    player.part_sizes.clear();
    assert!(Frustum::new(perspective()).intersects_player(&player));
    assert!(Frustum::new(perspective()).intersects_player(&PlayerSnapshot::default()));

}

#[test]
fn bounds_test_matches_homogeneous_corner_clipping() {

    let matrix = perspective();
    let view = Frustum::new(matrix);
    for x in -8..=8 {
        for y in -8..=8 {
            for z in -4..=8 {

                let min = Vec3 { x: x as f32 * 3.0, y: y as f32 * 3.0, z: z as f32 * 3.0 };
                let max = Vec3 { x: min.x + 2.0, y: min.y + 4.0, z: min.z + 6.0 };
                let corners = (0..8)
                    .map(|index| {
                        [
                            if index & 1 == 0 { min.x } else { max.x },
                            if index & 2 == 0 { min.y } else { max.y },
                            if index & 4 == 0 { min.z } else { max.z },
                        ]
                    })
                    .collect::<Vec<_>>();
                let outside = corners.iter().all(|point| point[2] < -0.0001)
                    || [(-1.0, 0), (1.0, 0), (-1.0, 1), (1.0, 1)]
                        .into_iter()
                        .any(|(side, axis)| {
                            corners
                                .iter()
                                .all(|point| side * point[axis] > point[2] * 1.005 + 0.0001)
                        });
                assert_eq!(
                    view.intersects_bounds(min, max),
                    !outside,
                    "{min:?} {max:?}"
                );

            }
        }
    }

}
