use super::*;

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
