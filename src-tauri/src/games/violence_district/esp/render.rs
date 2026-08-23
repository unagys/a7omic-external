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
    };

    if !settings.enabled {
        return Ok(frame);
    }

    // read the camera matrix once for the whole frame.
    let matrix: Mat4 = process
        .read(render_engine + offsets::visual_engine::VIEW_MATRIX)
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

        let Some(screen) = world_to_screen(
            object.position,
            matrix,
            bounds.width as f32,
            bounds.height as f32,
        ) else {
            continue;
        };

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
    }

    Ok(frame)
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
