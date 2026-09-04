use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::frame::DrawCommand;
use crate::shared::shared_math::{Mat4, Vec2, world_to_screen};

mod color;
pub(crate) mod icons;
mod player_pills;
mod text;

pub(crate) use color::{parse_color, with_alpha};
pub(crate) use player_pills::{PlayerPillLabels, draw_player_pills};
pub(crate) use text::push_text_with_outline;

pub(crate) fn draw_crosshair(
    frame: &mut crate::shared::frame::RenderFrame,
    bounds: WindowBounds,
    settings: &crate::settings::UniversalCrosshairSettings,
) {
    if !settings.enabled {
        return;
    }
    let center = Vec2 {
        x: bounds.width as f32 * 0.5,
        y: bounds.height as f32 * 0.5,
    };
    let color = parse_color(&settings.color);
    for (start, end) in [
        (
            Vec2 {
                x: center.x - settings.gap - settings.size,
                y: center.y,
            },
            Vec2 {
                x: center.x - settings.gap,
                y: center.y,
            },
        ),
        (
            Vec2 {
                x: center.x + settings.gap,
                y: center.y,
            },
            Vec2 {
                x: center.x + settings.gap + settings.size,
                y: center.y,
            },
        ),
        (
            Vec2 {
                x: center.x,
                y: center.y - settings.gap - settings.size,
            },
            Vec2 {
                x: center.x,
                y: center.y - settings.gap,
            },
        ),
        (
            Vec2 {
                x: center.x,
                y: center.y + settings.gap,
            },
            Vec2 {
                x: center.x,
                y: center.y + settings.gap + settings.size,
            },
        ),
    ] {
        frame.commands.push(DrawCommand::Line {
            start,
            end,
            color,
            thickness: settings.thickness,
        });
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

pub(crate) fn draw_skeleton_with_thickness(
    commands: &mut Vec<DrawCommand>,
    player: &PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    color: [u8; 4],
    thickness: f32,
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
            thickness,
        });
    }
}
