use std::sync::Arc;

use parking_lot::Mutex;

use crate::shared::shared_math::Vec3;

use super::*;

#[test]
fn generator_numbers_survive_order_changes_and_partial_disappearance() {
    let mut service = WorldService::default();
    let generator = |address| observation(address, WorldEntityKind::Generator, Vec3::default());
    service
        .commit_observations(vec![generator(20), generator(10)], Vec3::default(), 1_000)
        .unwrap();
    let numbers = |service: &WorldService| {
        service
            .snapshot()
            .entities
            .iter()
            .map(|entity| (entity.key.address, entity.generator_activity.number))
            .collect::<Vec<_>>()
    };
    assert_eq!(numbers(&service), vec![(10, Some(1)), (20, Some(2))]);
    service
        .commit_observations(vec![generator(20)], Vec3::default(), 1_100)
        .unwrap();
    assert_eq!(numbers(&service), vec![(20, Some(2))]);
    service
        .commit_observations(
            vec![generator(10), generator(20), generator(5)],
            Vec3::default(),
            1_200,
        )
        .unwrap();
    assert_eq!(
        numbers(&service),
        vec![(5, Some(3)), (10, Some(4)), (20, Some(2))]
    );
    service.clear(1_300);
    service
        .commit_observations(vec![generator(20)], Vec3::default(), 1_400)
        .unwrap();
    assert_eq!(numbers(&service), vec![(20, Some(1))]);
}

fn observation(address: usize, kind: WorldEntityKind, position: Vec3) -> WorldEntityObservation {
    WorldEntityObservation {
        address,
        kind,
        name: format!("entity-{address}"),
        position,
        geometry: Vec::new(),
        occlusion_parts: Vec::new(),
        generator_activity: Default::default(),
        generator_progress: None,
        pallet_state: (kind == WorldEntityKind::Pallet).then_some(PalletState::Available),
    }
}

#[test]
fn generator_trends_reset_after_disappearance_missing_progress_and_service_clear() {
    let mut service = WorldService::default();
    let generator = |value: Option<f32>| {
        let mut item = observation(10, WorldEntityKind::Generator, Vec3::default());
        item.generator_progress = value.map(|current| GeneratorProgress {
            current,
            maximum: 100.0,
        });
        item
    };
    service
        .commit_observations(vec![generator(Some(10.0))], Vec3::default(), 1_000)
        .unwrap();
    service
        .commit_observations(vec![generator(Some(12.0))], Vec3::default(), 1_500)
        .unwrap();
    assert_eq!(
        service.snapshot().entities[0].generator_activity.trend,
        Some(GeneratorTrend::Rising)
    );
    let old = service.snapshot().entities[0].key;
    service
        .commit_observations(vec![], Vec3::default(), 1_600)
        .unwrap();
    service
        .commit_observations(vec![generator(Some(30.0))], Vec3::default(), 1_700)
        .unwrap();
    assert_ne!(service.snapshot().entities[0].key, old);
    assert_eq!(
        service.snapshot().entities[0].generator_activity.trend,
        None
    );
    service
        .commit_observations(vec![generator(Some(28.0))], Vec3::default(), 2_200)
        .unwrap();
    assert_eq!(
        service.snapshot().entities[0].generator_activity.trend,
        Some(GeneratorTrend::Falling)
    );
    service
        .commit_observations(vec![generator(None)], Vec3::default(), 2_300)
        .unwrap();
    service
        .commit_observations(vec![generator(Some(40.0))], Vec3::default(), 2_400)
        .unwrap();
    assert_eq!(
        service.snapshot().entities[0].generator_activity.trend,
        None
    );
    service.clear(2_500);
    service
        .commit_observations(vec![generator(Some(80.0))], Vec3::default(), 2_600)
        .unwrap();
    assert_eq!(
        service.snapshot().entities[0].generator_activity.trend,
        None
    );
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
    generator.occlusion_parts = vec![0x2000, 0x2fff];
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
    assert_eq!(
        snapshot.entities[0].occlusion_parts.as_ref(),
        &[0x2000, 0x2fff]
    );
    assert_eq!(
        snapshot.entities[1].pallet_state,
        Some(PalletState::Available)
    );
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

#[test]
fn queued_world_observation_keeps_its_read_time_when_committed() {
    let mut service = WorldService::default();
    let batch = WorldObservation {
        updated_at_ms: 1_000,
        entities: vec![observation(10, WorldEntityKind::Pallet, Vec3::default())],
        issues: Vec::new(),
    };
    service
        .commit_observation(batch, Vec3::default(), 1_600)
        .unwrap();
    let snapshot = service.snapshot();
    assert_eq!(
        snapshot.updated_at_ms, 1_000,
        "mailbox delivery must not refresh old world data"
    );
    assert!(snapshot.fresh(2_000));
    assert!(!snapshot.fresh(2_001));
}

#[test]
fn invalid_or_late_world_observations_do_not_replace_the_current_snapshot() {
    let mut service = WorldService::default();
    service
        .commit_observations(
            vec![observation(10, WorldEntityKind::Pallet, Vec3::default())],
            Vec3::default(),
            1_000,
        )
        .unwrap();
    let expected = service.snapshot();
    for (updated_at_ms, now_ms) in [(0, 1_200), (1_201, 1_200), (1_000, 2_001), (999, 1_200)] {
        let batch = WorldObservation {
            updated_at_ms,
            entities: vec![observation(11, WorldEntityKind::Generator, Vec3::default())],
            issues: Vec::new(),
        };
        assert!(
            service
                .commit_observation(batch, Vec3::default(), now_ms)
                .is_err()
        );
        assert_eq!(service.snapshot(), expected);
    }
}

#[test]
fn empty_current_world_observation_clears_entities_without_inventing_a_timestamp() {
    let mut service = WorldService::default();
    service
        .commit_observations(
            vec![observation(10, WorldEntityKind::Generator, Vec3::default())],
            Vec3::default(),
            1_000,
        )
        .unwrap();
    service
        .commit_observation(
            WorldObservation {
                updated_at_ms: 1_100,
                entities: Vec::new(),
                issues: Vec::new(),
            },
            Vec3::default(),
            1_200,
        )
        .unwrap();
    let snapshot = service.snapshot();
    assert_eq!(snapshot.updated_at_ms, 1_100);
    assert!(snapshot.entities.is_empty());
    assert!(snapshot.fresh(1_200));
    assert!(!WorldSnapshot::default().fresh(1_200));
}
