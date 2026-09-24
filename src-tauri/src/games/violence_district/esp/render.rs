use crate::games::violence_district::types::{ObjectKind, ObjectSnapshot};
use crate::offsets;
use crate::process::{TargetProcess, WindowBounds};
use crate::settings::ViolenceDistrictObjectEspSettings;
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::math::{Mat4, Vec2, Vec3, world_to_screen};

/**BEGIN object frame */
pub(crate) fn build_object_frame(
    process: &TargetProcess,
    render_engine: usize,
    objects: &[ObjectSnapshot],
    local_position: Vec3,
    settings: &ViolenceDistrictObjectEspSettings,
    bounds: WindowBounds,
) -> Result<RenderFrame, String> {
    let mut frame = RenderFrame {
        width: bounds.width,
        height: bounds.height,
        commands: Vec::new(),
        exact_scene: None,
    };

    if !settings.enabled {
        return Ok(frame);
    }

    // read the camera matrix once for the whole frame.
    let matrix: Mat4 = process
        .read(render_engine + offsets::visual_engine::view_matrix())
        .map_err(|error| error.to_string())?;

    // keep the nearest hook address so it can be highlighted later.
    let closest_hook = objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Hook)
        .min_by(|left, right| {
            left.position
                .distance(local_position)
                .total_cmp(&right.position.distance(local_position))
        })
        .map(|object| object.address);

    for object in objects {
        if !kind_enabled(settings, object.kind) {
            continue;
        }

        let distance = object.position.distance(local_position);

        // reject invalid, distant, or off-screen objects before drawing.
        if !distance.is_finite() || distance > settings.max_distance {
            continue;
        }

        let screen = world_to_screen(
            object.position,
            matrix,
            bounds.width as f32,
            bounds.height as f32,
        );
        let on_screen = screen.is_some_and(|screen| {
            screen.x >= 0.0
                && screen.y >= 0.0
                && screen.x <= bounds.width as f32
                && screen.y <= bounds.height as f32
        });
        if !on_screen {
            if settings.offscreen_arrows
                && let Some((tip, direction)) = offscreen_point(object.position, matrix, bounds)
            {
                draw_arrow(
                    &mut frame,
                    tip,
                    direction,
                    kind_color(settings, object.kind),
                    true,
                );
            }
            continue;
        }
        let screen = screen.unwrap_or_default();

        // mark the nearest hook only when that setting is enabled.
        let prefix = if settings.closest_hook && closest_hook == Some(object.address) {
            "CLOSEST "
        } else {
            ""
        };

        let distance_text = if settings.show_distance {
            format!(" [{distance:.0}m]")
        } else {
            String::new()
        };

        frame.commands.push(DrawCommand::TextLine {
            position: Vec2 {
                x: screen.x,
                y: screen.y,
            },
            segments: vec![TextSegment {
                text: format!("{prefix}{}{distance_text}", kind_label(object.kind)),
                color: kind_color(settings, object.kind),
            }],
            size: 13.0,
            font: TextFont::InterMedium,
            centered: true,
        });
        if settings.velocity_arrows {
            draw_velocity_arrow(&mut frame, object, matrix, bounds, settings);
        }
    }

    Ok(frame)
}

fn draw_velocity_arrow(
    frame: &mut RenderFrame,
    object: &ObjectSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &ViolenceDistrictObjectEspSettings,
) {
    let speed = (object.velocity.x * object.velocity.x
        + object.velocity.y * object.velocity.y
        + object.velocity.z * object.velocity.z)
        .sqrt();
    if !speed.is_finite() || speed < 0.05 {
        return;
    }
    let scale = (12.0 / speed).min(0.2);
    let future = Vec3 {
        x: object.position.x + object.velocity.x * scale,
        y: object.position.y + object.velocity.y * scale,
        z: object.position.z + object.velocity.z * scale,
    };
    let Some(start) = world_to_screen(
        object.position,
        matrix,
        bounds.width as f32,
        bounds.height as f32,
    ) else {
        return;
    };
    let Some(end) = world_to_screen(future, matrix, bounds.width as f32, bounds.height as f32)
    else {
        return;
    };
    let Some(direction) = normalize_2d(Vec2 {
        x: end.x - start.x,
        y: end.y - start.y,
    }) else {
        return;
    };
    let color = kind_color(settings, object.kind);
    frame.commands.push(DrawCommand::Line {
        start,
        end,
        color,
        thickness: 1.5,
    });
    draw_arrow(frame, end, direction, color, false);
}

fn offscreen_point(position: Vec3, matrix: Mat4, bounds: WindowBounds) -> Option<(Vec2, Vec2)> {
    let clip_x = position.x * matrix.data[0]
        + position.y * matrix.data[1]
        + position.z * matrix.data[2]
        + matrix.data[3];
    let clip_y = position.x * matrix.data[4]
        + position.y * matrix.data[5]
        + position.z * matrix.data[6]
        + matrix.data[7];
    let clip_w = position.x * matrix.data[12]
        + position.y * matrix.data[13]
        + position.z * matrix.data[14]
        + matrix.data[15];
    let sign = if clip_w < 0.0 { -1.0 } else { 1.0 };
    let direction = normalize_2d(Vec2 {
        x: clip_x * sign,
        y: -clip_y * sign,
    })?;
    let center = Vec2 {
        x: bounds.width as f32 * 0.5,
        y: bounds.height as f32 * 0.5,
    };
    let inset = 24.0;
    let scale_x = (center.x - inset).max(1.0) / direction.x.abs().max(0.000_1);
    let scale_y = (center.y - inset).max(1.0) / direction.y.abs().max(0.000_1);
    let scale = scale_x.min(scale_y);
    Some((
        Vec2 {
            x: center.x + direction.x * scale,
            y: center.y + direction.y * scale,
        },
        direction,
    ))
}

