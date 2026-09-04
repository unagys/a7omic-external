use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;

use super::*;

fn observation(ids: &[u64], address: usize) -> WorldEntityObservation {
    WorldEntityObservation {
        address,
        kind: WorldEntityKind::Generator,
        name: "Generator".into(),
        position: Vec3::default(),
        geometry: ids
            .iter()
            .enumerate()
            .map(|(index, id)| WorldPartGeometry {
                address: address + index + 1,
                position: Vec3::default(),
                rotation: crate::shared::shared_math::Mat3 {
                    data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
                size: Vec3 {
                    x: 1.0,
                    y: 1.0,
                    z: 1.0,
                },
                authored_scale: None,
                mesh_id: Some(*id),
                mesh: None,
            })
            .collect(),
        occlusion_parts: Vec::new(),
        generator_progress: None,
        pallet_state: None,
    }
}

fn take_completion(worker: &mut Meshes, observations: &mut [WorldEntityObservation]) {
    worker
        .wait_for_meshes(observations, Duration::from_secs(2))
        .unwrap();
}

#[test]
fn a_slow_mesh_does_not_block_world_refresh_and_latest_scope_replaces_old_pending_loads() {
    let (entered, entries) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        entered.send(id).unwrap();
        if id == 1 {
            released.recv_timeout(Duration::from_secs(2)).unwrap();
        }
        Ok(native_asset(NativeShape::Wedge))
    })
    .unwrap();
    let mut first = [observation(&[1, 2], 0x1000)];
    worker.refresh(&mut first).unwrap();
    assert_eq!(entries.recv_timeout(Duration::from_secs(1)).unwrap(), 1);
    assert!(first[0].geometry.iter().all(|part| part.mesh.is_none()));
    let mut latest = [observation(&[3], 0x2000)];
    worker.refresh(&mut latest).unwrap();
    release.send(()).unwrap();
    assert_eq!(entries.recv_timeout(Duration::from_secs(1)).unwrap(), 3);
    take_completion(&mut worker, &mut latest);
    assert!(latest[0].geometry[0].mesh.is_some());
    assert!(
        entries.try_recv().is_err(),
        "obsolete mesh 2 must not enter a FIFO backlog"
    );
}

#[test]
fn a_shared_asset_loads_once_without_replacing_current_entity_transforms() {
    let loads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&loads);
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        assert_eq!(id, 7);
        counted.fetch_add(1, Ordering::Relaxed);
        Ok(native_asset(NativeShape::Cylinder))
    })
    .unwrap();
    let mut entities = [observation(&[7], 0x1000), observation(&[7], 0x2000)];
    worker.refresh(&mut entities).unwrap();
    entities[1].geometry[0].position.x = 123.0;
    take_completion(&mut worker, &mut entities);
    assert_eq!(loads.load(Ordering::Relaxed), 1);
    assert_eq!(entities[1].geometry[0].position.x, 123.0);
    assert!(Arc::ptr_eq(
        entities[0].geometry[0].mesh.as_ref().unwrap(),
        entities[1].geometry[0].mesh.as_ref().unwrap()
    ));
}

#[test]
fn an_unavailable_mesh_does_not_become_a_reference_shape_or_a_box() {
    let (entered, entries) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        entered.send(id).unwrap();
        Err("identity-backed mesh unavailable".into())
    })
    .unwrap();
    let mut entities = [observation(&[116_171_774_308_061], 0x1000)];
    worker.refresh(&mut entities).unwrap();
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        116_171_774_308_061
    );
    let result = worker.mailbox.result.wait(Duration::from_secs(1)).unwrap();
    assert!(result.is_empty());
    worker.mailbox.result.publish(result);
    worker.refresh(&mut entities).unwrap();
    assert!(entities[0].geometry[0].mesh.is_none());
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    assert!(
        entries.try_recv().is_err(),
        "a failed asset must not retry every world scan"
    );
}

#[test]
fn a_failed_anchor_does_not_hide_a_shared_asset_available_on_another_current_entity() {
    let (entered, entries) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, anchor| {
        entered.send((id, anchor)).unwrap();
        if anchor == 0x1000 {
            return Err("mesh owner is unreadable".into());
        }
        Ok(native_asset(NativeShape::Wedge))
    })
    .unwrap();
    let mut entities = [observation(&[7], 0x1000), observation(&[7], 0x2000)];
    take_completion(&mut worker, &mut entities);
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x1000)
    );
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x2000)
    );
    assert!(entries.try_recv().is_err());
    assert!(Arc::ptr_eq(
        entities[0].geometry[0].mesh.as_ref().unwrap(),
        entities[1].geometry[0].mesh.as_ref().unwrap()
    ));
    let mut report = WorldObservation::default();
    worker.record_issues(&mut report);
    assert!(report.issues.is_empty());
}

