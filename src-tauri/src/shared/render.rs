use std::sync::OnceLock;
use std::time::Instant;

use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::frame::DrawCommand;
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};

mod color;
pub(crate) mod icons;
mod player_pills;
mod text;

pub(crate) use color::{parse_color, with_alpha};
pub(crate) use player_pills::{PlayerPillLabels, draw_player_pills};
pub(crate) use text::push_text_with_outline;

static __crosshair_epoch: OnceLock<Instant> = OnceLock::new();

pub(crate) fn draw_crosshair(
    frame: &mut crate::shared::frame::RenderFrame,
    bounds: WindowBounds,
    settings: &crate::settings::UniversalCrosshairSettings,
) {
    draw_crosshair_with_target(frame, bounds, settings, None);
}

pub(crate) fn draw_crosshair_with_target(
    frame: &mut crate::shared::frame::RenderFrame,
    bounds: WindowBounds,
    settings: &crate::settings::UniversalCrosshairSettings,
    target_point: Option<Vec2>,
) {
    if !settings.enabled {
        return;
    }
    let screen_center = Vec2 {
        x: bounds.width as f32 * 0.5,
        y: bounds.height as f32 * 0.5,
    };
    let targeted = target_point.is_some();
    let center = if settings.follow_target {
        target_point.unwrap_or(screen_center)
    } else {
        screen_center
    };
    let alpha = (settings.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let color = with_alpha(
        parse_color(if targeted && settings.target_color_enabled {
            &settings.target_color
        } else {
            &settings.color
        }),
        alpha,
    );
    let spin = settings.spin_enabled.then(|| {
        __crosshair_epoch
            .get_or_init(Instant::now)
            .elapsed()
            .as_secs_f32()
            * settings.spin_speed
    });
    let radians = (settings.rotation + spin.unwrap_or_default()).to_radians();
    let sin = radians.sin();
    let cos = radians.cos();
    let rotate = |point: Vec2| Vec2 {
        x: center.x + (point.x - center.x) * cos - (point.y - center.y) * sin,
        y: center.y + (point.x - center.x) * sin + (point.y - center.y) * cos,
    };
    let segment_count = settings.segments.clamp(2, 12);
    let lines = (0..segment_count).map(|index| {
        let angle = std::f32::consts::TAU * f32::from(index) / f32::from(segment_count);
        let direction = Vec2 {
            x: angle.cos(),
            y: angle.sin(),
        };
        (
            Vec2 {
                x: center.x + direction.x * settings.gap,
                y: center.y + direction.y * settings.gap,
            },
            Vec2 {
                x: center.x + direction.x * (settings.gap + settings.size),
                y: center.y + direction.y * (settings.gap + settings.size),
            },
        )
    });
    if settings.lines {
        for (start, end) in lines {
            if settings.outline {
                frame.commands.push(DrawCommand::Line {
                    start: rotate(start),
                    end: rotate(end),
                    color: with_alpha(parse_color(&settings.outline_color), alpha),
                    thickness: settings.thickness + settings.outline_thickness * 2.0,
                });
            }
            frame.commands.push(DrawCommand::Line {
                start: rotate(start),
                end: rotate(end),
                color,
                thickness: settings.thickness,
            });
        }
    }
    if settings.dot {
        let radius = settings.thickness.max(1.0) * settings.dot_scale;
        let dot_color = if settings.dot_color_enabled {
            with_alpha(parse_color(&settings.dot_color), alpha)
        } else {
            color
        };
        if settings.outline {
            frame.commands.push(DrawCommand::FilledCircle {
                center,
                radius: radius + settings.outline_thickness + 0.5,
                color: with_alpha(parse_color(&settings.outline_color), alpha),
            });
        }
        frame.commands.push(DrawCommand::FilledCircle {
            center,
            radius,
            color: dot_color,
        });
    }
}

#[cfg(test)]
mod crosshair_tests {
    use super::*;

    #[test]
    fn center_dot_uses_its_own_color() {
        let mut frame = crate::shared::frame::RenderFrame::default();
        let settings = crate::settings::UniversalCrosshairSettings {
            enabled: true,
            dot: true,
            dot_color: "#12ABEF".to_string(),
            dot_color_enabled: true,
            lines: false,
            ..Default::default()
        };

        draw_crosshair(
            &mut frame,
            WindowBounds {
                width: 100,
                height: 100,
                ..Default::default()
            },
            &settings,
        );

        assert!(frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::FilledCircle { color, .. } if *color == [0x12, 0xAB, 0xEF, 255]
        )));
    }
}