fn draw_arrow(frame: &mut RenderFrame, tip: Vec2, direction: Vec2, color: [u8; 4], filled: bool) {
    let base = Vec2 {
        x: tip.x - direction.x * 12.0,
        y: tip.y - direction.y * 12.0,
    };
    let perpendicular = Vec2 {
        x: -direction.y * 5.0,
        y: direction.x * 5.0,
    };
    frame.commands.push(DrawCommand::Polygon {
        points: vec![
            tip,
            Vec2 {
                x: base.x + perpendicular.x,
                y: base.y + perpendicular.y,
            },
            Vec2 {
                x: base.x - perpendicular.x,
                y: base.y - perpendicular.y,
            },
        ],
        color,
        filled,
        thickness: 1.5,
    });
}

fn normalize_2d(value: Vec2) -> Option<Vec2> {
    let length = (value.x * value.x + value.y * value.y).sqrt();
    if !length.is_finite() || length <= 0.000_1 {
        return None;
    }
    Some(Vec2 {
        x: value.x / length,
        y: value.y / length,
    })
}

fn kind_enabled(settings: &ViolenceDistrictObjectEspSettings, kind: ObjectKind) -> bool {
    match kind {
        ObjectKind::Generator => settings.generators,
        ObjectKind::Gate => settings.gates,
        ObjectKind::Hook => settings.hooks,
        ObjectKind::Pallet => settings.pallets,
        ObjectKind::Window => settings.windows,
    }
}

fn kind_label(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Generator => "GENERATOR",
        ObjectKind::Gate => "GATE",
        ObjectKind::Hook => "HOOK",
        ObjectKind::Pallet => "PALLET",
        ObjectKind::Window => "WINDOW",
    }
}

fn kind_color(settings: &ViolenceDistrictObjectEspSettings, kind: ObjectKind) -> [u8; 4] {
    let value = match kind {
        ObjectKind::Generator => &settings.generator_color,
        ObjectKind::Gate => &settings.gate_color,
        ObjectKind::Hook => &settings.hook_color,
        ObjectKind::Pallet => &settings.pallet_color,
        ObjectKind::Window => &settings.window_color,
    };
    parse_color(value)
}

fn parse_color(value: &str) -> [u8; 4] {
    // accept #rrggbb and keep invalid settings visible in white.
    if value.len() != 7 || !value.starts_with('#') {
        return [255, 255, 255, 255];
    }

    let red = u8::from_str_radix(&value[1..3], 16);
    let green = u8::from_str_radix(&value[3..5], 16);
    let blue = u8::from_str_radix(&value[5..7], 16);

    match (red, green, blue) {
        (Ok(red), Ok(green), Ok(blue)) => [red, green, blue, 255],
        _ => [255, 255, 255, 255],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matrix() -> Mat4 {
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.1;
        matrix.data[5] = 0.1;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        matrix
    }

    fn object(position: Vec3, velocity: Vec3) -> ObjectSnapshot {
        ObjectSnapshot {
            address: 1,
            motion_address: 2,
            name: "Generator".to_string(),
            kind: ObjectKind::Generator,
            position,
            velocity,
            motion_generation: 1,
            updated_at_ms: 1,
        }
    }

    #[test]
    fn offscreen_objects_get_an_edge_arrow() {
        let bounds = WindowBounds {
            width: 800,
            height: 600,
            ..Default::default()
        };
        let (tip, direction) = offscreen_point(
            Vec3 {
                x: 20.0,
                ..Default::default()
            },
            matrix(),
            bounds,
        )
        .unwrap();
        let mut frame = RenderFrame::default();
        draw_arrow(&mut frame, tip, direction, [255; 4], true);

        assert!(tip.x > 700.0);
        assert!(matches!(
            frame.commands[0],
            DrawCommand::Polygon { filled: true, .. }
        ));
    }

    #[test]
    fn stamped_object_velocity_draws_a_direction_arrow() {
        let bounds = WindowBounds {
            width: 800,
            height: 600,
            ..Default::default()
        };
        let settings = ViolenceDistrictObjectEspSettings {
            velocity_arrows: true,
            ..Default::default()
        };
        let mut frame = RenderFrame::default();
        draw_velocity_arrow(
            &mut frame,
            &object(
                Vec3::default(),
                Vec3 {
                    x: 10.0,
                    ..Default::default()
                },
            ),
            matrix(),
            bounds,
            &settings,
        );

        assert!(matches!(frame.commands[0], DrawCommand::Line { .. }));
        assert!(matches!(
            frame.commands[1],
            DrawCommand::Polygon { filled: false, .. }
        ));
    }
}
