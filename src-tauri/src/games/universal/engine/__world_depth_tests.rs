use super::*;
use crate::shared::shared_math::{Mat4, Vec3};
use std::sync::mpsc;

fn worker() -> WorldDepth {

    WorldDepth {
        mailbox: Arc::new(Mailbox::default()),
        running: Arc::new(AtomicBool::new(true)), thread: None,
        scope: None, epoch: 0, latest: None,
    }

}

fn meshes() -> Arc<[DepthMesh]> {

    Arc::from([DepthMesh {
        vertices: Arc::from([Vec3::default()]), indices: Arc::from([0]), model: Mat4::default(),
    }])

}

fn refresh(worker: &mut WorldDepth, ignored: Arc<[usize]>, now: Instant) -> Arc<[DepthMesh]> {

    worker.refresh(7, 10, Arc::from([]), ignored, now).unwrap()

}

#[test]
fn pending_requests_are_latest_only_and_keep_the_shared_roster() {

    let mut worker = worker();
    let ignored: Arc<[usize]> = Arc::from([41]);
    let first: Arc<[PlayerData]> = Arc::from([PlayerData::default()]);
    let latest: Arc<[PlayerData]> = Arc::from([PlayerData::default(), PlayerData::default()]);
    worker.refresh(7, 10, first, Arc::clone(&ignored), Instant::now()).unwrap();
    worker.refresh(7, 10, Arc::clone(&latest), Arc::clone(&ignored), Instant::now()).unwrap();
    let request = worker.mailbox.request.take().unwrap().unwrap();
    assert!(Arc::ptr_eq(&request.players, &latest));
    assert!(Arc::ptr_eq(&request.ignored_parts, &ignored));
    assert_eq!((request.workspace, request.local_root, request.epoch), (7, 10, 2));
    assert_eq!(worker.mailbox.request.dropped(), 1);
    assert!(worker.mailbox.request.take().is_none());

}

fn player(address: usize) -> PlayerData {

    let mut player = PlayerData::default();
    player.key.player_address = address;
    player.key.generation = 1;
    player.character_address = address + 10;
    player.part_addresses.insert("Head".to_string(), address + 11);
    player.part_addresses.insert("HumanoidRootPart".to_string(), address + 12);
    player

}

#[test]
fn player_geometry_identity_changes_invalidate_old_depth() {

    for change in 0..6 {
        let mut worker = worker();
        let original: Arc<[PlayerData]> = Arc::from([player(100), player(200)]);
        worker.refresh(7, 10, Arc::clone(&original), Arc::from([]), Instant::now()).unwrap();
        let epoch = worker.epoch;
        worker.mailbox.result.publish(Completion { epoch, meshes: meshes(), observed_at: Instant::now() });
        let mut players = original.to_vec();
        match change {
            0 => players[0].key.generation += 1,
            1 => players[0].character_address += 1,
            2 => { players[0].part_addresses.insert("Head".to_string(), 800); }
            3 => players.push(player(300)),
            4 => { players.pop(); }
            _ => { players[0].part_addresses.remove("Head"); }
        }
        let depth = worker.refresh(7, 10, Arc::from(players), Arc::from([]), Instant::now()).unwrap();
        assert!(depth.is_empty(), "changed player geometry must discard the old completion");
        assert_eq!(worker.epoch, epoch + 1);
        assert!(worker.latest.is_none());
    }

}

#[test]
fn motion_health_and_roster_order_do_not_restart_world_scanning() {

    let mut worker = worker();
    let original: Arc<[PlayerData]> = Arc::from([player(100), player(200)]);
    worker.refresh(7, 10, Arc::clone(&original), Arc::from([]), Instant::now()).unwrap();
    let depth = meshes();
    worker.mailbox.result.publish(Completion {
        epoch: worker.epoch, meshes: Arc::clone(&depth), observed_at: Instant::now(),
    });
    let mut current = original.to_vec();
    current[0].health = 50.0;
    current[0].position = Some(Vec3 { x: 1.0, y: 2.0, z: 3.0 });
    current[0].parts.insert("Head".to_string(), Vec3 { x: 4.0, y: 5.0, z: 6.0 });
    current[0].sequence += 1;
    current[0].updated_at_ms += 1;
    current.reverse();
    let current: Arc<[PlayerData]> = Arc::from(current);
    let result = worker.refresh(7, 10, Arc::clone(&current), Arc::from([]), Instant::now()).unwrap();
    assert!(Arc::ptr_eq(&result, &depth));
    assert_eq!(worker.epoch, 1);
    assert!(Arc::ptr_eq(&worker.scope.as_ref().unwrap().players, &current));

}

