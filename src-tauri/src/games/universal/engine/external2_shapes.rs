use super::*;

const __EXTERNAL_2_BONES: &[(&str, &str, bool)] = &[
    ("UpperTorso", "LowerTorso", true),
    ("UpperTorso", "LeftUpperArm", false),
    ("LeftUpperArm", "LeftLowerArm", false),
    ("LeftLowerArm", "LeftHand", false),
    ("UpperTorso", "RightUpperArm", false),
    ("RightUpperArm", "RightLowerArm", false),
    ("RightLowerArm", "RightHand", false),
    ("LowerTorso", "LeftUpperLeg", false),
    ("LeftUpperLeg", "LeftLowerLeg", false),
    ("LeftLowerLeg", "LeftFoot", false),
    ("LowerTorso", "RightUpperLeg", false),
    ("RightUpperLeg", "RightLowerLeg", false),
    ("RightLowerLeg", "RightFoot", false),
    ("Torso", "Left Arm", false),
    ("Torso", "Right Arm", false),
    ("Torso", "Left Leg", false),
    ("Torso", "Right Leg", false),
];

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_external_2_player(
    frame: &mut RenderFrame,
    player: &PlayerData,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalEspSettings,
    min: Vec2,
    max: Vec2,
    visible: bool,
) {
    let width = (max.x - min.x).abs();
    let body_thickness = (width * 0.34).clamp(5.0, 18.0);
    let limb_thickness = (width * 0.14).clamp(2.5, 8.0);
    let head_radius = (width * 0.18).clamp(3.0, 10.0);
    let not_visible = settings.wallcheck && !visible;
    let chams_color = if not_visible {
        parse_color(&settings.not_visible_color)
    } else {
        parse_color(&settings.external_2_chams_color)
    };
    let glow_color = if not_visible {
        parse_color(&settings.not_visible_color)
    } else {
        parse_color(&settings.external_2_glow_color)
    };

    draw_external_2_silhouette(
        &mut frame.commands,
        player,
        matrix,
        bounds,
        with_alpha(glow_color, 54),
        body_thickness + 6.0,
        limb_thickness + 4.0,
        head_radius + 4.0,
    );
    draw_external_2_silhouette(
        &mut frame.commands,
        player,
        matrix,
        bounds,
        with_alpha(chams_color, 176),
        body_thickness,
        limb_thickness,
        head_radius,
    );
    frame.commands.push(DrawCommand::Rect {
        min,
        max,
        color: with_alpha(parse_color(&settings.external_2_box_color), 232),
        thickness: 1.0,
    });
    draw_health_bar(
        &mut frame.commands,
        min,
        max,
        player.health,
        player.max_health,
        UniversalEspPosition::Left,
        parse_color(&settings.external_2_health_bar_color),
    );
    draw_labels(frame, player, min, max, settings);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_external_2_silhouette(
    commands: &mut Vec<DrawCommand>,
    player: &PlayerData,
    matrix: Mat4,
    bounds: WindowBounds,
    color: [u8; 4],
    body_thickness: f32,
    limb_thickness: f32,
    head_radius: f32,
) {
    if let Some(head) = project_part(player, "Head", matrix, bounds) {
        commands.push(DrawCommand::FilledCircle {
            center: head,
            radius: head_radius,
            color,
        });
    }

    if let Some(torso) = project_part(player, "Torso", matrix, bounds) {
        let half_width = body_thickness * 0.62;
        let half_height = body_thickness * 0.9;
        commands.push(DrawCommand::FilledRect {
            min: Vec2 {
                x: torso.x - half_width,
                y: torso.y - half_height,
            },
            max: Vec2 {
                x: torso.x + half_width,
                y: torso.y + half_height,
            },
            color,
        });
    }

    for &(from_name, to_name, thick) in __EXTERNAL_2_BONES {
        let Some(from) = project_part(player, from_name, matrix, bounds) else {
            continue;
        };
        let Some(to) = project_part(player, to_name, matrix, bounds) else {
            continue;
        };
        let thickness = if thick {
            body_thickness
        } else {
            limb_thickness
        };
        draw_external_2_segment(commands, from, to, color, thickness);
    }
}

pub(super) fn draw_external_2_segment(
    commands: &mut Vec<DrawCommand>,
    start: Vec2,
    end: Vec2,
    color: [u8; 4],
    thickness: f32,
) {
    commands.push(DrawCommand::Line {
        start,
        end,
        color,
        thickness,
    });
    let radius = thickness * 0.5;
    commands.push(DrawCommand::FilledCircle {
        center: start,
        radius,
        color,
    });
    commands.push(DrawCommand::FilledCircle {
        center: end,
        radius,
        color,
    });
}

pub(super) fn project_part(
    player: &PlayerData,
    name: &str,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<Vec2> {
    player.parts.get(name).and_then(|position| {
        world_to_screen(*position, matrix, bounds.width as f32, bounds.height as f32)
    })
}
