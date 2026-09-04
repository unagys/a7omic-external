use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LabelBounds {
    pub min: Vec2,
    pub max: Vec2,
}

impl LabelBounds {
    pub(super) fn from_center(center: Vec2, width: f32, height: f32) -> Option<Self> {

        if !center.x.is_finite()
            || !center.y.is_finite()
            || !width.is_finite()
            || !height.is_finite()
            || width <= 0.0
            || height <= 0.0
        {
            return None;
        }
        let half_width = width * 0.5;
        let half_height = height * 0.5;
        Some(Self {
            min: Vec2 {
                x: center.x - half_width,
                y: center.y - half_height,
            },
            max: Vec2 {
                x: center.x + half_width,
                y: center.y + half_height,
            },
        })
    }

    pub(super) fn overlaps(self, other: Self, padding: f32) -> bool {

        self.min.x - padding < other.max.x
            && self.max.x + padding > other.min.x
            && self.min.y - padding < other.max.y
            && self.max.y + padding > other.min.y
    }
}

pub(super) fn text_width(text: &str, size: f32) -> f32 {

    text.chars()
        .map(|character| match character {
            'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.28,
            'm' | 'w' | 'M' | 'W' | '@' => 0.86,
            ' ' => 0.32,
            character if character.is_ascii_uppercase() => 0.66,
            _ => 0.56,
        })
        .sum::<f32>()
        * size
}

pub(super) fn text_label_bounds(
    position: Vec2,
    text: &str,
    size: f32,
    centered: bool,
) -> Option<LabelBounds> {

    let width = text_width(text, size) + 4.0;
    let height = size + 4.0;
    let center = Vec2 {
        x: position.x + if centered { 0.0 } else { width * 0.5 },
        y: position.y - height * 0.5,
    };
    LabelBounds::from_center(center, width, height)
}

pub(super) fn generator_label_bounds(
    minimum: Vec2,
    maximum: Vec2,
    entity: &WorldEntitySnapshot,
    settings: &ViolenceDistrictVisualSettings,
) -> Option<LabelBounds> {

    let anchor = Vec2 {
        x: (minimum.x + maximum.x) * 0.5,
        y: minimum.y,
    };
    let label_size = (settings.text_size * 0.875).clamp(10.0, 16.0);
    let progress_size = label_size * 1.3;
    let chevron_y = anchor.y - 12.0;
    let label_y = chevron_y - label_size * 1.2 - 5.0;
    let mut bounds = text_label_bounds(
        Vec2 {
            x: anchor.x,
            y: label_y,
        },
        "Generator",
        label_size,
        true,
    )?;
    bounds.min.y = bounds.min.y.min(chevron_y - 2.0);
    bounds.max.y = bounds.max.y.max(chevron_y + 6.0);

    let progress = settings.generator_progress.then(|| {
        entity
            .generator_progress
            .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
    });
    if let Some(Some(progress)) = progress {
        let projected_height = (maximum.y - minimum.y).abs();
        let projected_width = (maximum.x - minimum.x).abs();
        let rail_height = (projected_height * 0.62).clamp(8.0, 96.0);
        let rail_width = (rail_height * 0.075).clamp(2.0, 6.0);
        let rail_left = maximum.x + (projected_width * 0.08).clamp(8.0, 18.0);
        let rail_top = (minimum.y + maximum.y - rail_height) * 0.5;
        let rail_bottom = rail_top + rail_height;
        let progress_label = format!("{:.0}%", progress * 100.0);
        let progress_position = Vec2 {
            x: rail_left + rail_width * 0.5,
            y: rail_top - progress_size * 0.7,
        };
        let progress_bounds = text_label_bounds(progress_position, &progress_label, progress_size, true)?;

        bounds.min.x = bounds.min.x.min(rail_left - 2.0).min(progress_bounds.min.x);
        bounds.max.x = bounds.max.x.max(rail_left + rail_width + 2.0).max(progress_bounds.max.x);
        bounds.min.y = bounds.min.y.min(rail_top - 2.0).min(progress_bounds.min.y);
        bounds.max.y = bounds.max.y.max(rail_bottom + 2.0).max(progress_bounds.max.y);
    }
    Some(bounds)
}

pub(super) fn pallet_label_bounds(
    anchor: Vec2,
    entity: &WorldEntitySnapshot,
    settings: &ViolenceDistrictVisualSettings,
) -> Option<LabelBounds> {

    settings.world_distance.then(|| {
        let text = format!("{:.0}m", entity.distance * 0.28);
        text_label_bounds(
            Vec2 {
                x: anchor.x,
                y: anchor.y - 8.0,
            },
            &text,
            settings.text_size,
            true,
        )
    })?
}

