use super::*;

fn generic_entity(kind: WorldEntityKind, address: usize, x: f32, distance: f32) -> WorldEntitySnapshot {

    WorldEntitySnapshot {
        key: crate::services::world::WorldEntityKey { address, generation: 1 },
        kind,
        name: "WorldObject".to_string(),
        position: Vec3 { x, y: 0.0, z: 0.0 },
        distance,
        geometry: Arc::from([]),
        occlusion_parts: Arc::from([]),
        generator_activity: Default::default(),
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

    assert!(
        world_label_priority(WorldEntityKind::Generator)
            < world_label_priority(WorldEntityKind::Hook)
    );
    assert!(
        world_label_priority(WorldEntityKind::Hook) < world_label_priority(WorldEntityKind::Pallet)
    );
    assert!(
        world_label_priority(WorldEntityKind::Pallet)
            < world_label_priority(WorldEntityKind::Window)
    );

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
    let settings = ViolenceDistrictVisualSettings { hatch: true, ..Default::default() };
    let accepted = select_world_labels(
        &world,
        identity(),
        WindowBounds { width: 800, height: 500, ..Default::default() },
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
        WindowBounds { width: 800, height: 500, ..Default::default() },
        &settings,
    );
    assert_eq!(accepted.as_slice(), &[true, false]);

}
