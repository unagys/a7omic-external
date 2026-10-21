use super::*;
use crate::services::world::{WorldEntityKey, WorldMeshGeometry, WorldMeshTriangle};
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::Mat3;

fn entity(mesh: Option<Arc<WorldMeshGeometry>>) -> WorldEntitySnapshot {

    WorldEntitySnapshot {
        key: WorldEntityKey { address: 1, generation: 1 },
        kind: WorldEntityKind::Hook,
        name: "Hook".to_string(),
        position: Vec3::default(),
        distance: 1.0,
        geometry: Arc::from([WorldPartGeometry {
            address: 2,
            position: Vec3::default(),
            rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
            size: Vec3 { x: 1.0, y: 1.0, z: 1.0 },
            authored_scale: None,
            mesh_id: Some(42),
            mesh,
        }]),
        occlusion_parts: Arc::from([]),
        generator_activity: Default::default(),
        generator_progress: None,
        pallet_state: None,
    }

}

fn triangle() -> Arc<WorldMeshGeometry> {

    Arc::new(WorldMeshGeometry {
        vertices: Arc::from([
            Vec3::default(),
            Vec3 { x: 1.0, y: 0.0, z: 0.0 },
            Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        ]),
        triangles: Arc::from([WorldMeshTriangle { vertices: [0, 1, 2] }]),
        edges: Arc::from([]),
        render_vertices: Arc::from([
            MeshVertex {
                position: [0.0, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [1.0, 0.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
            MeshVertex {
                position: [0.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                joints: [0; 4],
                weights: [0.0; 4],
            },
        ]),
        render_indices: Arc::from([0, 1, 2]),
        center: Vec3::default(),
        extent: Vec3 { x: 1.0, y: 1.0, z: 1.0 },
    })

}

#[test]
fn gate_label_survives_a_crowded_world_without_a_loaded_gate_mesh() {

    let mut entities = Vec::new();
    for index in 0..6 {

        let mut generator = entity(Some(triangle()));
        generator.kind = WorldEntityKind::Generator;
        generator.key.address = index + 1;
        generator.position.x = -0.9 + index as f32 * 0.27;
        generator.distance = index as f32 + 1.0;
        let part = &mut Arc::make_mut(&mut generator.geometry)[0];
        part.position = generator.position;
        part.size = Vec3 { x: 0.05, y: 0.05, z: 0.05 };
        entities.push(generator);

    }
    let mut gate = entity(None);
    gate.key.address = 20;
    gate.kind = WorldEntityKind::ExitGate;
    gate.position.x = 0.85;
    gate.distance = 200.0;
    entities.push(gate);
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from(entities),
    };
    let mut matrix = Mat4::default();
    matrix.data[0] = 1.0;
    matrix.data[5] = 1.0;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    let settings = ViolenceDistrictVisualSettings {
        generators: true,
        exit_gates: true,
        world_distance: false,
        ..Default::default()
    };
    let bounds = WindowBounds { width: 3_000, height: 1_000, ..Default::default() };
    assert!(select_world_labels(&world, matrix, bounds, &settings)[6]);
    assert!(build_commands(&world, matrix, bounds, &settings, 1_000).iter().any(|command| matches!(command, DrawCommand::TextLine { segments, .. } if segments.iter().any(|segment| segment.text == "Exit Gate"))));

}

#[test]
fn world_scene_refreshes_focus_opacity_without_a_new_world_snapshot() {

    use super::super::esp_presets::{Target, View};
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([entity(Some(triangle()))]),
    };
    let settings = ViolenceDistrictVisualSettings {
        hooks: true,
        esp_preset: crate::settings::ViolenceDistrictEspPreset::Focus,
        ..Default::default()
    };
    let mut cache = SceneCache::default();
    cache.view = View { preset: settings.esp_preset, focus: None };
    let mut matrix = Mat4::default();
    matrix.data[0] = 1.0;
    matrix.data[5] = 1.0;
    matrix.data[10] = 1.0;
    matrix.data[15] = 1.0;
    let faded = build_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000).unwrap();
    cache.view.focus = Some(Target::World(world.entities[0].key));
    let focused = build_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000).unwrap();
    assert_ne!(faded.generation, focused.generation);
    assert!(
        focused.batches[0].instances[0].outline_color[3]
            > faded.batches[0].instances[0].outline_color[3]
    );

}

