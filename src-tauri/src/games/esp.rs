use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};

mod __frustum {
    use crate::services::players::PlayerSnapshot;
    pub(crate) use crate::shared::__view::Frustum;
    use crate::shared::shared_math::Vec3;

    impl Frustum {
        pub(crate) fn intersects_player(&self, player: &PlayerSnapshot) -> bool {
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for (name, position) in &player.parts {
                let Some(size) = player.part_sizes.get(name) else {
                    // an incomplete roster must not erase a visible limb.
                    return true;
                };
                let half = [size.x.abs() * 0.5, size.y.abs() * 0.5, size.z.abs() * 0.5];
                let center = [position.x, position.y, position.z];
                if !half.into_iter().chain(center).all(f32::is_finite) {
                    return true;
                }
                let extent = if let Some(rotation) = player.part_rotations.get(name)
                    && rotation.data.iter().all(|value| value.is_finite())
                    && rotation.data.iter().any(|value| value.abs() > 0.1)
                {
                    std::array::from_fn(|row| {
                        rotation.data[row * 3].abs() * half[0]
                            + rotation.data[row * 3 + 1].abs() * half[1]
                            + rotation.data[row * 3 + 2].abs() * half[2]
                    })
                } else {
                    let radius = (half[0] * half[0] + half[1] * half[1] + half[2] * half[2]).sqrt();
                    [radius; 3]
                };
                for axis in 0..3 {
                    min[axis] = min[axis].min(center[axis] - extent[axis]);
                    max[axis] = max[axis].max(center[axis] + extent[axis]);
                }
            }
            self.intersects_bounds(
                Vec3 {
                    x: min[0],
                    y: min[1],
                    z: min[2],
                },
                Vec3 {
                    x: max[0],
                    y: max[1],
                    z: max[2],
                },
            )
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::shared::shared_math::Mat4;

        fn perspective() -> Mat4 {
            Mat4 {
                data: [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -0.1, 0.0, 0.0, 1.0, 0.0,
                ],
            }
        }

        fn actor(center: Vec3) -> PlayerSnapshot {
            PlayerSnapshot {
                parts: [("Torso".into(), center)].into(),
                part_sizes: [(
                    "Torso".into(),
                    Vec3 {
                        x: 2.0,
                        y: 2.0,
                        z: 2.0,
                    },
                )]
                .into(),
                part_rotations: [(
                    "Torso".into(),
                    crate::shared::shared_math::Mat3 {
                        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    },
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
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: -10.0,
                },
                Vec3 {
                    x: -20.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 20.0,
                    y: 0.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 0.0,
                    y: -20.0,
                    z: 10.0,
                },
                Vec3 {
                    x: 0.0,
                    y: 20.0,
                    z: 10.0,
                },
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
            let mut player = actor(Vec3 {
                x: 20.0,
                y: 0.0,
                z: 10.0,
            });
            player.parts.insert(
                "Arm".into(),
                Vec3 {
                    x: 12.0,
                    y: 0.0,
                    z: 10.0,
                },
            );
            player.part_sizes.insert(
                "Arm".into(),
                Vec3 {
                    x: 1.0,
                    y: 8.0,
                    z: 1.0,
                },
            );
            player.part_rotations.insert(
                "Arm".into(),
                crate::shared::shared_math::Mat3 {
                    data: [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                },
            );
            assert!(Frustum::new(perspective()).intersects_player(&player));
        }

        #[test]
        fn camera_turn_zoom_and_aspect_changes_apply_without_cached_visibility() {
            let player = actor(Vec3 {
                x: 8.0,
                y: 0.0,
                z: 10.0,
            });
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
            let mut player = actor(Vec3 {
                x: 100.0,
                y: 0.0,
                z: 10.0,
            });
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
                        let min = Vec3 {
                            x: x as f32 * 3.0,
                            y: y as f32 * 3.0,
                            z: z as f32 * 3.0,
                        };
                        let max = Vec3 {
                            x: min.x + 2.0,
                            y: min.y + 4.0,
                            z: min.z + 6.0,
                        };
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
                            || [(-1.0, 0), (1.0, 0), (-1.0, 1), (1.0, 1)].into_iter().any(
                                |(side, axis)| {
                                    corners
                                        .iter()
                                        .all(|point| side * point[axis] > point[2] * 1.005 + 0.0001)
                                },
                            );
                        assert_eq!(
                            view.intersects_bounds(min, max),
                            !outside,
                            "{min:?} {max:?}"
                        );
                    }
                }
            }
        }
    }
}
pub(crate) use __frustum::Frustum;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CoreProjection {
    pub(crate) top: Vec2,
    pub(crate) bottom: Vec2,
    pub(crate) center: Vec2,
    pub(crate) min: Vec2,
    pub(crate) max: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProjectedPlayer<'a> {
    pub(crate) player: &'a PlayerSnapshot,
    pub(crate) projection: CoreProjection,
}

pub(crate) fn point_on_screen(point: Vec2, bounds: WindowBounds) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.x >= 0.0
        && point.y >= 0.0
        && point.x <= bounds.width as f32
        && point.y <= bounds.height as f32
}