#[test]
fn completed_depth_is_reused_while_the_next_request_is_pending() {

    let mut worker = worker();
    assert!(refresh(&mut worker, Arc::from([41]), Instant::now()).is_empty());
    let depth = meshes();
    worker.mailbox.result.publish(Completion {
        epoch: worker.epoch, meshes: Arc::clone(&depth), observed_at: Instant::now(),
    });
    for _ in 0..8 {
        let current = refresh(&mut worker, Arc::from([41]), Instant::now());
        assert!(Arc::ptr_eq(&current, &depth));
        assert_eq!(worker.epoch, 1, "equal masks must retain the same scope");
    }

}

#[test]
fn changed_scope_cannot_display_an_old_completion() {

    for change in 0..3 {
        let mut worker = worker();
        refresh(&mut worker, Arc::from([41]), Instant::now());
        worker.mailbox.result.publish(Completion {
            epoch: worker.epoch, meshes: meshes(), observed_at: Instant::now(),
        });
        assert!(!refresh(&mut worker, Arc::from([41]), Instant::now()).is_empty());
        let old_epoch = worker.epoch;
        let (workspace, local_root, ignored): (_, _, Arc<[usize]>) = match change {
            0 => (8, 10, Arc::from([41])),
            1 => (7, 11, Arc::from([41])),
            _ => (7, 10, Arc::from([41, 42])),
        };
        worker.mailbox.result.publish(Completion {
            epoch: old_epoch, meshes: meshes(), observed_at: Instant::now(),
        });
        let current = worker.refresh(workspace, local_root, Arc::from([]), ignored, Instant::now()).unwrap();
        assert!(current.is_empty());
        assert_eq!(worker.epoch, old_epoch + 1);
        assert!(worker.latest.is_none());
    }

}

#[test]
fn stale_future_and_backward_results_do_not_replace_or_blank_current_depth() {

    let mut worker = worker();
    let now = Instant::now();
    refresh(&mut worker, Arc::from([]), now);
    let depth = meshes();
    worker.mailbox.result.publish(Completion { epoch: worker.epoch, meshes: Arc::clone(&depth), observed_at: now });
    assert!(Arc::ptr_eq(&refresh(&mut worker, Arc::from([]), now), &depth));
    for observed_at in [now - Duration::from_millis(1), now - __MAX_AGE - Duration::from_millis(1), now + Duration::from_secs(60)] {
        worker.mailbox.result.publish(Completion { epoch: worker.epoch, meshes: meshes(), observed_at });
        assert!(Arc::ptr_eq(&refresh(&mut worker, Arc::from([]), now), &depth));
    }
    assert!(Arc::ptr_eq(
        &refresh(
            &mut worker,
            Arc::from([]),
            now + __MAX_AGE + Duration::from_millis(1),
        ),
        &depth,
    ));

}

#[test]
fn a_pending_scan_does_not_block_refresh_or_profile_cleanup() {

    let mut worker = worker();
    let mailbox = Arc::clone(&worker.mailbox);
    let (entered, entry) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let (finished, completion) = mpsc::channel();
    worker.thread = Some(thread::spawn(move || {
        let request = mailbox.request.wait_blocking().unwrap();
        entered.send(()).unwrap();
        wait.recv().unwrap();
        mailbox.result.publish(Completion { epoch: request.epoch, meshes: meshes(), observed_at: Instant::now() });
        finished.send(()).unwrap();
    }));
    refresh(&mut worker, Arc::from([]), Instant::now());
    entry.recv_timeout(Duration::from_secs(1)).unwrap();
    let (refreshed, next_frame) = mpsc::channel();
    let (dropped, drop_result) = mpsc::channel();
    let cleanup = thread::spawn(move || {
        refresh(&mut worker, Arc::from([]), Instant::now());
        refreshed.send(()).unwrap();
        drop(worker);
        dropped.send(()).unwrap();
    });
    let rendered = next_frame.recv_timeout(Duration::from_secs(1));
    let released = drop_result.recv_timeout(Duration::from_secs(1));
    release.send(()).unwrap();
    completion.recv_timeout(Duration::from_secs(1)).unwrap();
    cleanup.join().unwrap();
    assert!(rendered.is_ok(), "the control caller must not wait for scanning");
    assert!(released.is_ok(), "profile cleanup must not join an in-flight scan");

}
