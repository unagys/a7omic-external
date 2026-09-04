use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::{Arc, OnceLock};

use super::__visibility::{distance_opacity, fade_commands};
use crate::games::esp::point_on_screen;
use crate::process::WindowBounds;
use crate::services::world::{
    PalletState, WorldEntityKind, WorldEntitySnapshot, WorldPartGeometry, WorldSnapshot,
};
use crate::settings::ViolenceDistrictVisualSettings;
use crate::shared::frame::{DrawCommand, WorldMeshBatch, WorldMeshInstance, WorldScene};
use crate::shared::render::{icons, parse_color, push_text_with_outline, with_alpha};
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};

#[path = "__world_labels.rs"]
mod labels;
#[path = "__world_projection.rs"]
mod projection;
#[path = "__world_window.rs"]
mod window;
#[path = "__window_mesh.rs"]
mod window_mesh;

use labels::{
    draw_generator_label, draw_hook_marker, draw_pallet_label, generator_color,
    generator_label_bounds, hook_marker_bounds, pallet_label_bounds, text_label_bounds,
    window_label_bounds, LabelBounds,
};
use projection::{
    entity_exact_ready, geometry_bounds, mesh_model, part_intersects_view, visibility_signature,
};
use window::{draw_window, window_model};
use window_mesh::window_frame_mesh;

const __GEOMETRY_VIEWPORT_MARGIN: f32 = 160.0;
const __WORLD_VIEW_MARGIN: f32 = 0.08;
const __WINDOW_FRAME_BATCH_KEY: u64 = 0x5749_4E44_4F57_3344;
const __MAX_WORLD_LABELS: usize = 6;
const __WORLD_LABEL_PADDING: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
struct WorldLabelCandidate {
    entity_index: usize,
    kind: WorldEntityKind,
    distance: f32,
    address: usize,
    generation: u64,
    bounds: LabelBounds,
}

fn snapshot_is_visible(world: &WorldSnapshot, now_ms: u64) -> bool {
    world.fresh(now_ms)
}

pub(super) fn occlusion_ignored_parts(world: &WorldSnapshot) -> Arc<[usize]> {
    let mut ignored = Vec::new();

    for entity in world.entities.iter() {
        if entity.occlusion_parts.is_empty() {
            ignored.extend(entity.geometry.iter().map(|part| part.address));
        } else {
            ignored.extend(entity.occlusion_parts.iter().copied());
        }
    }

    ignored.retain(|address| *address != 0);
    ignored.sort_unstable();
    ignored.dedup();
    Arc::from(ignored)
}