pub(crate) fn draw_corner_box(
    commands: &mut Vec<DrawCommand>,
    min: Vec2,
    max: Vec2,
    color: [u8; 4],
    thickness: f32,
) {
    let horizontal = (max.x - min.x).abs() * 0.3;
    let vertical = (max.y - min.y).abs() * 0.2;
    let segments = [
        (
            min,
            Vec2 {
                x: min.x + horizontal,
                y: min.y,
            },
        ),
        (
            min,
            Vec2 {
                x: min.x,
                y: min.y + vertical,
            },
        ),
        (
            Vec2 { x: max.x, y: min.y },
            Vec2 {
                x: max.x - horizontal,
                y: min.y,
            },
        ),
        (
            Vec2 { x: max.x, y: min.y },
            Vec2 {
                x: max.x,
                y: min.y + vertical,
            },
        ),
        (
            Vec2 { x: min.x, y: max.y },
            Vec2 {
                x: min.x + horizontal,
                y: max.y,
            },
        ),
        (
            Vec2 { x: min.x, y: max.y },
            Vec2 {
                x: min.x,
                y: max.y - vertical,
            },
        ),
        (
            max,
            Vec2 {
                x: max.x - horizontal,
                y: max.y,
            },
        ),
        (
            max,
            Vec2 {
                x: max.x,
                y: max.y - vertical,
            },
        ),
    ];
    for (start, end) in segments {
        commands.push(DrawCommand::Line {
            start,
            end,
            color,
            thickness,
        });
    }
}

pub(crate) fn draw_health_bar(
    commands: &mut Vec<DrawCommand>,
    min: Vec2,
    max: Vec2,
    health: f32,
    max_health: f32,
    color: [u8; 4],
) {
    let ratio = (health / max_health.max(1.0)).clamp(0.0, 1.0);
    let height = max.y - min.y;
    let width = (height * 0.035).clamp(4.0, 7.0);
    let gap = (height * 0.015).clamp(3.0, 5.0);
    let inset = 1.0;
    let outline_min = Vec2 {
        x: min.x - gap - width,
        y: min.y - 1.0,
    };
    let outline_max = Vec2 {
        x: min.x - gap,
        y: max.y + 1.0,
    };
    let track_min = Vec2 {
        x: outline_min.x + inset,
        y: min.y,
    };
    let track_max = Vec2 {
        x: outline_max.x - inset,
        y: max.y,
    };
    let fill_min = Vec2 {
        x: track_min.x,
        y: track_max.y - (max.y - min.y) * ratio,
    };
    commands.push(DrawCommand::FilledRoundedRect {
        min: outline_min,
        max: outline_max,
        radius: width * 0.5,
        color: [0, 0, 0, 220],
    });
    commands.push(DrawCommand::FilledRoundedRect {
        min: track_min,
        max: track_max,
        radius: (width - inset * 2.0) * 0.5,
        color: [18, 20, 22, 230],
    });
    commands.push(DrawCommand::FilledRoundedRect {
        min: fill_min,
        max: track_max,
        radius: (width - inset * 2.0) * 0.5,
        color,
    });
}

pub(crate) fn draw_skeleton(
    commands: &mut Vec<DrawCommand>,
    player: &PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    color: [u8; 4],
) {
    draw_skeleton_with_thickness(commands, player, matrix, bounds, color, 1.0);
}

pub(crate) const __skeleton_bones: &[(&str, &str)] = &[
    ("Head", "UpperTorso"),
    ("UpperTorso", "LowerTorso"),
    ("UpperTorso", "LeftUpperArm"),
    ("LeftUpperArm", "LeftLowerArm"),
    ("LeftLowerArm", "LeftHand"),
    ("UpperTorso", "RightUpperArm"),
    ("RightUpperArm", "RightLowerArm"),
    ("RightLowerArm", "RightHand"),
    ("LowerTorso", "LeftUpperLeg"),
    ("LeftUpperLeg", "LeftLowerLeg"),
    ("LeftLowerLeg", "LeftFoot"),
    ("LowerTorso", "RightUpperLeg"),
    ("RightUpperLeg", "RightLowerLeg"),
    ("RightLowerLeg", "RightFoot"),
    ("Head", "Torso"),
    ("Torso", "Left Arm"),
    ("Torso", "Right Arm"),
    ("Torso", "Left Leg"),
    ("Torso", "Right Leg"),
];

#[derive(Clone, Copy)]
pub(crate) struct SkeletonBone {
    pub(crate) from_name: &'static str,
    pub(crate) from: Vec3,
    pub(crate) to_name: &'static str,
    pub(crate) to: Vec3,
}

fn part_ends(player: &PlayerSnapshot, name: &str) -> Option<(Vec3, Vec3)> {
    let center = *player.parts.get(name)?;
    let height = player.part_sizes.get(name)?.y.abs() * 0.5;
    let up = player
        .part_rotations
        .get(name)
        .map(|rotation| Vec3 {
            x: rotation.data[1],
            y: rotation.data[4],
            z: rotation.data[7],
        })
        .filter(|axis| {
            let length = (axis.x * axis.x + axis.y * axis.y + axis.z * axis.z).sqrt();
            length.is_finite() && length > 0.001
        })
        .unwrap_or(Vec3 {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        });
    let length = (up.x * up.x + up.y * up.y + up.z * up.z).sqrt();
    let offset = Vec3 {
        x: up.x / length * height,
        y: up.y / length * height,
        z: up.z / length * height,
    };

    Some((
        Vec3 {
            x: center.x + offset.x,
            y: center.y + offset.y,
            z: center.z + offset.z,
        },
        Vec3 {
            x: center.x - offset.x,
            y: center.y - offset.y,
            z: center.z - offset.z,
        },
    ))
}