pub(super) fn hook_marker_bounds(
    anchor: Vec2,
    entity: &WorldEntitySnapshot,
    settings: &ViolenceDistrictVisualSettings,
) -> Option<LabelBounds> {

    let center = Vec2 {
        x: anchor.x,
        y: anchor.y - 46.0,
    };
    let distance_size = settings.text_size.clamp(12.0, 14.0);
    let distance = format!("{:.0}m", entity.distance * 0.28);
    let distance_bounds = settings.world_distance
        .then(|| {
            text_label_bounds(
                Vec2 {
                    x: center.x,
                    y: center.y + 32.0,
                },
                &distance,
                distance_size,
                true,
            )
        })
        .flatten();
    let mut bounds = LabelBounds::from_center(center, 26.0, 26.0)?;
    bounds.min.y = bounds.min.y.min(center.y + 8.5);
    bounds.max.y = bounds.max.y.max(center.y + 18.0);
    if let Some(distance_bounds) = distance_bounds {
        bounds.min.x = bounds.min.x.min(distance_bounds.min.x);
        bounds.max.x = bounds.max.x.max(distance_bounds.max.x);
        bounds.min.y = bounds.min.y.min(distance_bounds.min.y);
        bounds.max.y = bounds.max.y.max(distance_bounds.max.y);
    }
    Some(bounds)
}

pub(super) fn window_label_bounds(
    entity: &WorldEntitySnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<LabelBounds> {

    let part = entity.geometry.first()?;
    let points = window_points(part, matrix, bounds)?;
    let minimum = Vec2 {
        x: points.iter().map(|point| point.x).fold(f32::INFINITY, f32::min),
        y: points.iter().map(|point| point.y).fold(f32::INFINITY, f32::min),
    };
    let maximum = Vec2 {
        x: points
            .iter()
            .map(|point| point.x)
            .fold(f32::NEG_INFINITY, f32::max),
        y: points
            .iter()
            .map(|point| point.y)
            .fold(f32::NEG_INFINITY, f32::max),
    };
    let width = maximum.x - minimum.x;
    let height = maximum.y - minimum.y;
    if !width.is_finite() || !height.is_finite() || width < 10.0 || height < 18.0 {
        return None;
    }
    let center_x = (minimum.x + maximum.x) * 0.5;
    let half_head = (width * 0.15).min(height * 0.095);
    let core = width.min(height).mul_add(0.012, 0.0).clamp(1.35, 3.2);
    let stroke = core * 2.4 + 2.0;
    let arrow_min = Vec2 {
        x: center_x - half_head - stroke,
        y: minimum.y + height * 0.55 - stroke,
    };
    let arrow_max = Vec2 {
        x: center_x + half_head + stroke,
        y: minimum.y + height * 0.92 + stroke,
    };
    Some(LabelBounds {
        min: arrow_min,
        max: arrow_max,
    })
}

fn window_points(
    part: &WorldPartGeometry,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<[Vec2; 4]> {

    let sizes = [part.size.x, part.size.y, part.size.z];
    let axes = [
        Vec3 {
            x: part.rotation.data[0],
            y: part.rotation.data[3],
            z: part.rotation.data[6],
        },
        Vec3 {
            x: part.rotation.data[1],
            y: part.rotation.data[4],
            z: part.rotation.data[7],
        },
        Vec3 {
            x: part.rotation.data[2],
            y: part.rotation.data[5],
            z: part.rotation.data[8],
        },
    ];
    let normal = sizes
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.total_cmp(right))?
        .0;
    let mut plane = (0..3).filter(|axis| *axis != normal);
    let first = plane.next()?;
    let second = plane.next()?;
    let world_points =
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(first_sign, second_sign)| {
            Vec3 {
                x: part.position.x
                    + axes[first].x * sizes[first] * first_sign
                    + axes[second].x * sizes[second] * second_sign,
                y: part.position.y
                    + axes[first].y * sizes[first] * first_sign
                    + axes[second].y * sizes[second] * second_sign,
                z: part.position.z
                    + axes[first].z * sizes[first] * first_sign
                    + axes[second].z * sizes[second] * second_sign,
            }
        });
    let projected = world_points.map(|point| {
        world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32)
    });
    Some([
        projected[0]?,
        projected[1]?,
        projected[2]?,
        projected[3]?,
    ])
}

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