pub(super) fn build_commands(
    world: &WorldSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &ViolenceDistrictVisualSettings,
    now_ms: u64,
) -> Vec<DrawCommand> {
    if !snapshot_is_visible(world, now_ms) {
        return Vec::new();
    }

    let accepted_labels = select_world_labels(world, matrix, bounds, settings);
    let mut commands = Vec::new();
    for (entity_index, entity) in world.entities.iter().enumerate() {
        if !accepted_labels[entity_index] {
            continue;
        }
        let Some((label, color)) = style(entity, settings) else {
            continue;
        };
        if !entity_is_valid(entity) {
            continue;
        }
        let fade = distance_opacity(
            entity.distance,
            settings.distance_culling,
            settings.fade_by_distance,
        );
        if fade <= 0.0 {
            continue;
        }
        let start = commands.len();
        let color = with_alpha(parse_color(color), opacity(settings.esp_opacity));

        if matches!(
            entity.kind,
            WorldEntityKind::Generator
                | WorldEntityKind::Pallet
                | WorldEntityKind::Window
                | WorldEntityKind::Hook
        ) {
            let Some(center) = world_to_screen(
                entity.position,
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            ) else {
                continue;
            };
            if center.x < -__GEOMETRY_VIEWPORT_MARGIN
                || center.x > bounds.width as f32 + __GEOMETRY_VIEWPORT_MARGIN
                || center.y < -__GEOMETRY_VIEWPORT_MARGIN
                || center.y > bounds.height as f32 + __GEOMETRY_VIEWPORT_MARGIN
            {
                continue;
            }
            if entity.kind == WorldEntityKind::Window {
                draw_window(&mut commands, entity, matrix, bounds, color);
                fade_commands(&mut commands[start..], fade);
                continue;
            }
            let Some((minimum, maximum)) = geometry_bounds(&entity.geometry, matrix, bounds) else {
                continue;
            };
            match entity.kind {
                WorldEntityKind::Generator => {
                    draw_generator_label(&mut commands, minimum, maximum, entity, settings, color)
                }
                WorldEntityKind::Pallet => draw_pallet_label(
                    &mut commands,
                    Vec2 {
                        x: (minimum.x + maximum.x) * 0.5,
                        y: minimum.y,
                    },
                    entity,
                    settings,
                    color,
                ),
                WorldEntityKind::Hook => draw_hook_marker(
                    &mut commands,
                    Vec2 {
                        x: (minimum.x + maximum.x) * 0.5,
                        y: minimum.y,
                    },
                    entity,
                    settings,
                    color,
                ),
                _ => {}
            }
            fade_commands(&mut commands[start..], fade);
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
        push_text_with_outline(
            &mut commands,
            position,
            text,
            color,
            true,
            settings.text_size,
            settings.text_outline,
        );
        fade_commands(&mut commands[start..], fade);
    }
    commands
}

fn select_world_labels(
    world: &WorldSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &ViolenceDistrictVisualSettings,
) -> Vec<bool> {

    let mut candidates = Vec::new();
    for (entity_index, entity) in world.entities.iter().enumerate() {
        let Some((label, _)) = style(entity, settings) else {
            continue;
        };
        if !entity_is_valid(entity) {
            continue;
        }
        let fade = distance_opacity(
            entity.distance,
            settings.distance_culling,
            settings.fade_by_distance,
        );
        if fade <= 0.0 {
            continue;
        }

        let label_bounds = if matches!(
            entity.kind,
            WorldEntityKind::Generator
                | WorldEntityKind::Pallet
                | WorldEntityKind::Window
                | WorldEntityKind::Hook
        ) {
            let Some(center) = world_to_screen(
                entity.position,
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            ) else {
                continue;
            };
            if center.x < -__GEOMETRY_VIEWPORT_MARGIN
                || center.x > bounds.width as f32 + __GEOMETRY_VIEWPORT_MARGIN
                || center.y < -__GEOMETRY_VIEWPORT_MARGIN
                || center.y > bounds.height as f32 + __GEOMETRY_VIEWPORT_MARGIN
            {
                continue;
            }
            match entity.kind {
                WorldEntityKind::Window => window_label_bounds(entity, matrix, bounds),
                _ => {
                    let Some((minimum, maximum)) = geometry_bounds(&entity.geometry, matrix, bounds)
                    else {
                        continue;
                    };
                    match entity.kind {
                        WorldEntityKind::Generator => {
                            generator_label_bounds(minimum, maximum, entity, settings)
                        }
                        WorldEntityKind::Pallet => pallet_label_bounds(
                            Vec2 {
                                x: (minimum.x + maximum.x) * 0.5,
                                y: minimum.y,
                            },
                            entity,
                            settings,
                        ),
                        WorldEntityKind::Hook => hook_marker_bounds(
                            Vec2 {
                                x: (minimum.x + maximum.x) * 0.5,
                                y: minimum.y,
                            },
                            entity,
                            settings,
                        ),
                        _ => None,
                    }
                }
            }
        } else {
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
            text_label_bounds(position, &text, settings.text_size, true)
        };

        let Some(label_bounds) = label_bounds else {
            continue;
        };
        candidates.push(WorldLabelCandidate {
            entity_index,
            kind: entity.kind,
            distance: entity.distance,
            address: entity.key.address,
            generation: entity.key.generation,
            bounds: label_bounds,
        });
    }

    candidates.sort_unstable_by(|left, right| {
        world_label_priority(left.kind)
            .cmp(&world_label_priority(right.kind))
            .then_with(|| left.distance.total_cmp(&right.distance))
            .then_with(|| left.address.cmp(&right.address))
            .then_with(|| left.generation.cmp(&right.generation))
    });

    let mut accepted = vec![false; world.entities.len()];
    let mut occupied = Vec::with_capacity(__MAX_WORLD_LABELS);
    for candidate in candidates {
        if occupied.len() >= __MAX_WORLD_LABELS
            || occupied.iter().any(|bounds: &LabelBounds| {
                bounds.overlaps(candidate.bounds, __WORLD_LABEL_PADDING)
            })
        {
            continue;
        }
        accepted[candidate.entity_index] = true;
        occupied.push(candidate.bounds);
    }
    accepted
}

fn world_label_priority(kind: WorldEntityKind) -> u8 {

    match kind {
        WorldEntityKind::Generator => 0,
        WorldEntityKind::ExitGate => 1,
        WorldEntityKind::Hook => 2,
        WorldEntityKind::Pallet => 3,
        WorldEntityKind::Hatch => 4,
        WorldEntityKind::Window => 5,
    }
}

struct BatchBuilder {
    vertices: Arc<[crate::shared::frame::MeshVertex]>,
    indices: Arc<[u32]>,
    instances: Vec<WorldMeshInstance>,
}

#[derive(Default)]
pub(super) struct SceneCache {
    sequence: u64,
    generation: u64,
    visibility: Option<u64>,
    settings: Option<ViolenceDistrictVisualSettings>,
    batches: Arc<[WorldMeshBatch]>,
}

pub(super) fn build_scene(
    cache: &mut SceneCache,
    world: &WorldSnapshot,
    matrix: Mat4,
    depth_meshes: Arc<[crate::shared::frame::DepthMesh]>,
    settings: &ViolenceDistrictVisualSettings,
    now_ms: u64,
) -> Option<WorldScene> {
    if !snapshot_is_visible(world, now_ms) {
        return None;
    }
    let visibility = visibility_signature(world, matrix, settings);

    if cache.sequence == world.sequence
        && cache.visibility == Some(visibility)
        && cache.settings.as_ref() == Some(settings)
    {
        return (!cache.batches.is_empty()).then(|| WorldScene {
            generation: cache.generation,
            view_projection: matrix,
            depth_meshes,
            batches: Arc::clone(&cache.batches),
        });
    }
    let mut batches = BTreeMap::<u64, BatchBuilder>::new();

    for entity in world.entities.iter() {
        if !entity_is_valid(entity) {
            continue;
        }
        let Some((_, color)) = style(entity, settings) else {
            continue;
        };
        let fade = distance_opacity(
            entity.distance,
            settings.distance_culling,
            settings.fade_by_distance,
        );
        if fade <= 0.0 {
            continue;
        }
        let outline_color = with_alpha(
            parse_color(color),
            (f32::from(opacity(settings.esp_opacity)) * fade).round() as u8,
        );

        if entity.kind == WorldEntityKind::Window {
            let Some(part) = entity
                .geometry
                .first()
                .filter(|part| part_intersects_view(part, matrix))
            else {
                continue;
            };
            let (vertices, indices) = window_frame_mesh();
            let batch = batches
                .entry(__WINDOW_FRAME_BATCH_KEY)
                .or_insert_with(|| BatchBuilder {
                    vertices: Arc::clone(vertices),
                    indices: Arc::clone(indices),
                    instances: Vec::new(),
                });

            for (scale, outline_alpha, fill_alpha) in
                [(1.035, 0.14, 0.0), (1.018, 0.32, 0.0), (1.0, 1.0, 0.12)]
            {
                let Some(model) = window_model(part, scale) else {
                    continue;
                };
                let mut layer_color = outline_color;

                layer_color[3] = ((layer_color[3] as f32) * outline_alpha).round() as u8;
                let mut fill_color = layer_color;

                fill_color[3] = ((outline_color[3] as f32) * fill_alpha).round() as u8;
                batch.instances.push(WorldMeshInstance {
                    model,
                    fill_color,
                    outline_color: layer_color,
                });
            }
            continue;
        }
        if !entity_exact_ready(entity) {
            continue;
        }
        let mut outline_color = outline_color;
        let mut fill_color = outline_color;
        fill_color[3] = ((fill_color[3] as f32) * 0.12).round() as u8;
        if entity.kind == WorldEntityKind::Generator {
            outline_color = generator_color(outline_color);
            fill_color = outline_color;
            fill_color[3] = (f32::from(outline_color[3]) * 0.08).round() as u8;
            outline_color[3] = (f32::from(outline_color[3]) * 0.72).round() as u8;
        }

        for part in entity.geometry.iter() {
            if !part_intersects_view(part, matrix) {
                continue;
            }
            let Some(mesh) = part.mesh.as_ref() else {
                continue;
            };
            let Some(model) = mesh_model(part, mesh.center, mesh.extent) else {
                continue;
            };
            if mesh.render_vertices.len() < 3 || mesh.render_indices.len() < 3 {
                continue;
            }
            let key = part.mesh_id.unwrap_or_else(|| {
                let pointer = Arc::as_ptr(mesh) as usize as u64;

                pointer ^ (mesh.render_vertices.len() as u64).rotate_left(23)
            });
            let batch = batches.entry(key).or_insert_with(|| BatchBuilder {
                vertices: Arc::clone(&mesh.render_vertices),
                indices: Arc::clone(&mesh.render_indices),
                instances: Vec::new(),
            });

            batch.instances.push(WorldMeshInstance {
                model,
                fill_color,
                outline_color,
            });
        }
    }
    cache.sequence = world.sequence;
    cache.generation = cache.generation.wrapping_add(1).max(1);
    cache.visibility = Some(visibility);
    cache.settings = Some(settings.clone());
    cache.batches = Arc::from(
        batches
            .into_iter()
            .map(|(key, batch)| WorldMeshBatch {
                key,
                vertices: batch.vertices,
                indices: batch.indices,
                instances: Arc::from(batch.instances),
            })
            .collect::<Vec<_>>(),
    );
    (!cache.batches.is_empty()).then(|| WorldScene {
        generation: cache.generation,
        view_projection: matrix,
        depth_meshes,
        batches: Arc::clone(&cache.batches),
    })
}

fn style<'a>(
    entity: &WorldEntitySnapshot,
    settings: &'a ViolenceDistrictVisualSettings,
) -> Option<(&'static str, &'a str)> {
    match entity.kind {
        WorldEntityKind::Generator if settings.generators => {
            Some(("Generator", &settings.generator_color))
        }
        WorldEntityKind::Pallet if settings.pallets => match entity.pallet_state {
            Some(PalletState::Available) => Some(("Pallet", &settings.pallet_color)),
            Some(PalletState::Dropped) => Some(("Pallet", "#E66B61")),
            None => None,
        },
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

#[cfg(test)]
#[path = "__world_exact_geometry_tests.rs"]
mod exact_geometry_tests;

#[cfg(test)]
mod label_selection_tests {
    use super::*;

    fn generic_entity(kind: WorldEntityKind, address: usize, x: f32, distance: f32) -> WorldEntitySnapshot {

        WorldEntitySnapshot {
            key: crate::services::world::WorldEntityKey {
                address,
                generation: 1,
            },
            kind,
            name: "WorldObject".to_string(),
            position: Vec3 { x, y: 0.0, z: 0.0 },
            distance,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_progress: None,
            pallet_state: None,
        }
    }

    fn identity() -> Mat4 {

        let mut matrix = Mat4::default();
        matrix.data[0] = 1.0;
        matrix.data[5] = 1.0;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        matrix
    }

    #[test]
    fn world_labels_keep_objective_priority_order() {

        assert!(world_label_priority(WorldEntityKind::Generator) < world_label_priority(WorldEntityKind::Hook));
        assert!(world_label_priority(WorldEntityKind::Hook) < world_label_priority(WorldEntityKind::Pallet));
        assert!(world_label_priority(WorldEntityKind::Pallet) < world_label_priority(WorldEntityKind::Window));
    }

    #[test]
    fn world_labels_cap_visible_candidates_and_drop_overlaps() {

        let world = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([
                generic_entity(WorldEntityKind::Hatch, 1, -0.9, 1.0),
                generic_entity(WorldEntityKind::Hatch, 2, -0.6, 2.0),
                generic_entity(WorldEntityKind::Hatch, 3, -0.3, 3.0),
                generic_entity(WorldEntityKind::Hatch, 4, 0.0, 4.0),
                generic_entity(WorldEntityKind::Hatch, 5, 0.3, 5.0),
                generic_entity(WorldEntityKind::Hatch, 6, 0.6, 6.0),
                generic_entity(WorldEntityKind::Hatch, 7, 0.9, 7.0),
            ]),
        };
        let settings = ViolenceDistrictVisualSettings {
            hatch: true,
            ..Default::default()
        };
        let accepted = select_world_labels(
            &world,
            identity(),
            WindowBounds {
                width: 800,
                height: 500,
                ..Default::default()
            },
            &settings,
        );

        assert_eq!(accepted.iter().filter(|accepted| **accepted).count(), 6);
        assert!(accepted[..6].iter().all(|accepted| *accepted));
        assert!(!accepted[6]);

        let overlap = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([
                generic_entity(WorldEntityKind::Hatch, 8, 0.0, 1.0),
                generic_entity(WorldEntityKind::Hatch, 9, 0.01, 2.0),
            ]),
        };
        let accepted = select_world_labels(
            &overlap,
            identity(),
            WindowBounds {
                width: 800,
                height: 500,
                ..Default::default()
            },
            &settings,
        );
        assert_eq!(accepted.as_slice(), &[true, false]);
    }
}