pub(crate) fn skeleton_bones(player: &PlayerSnapshot) -> Vec<SkeletonBone> {
    let mut bones = Vec::new();
    if let (Some(torso), Some((derived_top, derived_bottom))) = (
        player.parts.get("Torso").copied(),
        part_ends(player, "Torso"),
    ) {
        let torso_top = player
            .parts
            .get("Torso Top")
            .copied()
            .unwrap_or(derived_top);
        let torso_bottom = player
            .parts
            .get("Torso Bottom")
            .copied()
            .unwrap_or(derived_bottom);

        if let Some(head) = player.parts.get("Head").copied() {
            bones.push(SkeletonBone {
                from_name: "Head",
                from: head,
                to_name: "Torso Top",
                to: torso_top,
            });
        }
        bones.extend([
            SkeletonBone {
                from_name: "Torso Top",
                from: torso_top,
                to_name: "Torso",
                to: torso,
            },
            SkeletonBone {
                from_name: "Torso",
                from: torso,
                to_name: "Torso Bottom",
                to: torso_bottom,
            },
        ]);
        for (name, top_name, bottom_name, hub_name, hub) in [
            (
                "Left Arm",
                "Left Arm Top",
                "Left Arm Bottom",
                "Torso Top",
                torso_top,
            ),
            (
                "Right Arm",
                "Right Arm Top",
                "Right Arm Bottom",
                "Torso Top",
                torso_top,
            ),
            (
                "Left Leg",
                "Left Leg Top",
                "Left Leg Bottom",
                "Torso Bottom",
                torso_bottom,
            ),
            (
                "Right Leg",
                "Right Leg Top",
                "Right Leg Bottom",
                "Torso Bottom",
                torso_bottom,
            ),
        ] {
            let Some((derived_top, derived_bottom)) = part_ends(player, name) else {
                continue;
            };
            let center = player.parts[name];
            let top = player.parts.get(top_name).copied().unwrap_or(derived_top);
            let bottom = player
                .parts
                .get(bottom_name)
                .copied()
                .unwrap_or(derived_bottom);
            let (middle_name, middle) = match name {
                "Left Arm" => player
                    .parts
                    .get("Left Arm Elbow")
                    .copied()
                    .map(|point| ("Left Arm Elbow", point))
                    .unwrap_or(("Left Arm", center)),
                "Right Arm" => player
                    .parts
                    .get("Right Arm Elbow")
                    .copied()
                    .map(|point| ("Right Arm Elbow", point))
                    .unwrap_or(("Right Arm", center)),
                "Left Leg" => ("Left Leg", center),
                _ => ("Right Leg", center),
            };

            bones.extend([
                SkeletonBone {
                    from_name: hub_name,
                    from: hub,
                    to_name: top_name,
                    to: top,
                },
                SkeletonBone {
                    from_name: top_name,
                    from: top,
                    to_name: middle_name,
                    to: middle,
                },
                SkeletonBone {
                    from_name: middle_name,
                    from: middle,
                    to_name: bottom_name,
                    to: bottom,
                },
            ]);
        }
        return bones;
    }
    for (from_name, to_name) in &__skeleton_bones[..14] {
        let (Some(from), Some(to)) = (
            player.parts.get(*from_name).copied(),
            player.parts.get(*to_name).copied(),
        ) else {
            continue;
        };

        bones.push(SkeletonBone {
            from_name,
            from,
            to_name,
            to,
        });
    }
    bones
}

pub(crate) fn skeleton_joints(player: &PlayerSnapshot) -> Vec<(&'static str, Vec3)> {
    skeleton_bones(player)
        .into_iter()
        .flat_map(|bone| [(bone.from_name, bone.from), (bone.to_name, bone.to)])
        .collect()
}

pub(crate) fn draw_skeleton_with_thickness(
    commands: &mut Vec<DrawCommand>,
    player: &PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    color: [u8; 4],
    thickness: f32,
) {
    for bone in skeleton_bones(player) {
        let Some(from) =
            world_to_screen(bone.from, matrix, bounds.width as f32, bounds.height as f32)
        else {
            continue;
        };
        let Some(to) = world_to_screen(bone.to, matrix, bounds.width as f32, bounds.height as f32)
        else {
            continue;
        };
        commands.push(DrawCommand::Line {
            start: from,
            end: to,
            color,
            thickness,
        });
    }
}