#[test]
fn failing_shared_anchors_each_keep_their_own_retry_delay() {
    let (entered, entries) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, anchor| {
        entered.send((id, anchor)).unwrap();
        Err("mesh owner is unreadable".into())
    })
    .unwrap();
    let mut entities = [observation(&[7], 0x1000), observation(&[7], 0x2000)];
    worker.refresh(&mut entities).unwrap();
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x1000)
    );
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x2000)
    );
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    worker.refresh(&mut entities).unwrap();
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    assert!(
        entries.try_recv().is_err(),
        "failed anchors must not alternate retries on every scan"
    );
    assert!(
        entities
            .iter()
            .flat_map(|entity| &entity.geometry)
            .all(|part| part.mesh.is_none())
    );
}

#[test]
fn a_new_mesh_anchor_retries_without_inheriting_the_previous_failure_delay() {
    let (entered, entries) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, anchor| {
        entered.send((id, anchor)).unwrap();
        if anchor == 0x1000 {
            return Err("old mesh owner is unavailable".into());
        }
        Ok(native_asset(NativeShape::Wedge))
    })
    .unwrap();
    let mut old = [observation(&[7], 0x1000)];
    worker.refresh(&mut old).unwrap();
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x1000)
    );
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    worker.refresh(&mut old).unwrap();
    let mut report = WorldObservation::default();
    worker.record_issues(&mut report);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.contains("7: old mesh owner is unavailable"))
    );

    let mut current = [observation(&[7], 0x2000)];
    worker.refresh(&mut current).unwrap();
    assert_eq!(
        entries.recv_timeout(Duration::from_secs(1)).unwrap(),
        (7, 0x2000)
    );
    take_completion(&mut worker, &mut current);
    assert!(current[0].geometry[0].mesh.is_some());
    let mut report = WorldObservation::default();
    worker.record_issues(&mut report);
    assert!(report.issues.is_empty());
}

#[test]
fn native_geometry_does_not_need_a_remote_asset() {
    let mut worker =
        Meshes::spawn_with_loader(|_, _| panic!("native geometry must not be downloaded")).unwrap();
    let mut entity = observation(&[1], 0x1000);
    entity.geometry[0].mesh_id = None;
    let mesh = native_geometry(NativeShape::Ball).unwrap();
    entity.geometry[0].mesh = Some(Arc::clone(&mesh));
    let mut entities = [entity];
    worker.refresh(&mut entities).unwrap();
    assert!(Arc::ptr_eq(
        entities[0].geometry[0].mesh.as_ref().unwrap(),
        &mesh
    ));
}

#[test]
fn repeated_mesh_failures_are_reported_once_per_asset() {
    let failures = vec![
        (
            Request {
                id: 7,
                anchor: 0x1000,
            },
            Arc::<str>::from("private asset"),
        ),
        (
            Request {
                id: 7,
                anchor: 0x2000,
            },
            Arc::<str>::from("private asset"),
        ),
        (
            Request {
                id: 9,
                anchor: 0x3000,
            },
            Arc::<str>::from("missing asset"),
        ),
    ];
    let summary = summarized_failures(&failures);

    assert_eq!(summary.len(), 2);
    assert_eq!(summary[0].0.id, 7);
    assert_eq!(summary[0].0.anchor, 0x1000);
    assert_eq!(summary[0].2, 2);
    assert_eq!(summary[1].0.id, 9);
    assert_eq!(summary[1].2, 1);
}

#[test]
fn mesh_failure_notes_hide_nested_transport_noise() {
    assert_eq!(
        failure_summary(
            "local cache unavailable; memory lookup failed; asset delivery failed: HTTP status client error (401 Unauthorized)"
        ),
        "asset delivery unauthorized"
    );
    assert_eq!(
        failure_summary("mesh is not in a current typed mesh cache"),
        "mesh cache unavailable"
    );
    assert_eq!(failure_summary("invalid mesh header"), "invalid mesh header");
}

