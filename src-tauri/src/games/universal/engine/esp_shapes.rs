use super::*;

pub(super) fn draw_health_bar(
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

pub(super) fn draw_offscreen_indicator(
    commands: &mut Vec<DrawCommand>,
    target: Vec2,
    bounds: WindowBounds,
    color: [u8; 4],
) {
    if !target.x.is_finite() || !target.y.is_finite() || bounds.width < 40 || bounds.height < 40 {
        return;
    }
    let center = screen_center(bounds);
    let delta = Vec2 {
        x: target.x - center.x,
        y: target.y - center.y,
    };
    let length = (delta.x * delta.x + delta.y * delta.y).sqrt();
    if length <= f32::EPSILON {
        return;
    }
    let direction = Vec2 {
        x: delta.x / length,
        y: delta.y / length,
    };
    let horizontal = (center.x - 18.0) / direction.x.abs().max(0.0001);
    let vertical = (center.y - 18.0) / direction.y.abs().max(0.0001);
    let scale = horizontal.min(vertical);
    let anchor = Vec2 {
        x: center.x + direction.x * scale,
        y: center.y + direction.y * scale,
    };
    let perpendicular = Vec2 {
        x: -direction.y,
        y: direction.x,
    };
    let base = Vec2 {
        x: anchor.x - direction.x * 5.0,
        y: anchor.y - direction.y * 5.0,
    };
    commands.push(DrawCommand::Polygon {
        points: vec![
            Vec2 {
                x: anchor.x + direction.x * 7.0,
                y: anchor.y + direction.y * 7.0,
            },
            Vec2 {
                x: base.x + perpendicular.x * 5.0,
                y: base.y + perpendicular.y * 5.0,
            },
            Vec2 {
                x: base.x - perpendicular.x * 5.0,
                y: base.y - perpendicular.y * 5.0,
            },
        ],
        color,
        filled: true,
        thickness: 1.0,
    });
}

pub(super) fn draw_skeleton(
    commands: &mut Vec<DrawCommand>,
    player: &PlayerData,
    matrix: Mat4,
    bounds: WindowBounds,
    color: [u8; 4],
) {
    const BONES: &[(&str, &str)] = &[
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
    for (from, to) in BONES {
        let Some(from) = player.parts.get(*from).and_then(|position| {
            world_to_screen(*position, matrix, bounds.width as f32, bounds.height as f32)
        }) else {
            continue;
        };
        let Some(to) = player.parts.get(*to).and_then(|position| {
            world_to_screen(*position, matrix, bounds.width as f32, bounds.height as f32)
        }) else {
            continue;
        };
        commands.push(DrawCommand::Line {
            start: from,
            end: to,
            color,
            thickness: 1.0,
        });
    }
}

pub(super) fn draw_tracer(
    commands: &mut Vec<DrawCommand>,
    top: Vec2,
    bottom: Vec2,
    bounds: WindowBounds,
    color: [u8; 4],
) {
    commands.push(DrawCommand::Line {
        start: Vec2 {
            x: bounds.width as f32 * 0.5,
            y: bounds.height as f32,
        },
        end: Vec2 {
            x: top.x,
            y: bottom.y,
        },
        color,
        thickness: 1.0,
    });
}

#[path = "drawing_helpers.rs"]
mod drawing_helpers;
pub(super) use drawing_helpers::*;
