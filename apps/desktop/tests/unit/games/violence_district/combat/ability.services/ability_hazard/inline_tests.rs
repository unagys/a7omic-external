use super::*;

use crate::services::world::{WorldMeshEdge, WorldMeshGeometry, WorldMeshTriangle};
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::{Mat3, Mat4};

fn object() -> Object {

    let render_vertices = Arc::from([
        MeshVertex {
            position: [-1.0, -1.0, 0.0],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
        MeshVertex {
            position: [1.0, -1.0, 0.0],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
        MeshVertex {
            position: [0.0, 1.0, 0.0],
            normal: [0.0; 3],
            joints: [0; 4],
            weights: [0.0; 4],
        },
    ]);
    let geometry = WorldMeshGeometry {
        vertices: Arc::from([
            Vec3 { x: -1.0, y: -1.0, z: 0.0 },
            Vec3 { x: 1.0, y: -1.0, z: 0.0 },
            Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        ]),
        triangles: Arc::from([WorldMeshTriangle { vertices: [0, 1, 2] }]),
        edges: Arc::from([WorldMeshEdge {
            vertices: [0, 1],
            faces: [0, 0],
            face_count: 1,
            crease: false,
        }]),
        render_vertices,
        render_indices: Arc::from([0_u32, 1, 2]),
        center: Vec3::default(),
        extent: Vec3 { x: 2.0, y: 2.0, z: 0.1 },
    };

    Object {
        address: 10,
        generation: 1,
        kind: Kind::CureFlask,
        evidence: Evidence::GameplaySchema,
        geometry_meaning: GeometryMeaning::GameplayBounds,
        schema: 2,
        observed_name: Arc::from("observed flask"),
        observed_class: Arc::from("MeshPart"),
        attributes_source: 11,
        owner: PlayerKey { player_address: 3, generation: 1 },
        owner_character: 4,
        owner_source: 5,
        lifecycle_source: 6,
        active: Some(true),
        position: Vec3 { x: 0.0, y: 0.0, z: 5.0 },
        geometry: Arc::from([WorldPartGeometry {
            address: 10,
            position: Vec3 { x: 0.0, y: 0.0, z: 5.0 },
            rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
            size: Vec3 { x: 2.0, y: 2.0, z: 0.1 },
            authored_scale: None,
            mesh_id: None,
            mesh: Some(Arc::new(geometry)),
        }]),
        updated_at_ms: 1_000,
    }

}

fn matrix() -> Mat4 {

    Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.2, 0.0],
    }

}

