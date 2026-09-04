use super::*;

pub(super) fn generator_color(mut color: [u8; 4]) -> [u8; 4] {
    for channel in &mut color[..3] {
        *channel = (f32::from(*channel) * 0.32 + 68.0).round() as u8;
    }
    color
}

pub(super) fn draw_generator_label(
    commands: &mut Vec<DrawCommand>,
    minimum: Vec2,
    maximum: Vec2,
    entity: &WorldEntitySnapshot,
    settings: &ViolenceDistrictVisualSettings,
    color: [u8; 4],
) {
    let progress = settings.generator_progress.then(|| {
        entity
            .generator_progress
            .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
    });
    let progress = progress.flatten();
    let anchor = Vec2 {
        x: (minimum.x + maximum.x) * 0.5,
        y: minimum.y,
    };
    let label_size = (settings.text_size * 0.875).clamp(10.0, 16.0);
    let progress_size = label_size * 1.3;
    let chevron_y = anchor.y - 12.0;
    let label_y = chevron_y - label_size * 1.2 - 5.0;

    push_text_with_outline(
        commands,
        Vec2 {
            x: anchor.x,
            y: label_y,
        },
        "Generator".to_string(),
        color,
        true,
        label_size,
        settings.text_outline,
    );
    if let Some(progress) = progress {
        let projected_height = (maximum.y - minimum.y).abs();
        let projected_width = (maximum.x - minimum.x).abs();
        let rail_height = (projected_height * 0.62).clamp(8.0, 96.0);
        let rail_width = (rail_height * 0.075).clamp(2.0, 6.0);
        let rail_left = maximum.x + (projected_width * 0.08).clamp(8.0, 18.0);
        let rail_top = (minimum.y + maximum.y - rail_height) * 0.5;
        let rail_bottom = rail_top + rail_height;
        let fill_top = rail_bottom - rail_height * progress;

        push_text_with_outline(
            commands,
            Vec2 {
                x: rail_left + rail_width * 0.5,
                y: rail_top - progress_size * 0.7,
            },
            format!("{:.0}%", progress * 100.0),
            color,
            true,
            progress_size,
            settings.text_outline,
        );
        commands.push(DrawCommand::FilledRoundedRect {
            min: Vec2 {
                x: rail_left,
                y: rail_top,
            },
            max: Vec2 {
                x: rail_left + rail_width,
                y: rail_bottom,
            },
            radius: rail_width * 0.35,
            color: [7, 11, 16, (f32::from(color[3]) * 0.58).round() as u8],
        });
        if fill_top < rail_bottom {
            commands.push(DrawCommand::FilledRoundedRect {
                min: Vec2 {
                    x: rail_left,
                    y: fill_top,
                },
                max: Vec2 {
                    x: rail_left + rail_width,
                    y: rail_bottom,
                },
                radius: rail_width * 0.35,
                color,
            });
        }
        commands.push(DrawCommand::Rect {
            min: Vec2 {
                x: rail_left,
                y: rail_top,
            },
            max: Vec2 {
                x: rail_left + rail_width,
                y: rail_bottom,
            },
            color,
            thickness: 1.0,
        });
    }
    let color = generator_color(color);

    commands.extend([
        DrawCommand::Line {
            start: Vec2 {
                x: anchor.x - 5.0,
                y: chevron_y,
            },
            end: Vec2 {
                x: anchor.x,
                y: chevron_y + 4.0,
            },
            color,
            thickness: 1.5,
        },
        DrawCommand::Line {
            start: Vec2 {
                x: anchor.x,
                y: chevron_y + 4.0,
            },
            end: Vec2 {
                x: anchor.x + 5.0,
                y: chevron_y,
            },
            color,
            thickness: 1.5,
        },
    ]);
}

pub(super) fn draw_pallet_label(
    commands: &mut Vec<DrawCommand>,
    anchor: Vec2,
    entity: &WorldEntitySnapshot,
    settings: &ViolenceDistrictVisualSettings,
    color: [u8; 4],
) {
    if !settings.world_distance {
        return;
    }
    push_text_with_outline(
        commands,
        Vec2 {
            x: anchor.x,
            y: anchor.y - 8.0,
        },
        format!("{:.0}m", entity.distance * 0.28),
        color,
        true,
        settings.text_size,
        settings.text_outline,
    );
}

pub(super) fn draw_hook_marker(
    commands: &mut Vec<DrawCommand>,
    anchor: Vec2,
    entity: &WorldEntitySnapshot,
    settings: &ViolenceDistrictVisualSettings,
    color: [u8; 4],
) {
    let center = Vec2 {
        x: anchor.x,
        y: anchor.y - 46.0,
    };
    let icon = icons::hook(center, 11.5);

    commands.push(DrawCommand::Circle {
        center,
        radius: 11.0,
        color,
        thickness: 1.7,
    });
    commands.push(DrawCommand::FilledMesh {
        points: icon.points,
        indices: icon.indices,
        color: [245, 245, 248, color[3]],
    });
    commands.push(DrawCommand::Polygon {
        points: vec![
            Vec2 {
                x: center.x - 6.5,
                y: center.y + 8.5,
            },
            Vec2 {
                x: center.x + 6.5,
                y: center.y + 8.5,
            },
            Vec2 {
                x: center.x,
                y: center.y + 18.0,
            },
        ],
        color,
        filled: true,
        thickness: 1.0,
    });
    if settings.world_distance {
        push_text_with_outline(
            commands,
            Vec2 {
                x: center.x,
                y: center.y + 32.0,
            },
            format!("{:.0}m", entity.distance * 0.28),
            [218, 218, 224, color[3]],
            true,
            settings.text_size.clamp(12.0, 14.0),
            settings.text_outline,
        );
    }
}