#[test]
fn occluded_fill_toggle_preserves_every_world_outline_and_refreshes_cached_colors() {

    for kind in [
        WorldEntityKind::Generator,
        WorldEntityKind::Pallet,
        WorldEntityKind::Window,
        WorldEntityKind::ExitGate,
        WorldEntityKind::Hook,
        WorldEntityKind::Hatch,
    ] {

        let mut target = entity(Some(triangle()));
        target.kind = kind;
        target.pallet_state = Some(crate::services::world::PalletState::Available);
        let world = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([target]),
        };
        let mut settings = ViolenceDistrictVisualSettings {
            generators: true,
            pallets: true,
            windows: true,
            exit_gates: true,
            hooks: true,
            hatch: true,
            character_wallcheck: false,
            ..Default::default()
        };
        let mut cache = SceneCache::default();
        let mut matrix = Mat4::default();
        for index in [0, 5, 10, 15] {
            matrix.data[index] = 1.0;
        }
        let mut outlines = Vec::new();
        let mut generation = 0;
        for enabled in [false, true, false] {

            settings.character_wallcheck = enabled;
            let scene = build_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
                .unwrap_or_else(|| panic!("missing {kind:?} scene"));
            let colors = scene
                .batches
                .iter()
                .flat_map(|batch| batch.instances.iter())
                .map(|instance| instance.outline_color)
                .collect::<Vec<_>>();
            assert!(
                colors.iter().any(|color| color[3] > 0),
                "missing {kind:?} outline"
            );
            if outlines.is_empty() {
                outlines = colors.clone();
            }
            assert_eq!(colors, outlines, "fill toggle changed the {kind:?} outline");
            assert_eq!(
                scene
                    .batches
                    .iter()
                    .flat_map(|batch| batch.instances.iter())
                    .any(|instance| instance.fill_color[3] > 0),
                enabled,
                "wrong {kind:?} fill state"
            );
            assert_ne!(
                scene.generation, generation,
                "cached {kind:?} colors did not refresh"
            );
            generation = scene.generation;

        }

    }

}

#[test] // # Test asf
fn resolved_world_parts_render_without_inventing_unresolved_geometry() {

    assert!(!entity_exact_ready(&entity(None)));
    let mut partial = entity(Some(triangle()));
    let resolved = partial.geometry[0].clone();
    let unresolved = WorldPartGeometry {
        address: 3,
        mesh_id: Some(43),
        mesh: None,
        ..resolved.clone()
    };
    partial.geometry = Arc::from([resolved, unresolved]);
    assert!(entity_exact_ready(&partial));

}

#[test] // # Test asf
fn native_render_geometry_does_not_require_a_remote_mesh_id() {

    let mut native = entity(Some(triangle()));
    Arc::make_mut(&mut native.geometry)[0].mesh_id = None;
    assert!(entity_exact_ready(&native));
    Arc::make_mut(&mut native.geometry)[0].mesh = None;
    assert!(!entity_exact_ready(&native));

}

#[test] // # Test asf
fn authored_special_mesh_scale_does_not_get_refit_into_the_part_bounds() {

    let mut entity = entity(Some(triangle()));
    let part = &mut Arc::make_mut(&mut entity.geometry)[0];

    part.position = Vec3 { x: 10.0, y: 20.0, z: 30.0 };
    part.size = Vec3 { x: 100.0, y: 100.0, z: 100.0 };
    part.authored_scale = Some(Vec3 { x: 2.0, y: 3.0, z: 4.0 });
    let mesh = part.mesh.as_ref().unwrap();
    let model = mesh_model(part, mesh.center, mesh.extent).unwrap();

    assert_eq!(model.data[0], 2.0);
    assert_eq!(model.data[5], 3.0);
    assert_eq!(model.data[10], 4.0);
    assert_eq!(
        [model.data[3], model.data[7], model.data[11]],
        [10.0, 20.0, 30.0]
    );

}

#[test]
fn cached_world_scene_tracks_the_current_camera_visibility() {

    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: 1_000,
        entities: Arc::from([{

            let mut entity = entity(Some(triangle()));

            entity.position.x = 4.0;
            Arc::make_mut(&mut entity.geometry)[0].position.x = 4.0;
            entity

        }]),
    };
    let settings = ViolenceDistrictVisualSettings { hooks: true, ..Default::default() };
    let mut cache = SceneCache::default();
    let mut offscreen = Mat4::default();

    offscreen.data[0] = 1.0;
    offscreen.data[5] = 1.0;
    offscreen.data[10] = 1.0;
    offscreen.data[15] = 1.0;
    let mut onscreen = offscreen;

    onscreen.data[3] = -4.0;

    assert!(
        build_scene(
            &mut cache,
            &world,
            offscreen,
            Arc::from([]),
            &settings,
            1_000,
        )
        .is_none(),
        "offscreen exact geometry must not consume gpu work"
    );
    assert!(
        build_scene(
            &mut cache,
            &world,
            onscreen,
            Arc::from([]),
            &settings,
            1_000,
        )
        .is_some(),
        "the same world snapshot must become visible on the next camera frame"
    );

}
