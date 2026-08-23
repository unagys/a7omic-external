use super::*;

#[derive(Default)]
pub(super) struct LabelOffsets {
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_positioned_text(
    commands: &mut Vec<DrawCommand>,
    side: UniversalEspPosition,
    min: Vec2,
    max: Vec2,
    text: String,
    color: [u8; 4],
    offsets: &mut LabelOffsets,
) {
    let center_x = (min.x + max.x) * 0.5;
    let estimated_width = text.chars().count() as f32 * 6.5;
    let (position, centered) = match side {
        UniversalEspPosition::Top => {
            let position = Vec2 {
                x: center_x,
                y: min.y - 4.0 - offsets.top,
            };
            offsets.top += 15.0;
            (position, true)
        }
        UniversalEspPosition::Bottom => {
            let position = Vec2 {
                x: center_x,
                y: max.y + 16.0 + offsets.bottom,
            };
            offsets.bottom += 15.0;
            (position, true)
        }
        UniversalEspPosition::Left => {
            let position = Vec2 {
                x: min.x - 5.0 - estimated_width,
                y: min.y + 14.0 + offsets.left,
            };
            offsets.left += 15.0;
            (position, false)
        }
        UniversalEspPosition::Right => {
            let position = Vec2 {
                x: max.x + 5.0,
                y: min.y + 14.0 + offsets.right,
            };
            offsets.right += 15.0;
            (position, false)
        }
    };
    push_text(commands, position, text, color, centered);
}

pub(super) fn draw_corner_box(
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

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_health_bar(
    commands: &mut Vec<DrawCommand>,
    min: Vec2,
    max: Vec2,
    health: f32,
    max_health: f32,
    side: UniversalEspPosition,
    color: [u8; 4],
) {
    let ratio = (health / max_health.max(1.0)).clamp(0.0, 1.0);
    let (background_min, background_max, fill_min, fill_max) = match side {
        UniversalEspPosition::Left => {
            let background_min = Vec2 {
                x: min.x - 6.0,
                y: min.y,
            };
            let background_max = Vec2 {
                x: min.x - 3.0,
                y: max.y,
            };
            let fill_min = Vec2 {
                x: background_min.x,
                y: background_max.y - (max.y - min.y) * ratio,
            };
            (background_min, background_max, fill_min, background_max)
        }
        UniversalEspPosition::Right => {
            let background_min = Vec2 {
                x: max.x + 3.0,
                y: min.y,
            };
            let background_max = Vec2 {
                x: max.x + 6.0,
                y: max.y,
            };
            let fill_min = Vec2 {
                x: background_min.x,
                y: background_max.y - (max.y - min.y) * ratio,
            };
            (background_min, background_max, fill_min, background_max)
        }
        UniversalEspPosition::Top => {
            let background_min = Vec2 {
                x: min.x,
                y: min.y - 6.0,
            };
            let background_max = Vec2 {
                x: max.x,
                y: min.y - 3.0,
            };
            let fill_max = Vec2 {
                x: background_min.x + (max.x - min.x) * ratio,
                y: background_max.y,
            };
            (background_min, background_max, background_min, fill_max)
        }
        UniversalEspPosition::Bottom => {
            let background_min = Vec2 {
                x: min.x,
                y: max.y + 3.0,
            };
            let background_max = Vec2 {
                x: max.x,
                y: max.y + 6.0,
            };
            let fill_max = Vec2 {
                x: background_min.x + (max.x - min.x) * ratio,
                y: background_max.y,
            };
            (background_min, background_max, background_min, fill_max)
        }
    };
    commands.push(DrawCommand::FilledRect {
        min: background_min,
        max: background_max,
        color: [0, 0, 0, 180],
    });
    commands.push(DrawCommand::FilledRect {
        min: fill_min,
        max: fill_max,
        color,
    });
}

pub(super) fn point_on_screen(point: Vec2, bounds: WindowBounds) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.x >= 0.0
        && point.y >= 0.0
        && point.x <= bounds.width as f32
        && point.y <= bounds.height as f32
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
    settings: &UniversalEspSettings,
    cursor: Option<Vec2>,
) {
    let start = match settings.tracer_origin {
        UniversalTracerOrigin::Top => Vec2 {
            x: bounds.width as f32 * 0.5,
            y: 0.0,
        },
        UniversalTracerOrigin::Center => screen_center(bounds),
        UniversalTracerOrigin::Mouse => cursor.unwrap_or_else(|| screen_center(bounds)),
        UniversalTracerOrigin::Bottom => Vec2 {
            x: bounds.width as f32 * 0.5,
            y: bounds.height as f32,
        },
        UniversalTracerOrigin::Custom => Vec2 {
            x: bounds.width as f32 * settings.origin_x,
            y: bounds.height as f32 * settings.origin_y,
        },
    };
    let end = Vec2 {
        x: top.x,
        y: bottom.y,
    };
    let color = parse_color(&settings.tracer_color);
    if settings.tracer_bezier {
        commands.push(DrawCommand::Polyline {
            points: bezier_points(start, end, settings.tracer_tension),
            color,
            thickness: settings.tracer_thickness,
        });
    } else {
        commands.push(DrawCommand::Line {
            start,
            end,
            color,
            thickness: settings.tracer_thickness,
        });
    }
}

#[path = "drawing_helpers.rs"]
mod drawing_helpers;
pub(super) use drawing_helpers::*;