pub(crate) fn hitbox_points(
    position: Vec3,
    size: Option<Vec3>,
) -> impl ExactSizeIterator<Item = Vec3> {
    let half = size.map(|size| Vec3 {
        x: size.x.abs() * 0.5,
        y: size.y.abs() * 0.5,
        z: size.z.abs() * 0.5,
    });
    (0..if half.is_some() { 8 } else { 1 }).map(move |corner| {
        let Some(half) = half else {
            return position;
        };
        Vec3 {
            x: position.x + if corner & 4 == 0 { -half.x } else { half.x },
            y: position.y + if corner & 2 == 0 { -half.y } else { half.y },
            z: position.z + if corner & 1 == 0 { -half.z } else { half.z },
        }
    })
}

pub(crate) fn project_player_core(
    player: &PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<CoreProjection> {
    let head = player.parts.get("Head")?;
    let root = player.parts.get("HumanoidRootPart")?;
    let top = world_to_screen(
        Vec3 {
            y: head.y + 0.65,
            ..*head
        },
        matrix,
        bounds.width as f32,
        bounds.height as f32,
    )?;
    let bottom = world_to_screen(
        Vec3 {
            y: root.y - 2.7,
            ..*root
        },
        matrix,
        bounds.width as f32,
        bounds.height as f32,
    )?;
    let height = bottom.y - top.y;
    if height <= 2.0 {
        return None;
    }
    let width = height * 0.42;

    Some(CoreProjection {
        top,
        bottom,
        center: Vec2 {
            x: (top.x + bottom.x) * 0.5,
            y: (top.y + bottom.y) * 0.5,
        },
        min: Vec2 {
            x: (top.x - width * 0.5).round(),
            y: top.y.round(),
        },
        max: Vec2 {
            x: (top.x + width * 0.5).round(),
            y: bottom.y.round(),
        },
    })
}

pub(crate) fn project_players(
    players: &[PlayerSnapshot],
    matrix: Mat4,
    bounds: WindowBounds,
    indicators: bool,
) -> Vec<ProjectedPlayer<'_>> {
    let frustum = Frustum::new(matrix);
    players
        .iter()
        .filter(|player| indicators || frustum.intersects_player(player))
        .filter_map(|player| {
            project_player_core(player, matrix, bounds)
                .map(|projection| ProjectedPlayer { player, projection })
        })
        .collect()
}

pub(crate) fn projected_avatar_bounds(
    player: &PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<(Vec2, Vec2)> {
    let points = player
        .parts
        .iter()
        .flat_map(|(name, position)| hitbox_points(*position, player.part_sizes.get(name).copied()))
        .filter_map(|position| {
            world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
        });
    let mut minimum = Vec2 {
        x: f32::INFINITY,
        y: f32::INFINITY,
    };
    let mut maximum = Vec2 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
    };
    for point in points {
        minimum.x = minimum.x.min(point.x);
        minimum.y = minimum.y.min(point.y);
        maximum.x = maximum.x.max(point.x);
        maximum.y = maximum.y.max(point.y);
    }
    if !minimum.x.is_finite()
        || !minimum.y.is_finite()
        || !maximum.x.is_finite()
        || !maximum.y.is_finite()
        || maximum.x - minimum.x <= 2.0
        || maximum.y - minimum.y <= 2.0
    {
        return None;
    }
    Some((
        Vec2 {
            x: minimum.x.floor(),
            y: minimum.y.floor(),
        },
        Vec2 {
            x: maximum.x.ceil(),
            y: maximum.y.ceil(),
        },
    ))
}
