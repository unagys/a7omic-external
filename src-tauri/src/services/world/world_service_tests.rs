use std::sync::Arc;

use parking_lot::Mutex;

use crate::shared::shared_math::Vec3;

use super::*;

fn observation(address: usize, kind: WorldEntityKind, position: Vec3) -> WorldEntityObservation {
    WorldEntityObservation {
        address,
        kind,
        name: format!("entity-{address}"),
        position,
        generator_progress: None,
    }
}

#[test]
fn snapshot_normalizes_all_world_kinds_distance_and_generator_progress() {
    let mut service = WorldService::default();
    let mut generator = observation(
        10,
        WorldEntityKind::Generator,
        Vec3 {
            x: 3.0,
            y: 0.0,
            z: 4.0,
        },
    );
    generator.generator_progress = Some(GeneratorProgress {
        current: 25.0,
        maximum: 100.0,
    });
    let observations = vec![
        generator,
        observation(11, WorldEntityKind::Pallet, Vec3::default()),
        observation(12, WorldEntityKind::Window, Vec3::default()),
        observation(13, WorldEntityKind::ExitGate, Vec3::default()),
        observation(14, WorldEntityKind::Hook, Vec3::default()),
        observation(15, WorldEntityKind::Hatch, Vec3::default()),
    ];

    service
        .commit_observations(observations, Vec3::default(), 123)
        .unwrap();

    let snapshot = service.snapshot();
    let kinds = snapshot
        .entities
        .iter()
        .map(|entity| entity.kind)
        .collect::<Vec<_>>();

    assert_eq!(
        kinds,
        vec![
            WorldEntityKind::Generator,
            WorldEntityKind::Pallet,
            WorldEntityKind::Window,
            WorldEntityKind::ExitGate,
            WorldEntityKind::Hook,
            WorldEntityKind::Hatch,
        ]
    );
    assert_eq!(snapshot.entities[0].distance, 5.0);
    assert_eq!(snapshot.entities[0].generator_progress, Some(0.25));
    assert!(
        snapshot.entities[1..]
            .iter()
            .all(|entity| entity.generator_progress.is_none())
    );
    assert_eq!(snapshot.updated_at_ms, 123);
}

#[test]
fn an_address_gets_a_new_generation_when_its_world_kind_changes() {
    let mut service = WorldService::default();
    service
        .commit_observations(
            vec![observation(10, WorldEntityKind::Generator, Vec3::default())],
            Vec3::default(),
            1,
        )
        .unwrap();
    let first = service.snapshot().entities[0].key;

    service
        .commit_observations(
            vec![observation(10, WorldEntityKind::Pallet, Vec3::default())],
            Vec3::default(),
            2,
        )
        .unwrap();
    let second = service.snapshot().entities[0].key;

    assert_eq!(first.generation, 1);
    assert_eq!(second.generation, 2);
}

#[test]
fn rejected_observations_keep_the_last_good_snapshot_and_clear_publishes_empty() {
    let mut service = WorldService::default();
    let sequences = Arc::new(Mutex::new(Vec::new()));
    let event_sequences = Arc::clone(&sequences);
    let _snapshot = service
        .on_snapshot_updated
        .connect(move |snapshot| event_sequences.lock().push(snapshot.sequence));
    service
        .commit_observations(
            vec![observation(10, WorldEntityKind::Generator, Vec3::default())],
            Vec3::default(),
            1,
        )
        .unwrap();
    let expected = service.snapshot();
    let mut invalid = observation(11, WorldEntityKind::Generator, Vec3::default());
    invalid.generator_progress = Some(GeneratorProgress {
        current: 101.0,
        maximum: 100.0,
    });

    assert_eq!(
        service
            .commit_observations(vec![invalid], Vec3::default(), 2)
            .unwrap_err(),
        "generator progress is invalid"
    );
    assert_eq!(service.snapshot(), expected);
    assert_eq!(sequences.lock().as_slice(), &[1]);

    service.clear(3);

    assert!(service.snapshot().entities.is_empty());
    assert_eq!(service.snapshot().updated_at_ms, 3);
    assert_eq!(sequences.lock().as_slice(), &[1, 2]);
}