#[test]
fn clearing_the_world_retires_a_load_that_is_already_in_flight() {
    let (entered, entries) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        entered.send(id).unwrap();
        released.recv_timeout(Duration::from_secs(2)).unwrap();
        Ok(native_asset(NativeShape::Block))
    })
    .unwrap();
    worker.refresh(&mut [observation(&[1, 2], 0x1000)]).unwrap();
    assert_eq!(entries.recv_timeout(Duration::from_secs(1)).unwrap(), 1);
    worker.refresh(&mut []).unwrap();
    release.send(()).unwrap();
    assert!(
        worker
            .mailbox
            .result
            .wait(Duration::from_secs(1))
            .unwrap()
            .is_empty()
    );
    assert!(entries.try_recv().is_err());
}

#[test]
fn a_resolved_mesh_survives_a_round_gap_without_loading_evicted_process_data_again() {
    let mut loaded = false;
    let mut worker = Meshes::spawn_with_loader(move |id, _| {
        assert_eq!(id, 7);
        if loaded {
            return Err("the process evicted its parsed mesh".into());
        }
        loaded = true;
        Ok(native_asset(NativeShape::Wedge))
    })
    .unwrap();
    let mut first = [observation(&[7], 0x1000)];
    take_completion(&mut worker, &mut first);
    let first_mesh = Arc::clone(first[0].geometry[0].mesh.as_ref().unwrap());
    worker.refresh(&mut []).unwrap();
    while worker
        .mailbox
        .result
        .wait(Duration::from_secs(1))
        .unwrap()
        .contains_key(&7)
    {}
    let mut next = [observation(&[7], 0x2000)];
    next[0].geometry[0].position.x = 123.0;
    take_completion(&mut worker, &mut next);
    assert!(Arc::ptr_eq(
        &first_mesh,
        next[0].geometry[0].mesh.as_ref().unwrap()
    ));
    assert_eq!(next[0].geometry[0].position.x, 123.0);
}

#[test]
fn retired_meshes_evict_oldest_entries_under_both_count_and_byte_limits() {
    let mesh = Arc::new(build_mesh_geometry(native_asset(NativeShape::Wedge)).unwrap());
    let bytes = mesh_bytes(&mesh);
    for (capacity, budget) in [(2, usize::MAX), (8, bytes * 2)] {
        let mut retired = Retired::new(capacity, budget);
        let mut ready = MeshCache::new();
        for id in 1..=3 {
            ready.insert(id, Arc::clone(&mesh));
            retired.update(&[], &mut ready);
            assert!(ready.is_empty());
            assert!(retired.meshes.len() <= capacity);
            assert!(retired.bytes <= budget);
        }
        assert_eq!(
            retired
                .meshes
                .iter()
                .map(|entry| entry.0)
                .collect::<Vec<_>>(),
            [2, 3]
        );
        assert_eq!(retired.bytes, bytes * 2);
    }
}

#[test]
fn requested_mesh_is_restored_before_retiring_the_previous_scope() {
    let mesh = Arc::new(build_mesh_geometry(native_asset(NativeShape::Wedge)).unwrap());
    let bytes = mesh_bytes(&mesh);
    let mut retired = Retired::new(1, bytes);
    let mut ready = MeshCache::from([(1, Arc::clone(&mesh))]);
    retired.update(&[], &mut ready);
    ready.insert(2, Arc::clone(&mesh));
    retired.update(
        &[Request {
            id: 1,
            anchor: 0x2000,
        }],
        &mut ready,
    );
    assert_eq!(ready.len(), 1);
    assert!(Arc::ptr_eq(&ready[&1], &mesh));
    assert_eq!(retired.meshes.front().unwrap().0, 2);
    assert_eq!(retired.bytes, bytes);
}

#[test]
fn retirement_budget_never_drops_active_meshes_or_keeps_oversized_assets() {
    let mesh = Arc::new(build_mesh_geometry(native_asset(NativeShape::Wedge)).unwrap());
    let bytes = mesh_bytes(&mesh);
    for (capacity, budget) in [(0, usize::MAX), (8, bytes - 1)] {
        let mut retired = Retired::new(capacity, budget);
        let mut ready = MeshCache::from([(1, Arc::clone(&mesh)), (2, Arc::clone(&mesh))]);
        let requested = [
            Request {
                id: 1,
                anchor: 0x1000,
            },
            Request {
                id: 2,
                anchor: 0x2000,
            },
        ];
        retired.update(&requested, &mut ready);
        assert_eq!(ready.len(), 2);
        retired.update(&[], &mut ready);
        assert!(ready.is_empty());
        assert!(retired.meshes.is_empty());
        assert_eq!(retired.bytes, 0);
    }
}
