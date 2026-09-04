use super::*;
use crate::services::world::{WorldEntityKey, WorldMeshGeometry, WorldMeshTriangle};
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::Mat3;

fn entity(mesh: Option<Arc<WorldMeshGeometry>>) -> WorldEntitySnapshot {
    WorldEntitySnapshot {
        key: WorldEntityKey {
            address: 1,
            generation: 1,
        },
        kind: WorldEntityKind::Hook,
        name: "Hook".to_string(),
        position: Vec3::default(),
        distance: 1.0,
        geometry: Arc::from([WorldPartGeometry {
            address: 2,
            position: Vec3::default(),
            rotation: Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            size: Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
            authored_scale: None,
            mesh_id: Some(42),
            mesh,
        }]),
        occlusion_parts: Arc::from([]),
        generator_progress: None,
        pallet_state: None,
    }
}

fn triangle() -> Arc<WorldMeshGeometry> {
    Arc::new(WorldMeshGeometry {
        vertices: Arc::from([
            Vec3::default(),
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
        ]),
        triangles: Arc::from([WorldMeshTriangle {
            vertices: [0, 1, 2],
        }]),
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
        extent: Vec3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        },
    })
}

#[test]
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

#[test]
fn native_render_geometry_does_not_require_a_remote_mesh_id() {
    let mut native = entity(Some(triangle()));
    Arc::make_mut(&mut native.geometry)[0].mesh_id = None;
    assert!(entity_exact_ready(&native));
    Arc::make_mut(&mut native.geometry)[0].mesh = None;
    assert!(!entity_exact_ready(&native));
}

#[test]
fn authored_special_mesh_scale_does_not_get_refit_into_the_part_bounds() {
    let mut entity = entity(Some(triangle()));
    let part = &mut Arc::make_mut(&mut entity.geometry)[0];

    part.position = Vec3 {
        x: 10.0,
        y: 20.0,
        z: 30.0,
    };
    part.size = Vec3 {
        x: 100.0,
        y: 100.0,
        z: 100.0,
    };
    part.authored_scale = Some(Vec3 {
        x: 2.0,
        y: 3.0,
        z: 4.0,
    });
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
    let settings = ViolenceDistrictVisualSettings {
        hooks: true,
        ..Default::default()
    };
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
