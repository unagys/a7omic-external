use std::fmt::Write;

use crate::games::esp::point_on_screen;
use crate::process::WindowBounds;
use crate::services::world::{WorldEntityKind, WorldEntitySnapshot, WorldSnapshot};
use crate::settings::ViolenceDistrictVisualSettings;
use crate::shared::frame::DrawCommand;
use crate::shared::render::{parse_color, push_text_with_outline, with_alpha};
use crate::shared::shared_math::{Mat4, world_to_screen};

use super::alerts::snapshot_is_fresh;

pub(super) fn build_commands(
    world: &WorldSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &ViolenceDistrictVisualSettings,
    now_ms: u64,
) -> Vec<DrawCommand> {
    if !snapshot_is_fresh(world, now_ms) {
        return Vec::new();
    }

    let mut commands = Vec::new();
    for entity in world.entities.iter() {
        let Some((label, color)) = style(entity.kind, settings) else {
            continue;
        };
        if !entity_is_valid(entity) {
            continue;
        }
        let Some(position) = world_to_screen(
            entity.position,
            matrix,
            bounds.width as f32,
            bounds.height as f32,
        ) else {
            continue;
        };
        if !point_on_screen(position, bounds) {
            continue;
        }

        let mut text = label.to_string();
        if settings.world_distance {
            let _ = write!(text, " · {:.0} studs", entity.distance);
        }
        if settings.generator_progress
            && entity.kind == WorldEntityKind::Generator
            && let Some(progress) = entity
                .generator_progress
                .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
        {
            let _ = write!(text, " · {:.0}%", progress * 100.0);
        }
        push_text_with_outline(
            &mut commands,
            position,
            text,
            with_alpha(parse_color(color), opacity(settings.esp_opacity)),
            true,
            settings.text_size,
            settings.text_outline,
        );
    }
    commands
}

fn style(
    kind: WorldEntityKind,
    settings: &ViolenceDistrictVisualSettings,
) -> Option<(&'static str, &str)> {
    match kind {
        WorldEntityKind::Generator if settings.generators => {
            Some(("Generator", &settings.generator_color))
        }
        WorldEntityKind::Pallet if settings.pallets => Some(("Pallet", &settings.pallet_color)),
        WorldEntityKind::Window if settings.windows => Some(("Window", &settings.window_color)),
        WorldEntityKind::ExitGate if settings.exit_gates => {
            Some(("Exit Gate", &settings.exit_gate_color))
        }
        WorldEntityKind::Hook if settings.hooks => Some(("Hook", &settings.hook_color)),
        WorldEntityKind::Hatch if settings.hatch => Some(("Hatch", &settings.hatch_color)),
        _ => None,
    }
}

fn entity_is_valid(entity: &WorldEntitySnapshot) -> bool {
    entity.key.address != 0
        && entity.key.generation != 0
        && entity.position.x.is_finite()
        && entity.position.y.is_finite()
        && entity.position.z.is_finite()
        && entity.distance.is_finite()
        && entity.distance >= 0.0
}

fn opacity(value: f32) -> u8 {
    (value.clamp(0.0, 100.0) * 2.55).round() as u8
}