#[test]
fn exact_verified_object_draws_with_schema_label() {

    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([object()]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(&mut commands, &snapshot, matrix(), WindowBounds { x: 0, y: 0, width: 100, height: 100 }, 1_050);

    assert_eq!(commands.len(), 2);
    let DrawCommand::TextLine { segments, .. } = &commands[1] else {
        panic!("expected label");
    };
    assert_eq!(segments[0].text, "CURE FLASK");

}

#[test]
fn name_or_geometry_alone_never_becomes_an_esp_object() {

    let mut value = object();
    value.attributes_source = 0;
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([value]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(&mut commands, &snapshot, matrix(), WindowBounds { x: 0, y: 0, width: 100, height: 100 }, 1_050);

    assert!(commands.is_empty());

}

#[test]
fn stale_lifecycle_is_not_buffered_on_screen() {

    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([object()]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(&mut commands, &snapshot, matrix(), WindowBounds { x: 0, y: 0, width: 100, height: 100 }, 1_101);

    assert!(commands.is_empty());

}

#[test]
fn unavailable_snapshot_never_draws_caller_asserted_objects() {

    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([object()]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: Some(Arc::from("missing verified lifecycle")),
    };
    let mut commands = Vec::new();

    draw(&mut commands, &snapshot, matrix(), WindowBounds { x: 0, y: 0, width: 100, height: 100 }, 1_050);

    assert!(commands.is_empty());

}

#[test]
fn exact_spear_model_is_presented_as_observed_without_owner_or_effect_claims() {

    let mut value = object();
    value.schema = __observed_spear_schema;
    value.kind = Kind::ObservedSpear;
    value.evidence = Evidence::RawObserved;
    value.geometry_meaning = GeometryMeaning::VisualOnly;
    value.observed_name = "SpearProjectile".into();
    value.observed_class = "Model".into();
    value.attributes_source = 0;
    value.owner = PlayerKey::default();
    value.owner_character = 0;
    value.owner_source = 0;
    value.lifecycle_source = 30;
    value.geometry = value
        .geometry
        .iter()
        .cloned()
        .map(|mut part| {

            part.mesh = None;
            part

        })
        .collect::<Vec<_>>()
        .into();
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([value]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([
            Coverage {
                root: DiscoveryRoot::Workspace,
                address: 30,
                state: CoverageState::Complete,
                visited: 2,
                maximum_depth: 1,
                captured_at_ms: 1_000,
                error: None,
            },
            Coverage {
                root: DiscoveryRoot::Vfx,
                address: 0,
                state: CoverageState::Missing,
                visited: 0,
                maximum_depth: 16,
                captured_at_ms: 1_000,
                error: None,
            },
            Coverage {
                root: DiscoveryRoot::Terrain,
                address: 31,
                state: CoverageState::Complete,
                visited: 1,
                maximum_depth: 16,
                captured_at_ms: 1_000,
                error: None,
            },
        ]),
        unavailable: None,
    };
    let mut commands = Vec::new();
    draw(&mut commands, &snapshot, matrix(), WindowBounds { x: 0, y: 0, width: 100, height: 100 }, 1_050);

    assert_eq!(commands.len(), 2);
    let DrawCommand::TextLine { segments, .. } = &commands[1] else {
        panic!("expected observed spear label");
    };
    assert_eq!(segments[0].text, "OBSERVED SPEAR");
    assert_eq!(
        snapshot.status(1_050),
        "1 current observed spear models; 2/3 discovery roots complete; owner and effect are unknown"
    );

}

#[test]
fn raw_visual_candidates_never_become_gameplay_hazards() {

    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([]),
        raw_visuals: Arc::from([
            RawVisual {
                address: 40,
                generation: 1,
                parent: 39,
                root: DiscoveryRoot::Vfx,
                root_address: 38,
                kind: RawVisualKind::ParticleEmitter,
                observed_name: "fireRealistic".into(),
                observed_class: "ParticleEmitter".into(),
                position: None,
                updated_at_ms: 1_000,
            },
            RawVisual {
                address: 41,
                generation: 1,
                parent: 39,
                root: DiscoveryRoot::Vfx,
                root_address: 38,
                kind: RawVisualKind::ParticleEmitter,
                observed_name: "fireRealistic".into(),
                observed_class: "ParticleEmitter".into(),
                position: None,
                updated_at_ms: 1_000,
            },
        ]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(&mut commands, &snapshot, matrix(), WindowBounds { x: 0, y: 0, width: 100, height: 100 }, 1_050);

    assert!(commands.is_empty());
    assert_eq!(snapshot.raw_visuals.len(), 2);
    assert_ne!(
        snapshot.raw_visuals[0].address,
        snapshot.raw_visuals[1].address
    );

}

#[test]
fn cure_label_requires_gameplay_schema_and_gameplay_geometry() {

    let mut value = object();
    value.evidence = Evidence::RawObserved;
    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_000,
        objects: Arc::from([value]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([]),
        unavailable: None,
    };
    let mut commands = Vec::new();

    draw(&mut commands, &snapshot, matrix(), WindowBounds { x: 0, y: 0, width: 100, height: 100 }, 1_050);

    assert!(commands.is_empty());

}

#[test]
fn stale_root_scan_is_not_reported_as_current_complete_coverage() {

    let snapshot = Snapshot {
        source_data_model: 20,
        source_workspace: 30,
        sequence: 1,
        updated_at_ms: 1_100,
        objects: Arc::from([]),
        raw_visuals: Arc::from([]),
        coverage: Arc::from([Coverage {
            root: DiscoveryRoot::Workspace,
            address: 30,
            state: CoverageState::Complete,
            visited: 2,
            maximum_depth: 1,
            captured_at_ms: 999,
            error: None,
        }]),
        unavailable: None,
    };

    assert_eq!(
        snapshot.status(1_100),
        "0 current observed spear models; 0/3 discovery roots complete; owner and effect are unknown"
    );

}
