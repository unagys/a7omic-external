use super::*;

#[test]
fn selected_motion_cannot_outlive_its_balls_folder() {

    let (memory, scope, _) = catalog_memory(true);
    let now = Instant::now();
    let mut catalog = balls::BallCatalog::default();
    let (_, discovered) = catalog.read(&memory, Some(scope), 1, now).unwrap();
    let mut cache = ReadCache {
        workspace: scope.0,
        balls_folder: Some(scope.1),
        ball: Some(discovered[0].clone()),
        ..Default::default()
    };
    assert!(cache.read_selected_ball(&memory, scope.0, now).unwrap().is_some());
    memory.set(scope.1 + offsets::instance::parent(), 0_usize);
    assert!(cache.read_selected_ball(&memory, scope.0, now).unwrap().is_none());

}

fn catalog_memory(second_real: bool) -> (Memory, (usize, usize), usize) {

    let memory = Memory::default();
    let scope = (0x10000, 0x20000);
    memory.instance(scope.1, scope.0, "Balls", "Folder");
    memory.children(scope.1, &[0x30000, 0x40000]);
    for (ball, primitive, base, real) in [(0x30000, 0x70000, 0x100000, true), (0x40000, 0x80000, 0x200000, second_real)]
    {

        memory.instance(ball, scope.1, "ball", "Part");
        memory.set(ball + offsets::base_part::primitive(), primitive);
        memory.set(primitive + offsets::primitive::position(), Vec3 { x: 20.0, y: 0.0, z: 0.0 });
        memory.set(primitive + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -50.0, y: 0.0, z: 0.0 });
        let listing = memory.attributes(ball, base, &["realBall", "target", "Frozen"]);
        memory.set(listing + 0x10, 0x95000_usize);
        memory.set(listing + attribute_value, u8::from(real));
        memory.string(listing + 0x58 + attribute_value, "local");
        memory.set(listing + 0xb0 + 0x10, 0x95000_usize);
        memory.set(listing + 0xb0 + attribute_value, u8::from(ball == 0x30000));

    }
    (memory, scope, 0x200400 + attribute_value)

}

#[test]
fn an_existing_second_child_can_become_real_without_reenumerating_the_folder() {

    let (memory, scope, second_marker) = catalog_memory(false);
    let now = Instant::now();
    let mut catalog = balls::BallCatalog::default();
    let (_, first) = catalog.read(&memory, Some(scope), 1, now).unwrap();
    assert_eq!(first.len(), 1);
    memory.set(second_marker, 1_u8);
    let (_, second) = catalog.read(&memory, Some(scope), 1, now + other_target_scan).unwrap();
    assert_eq!(second.len(), 2);
    assert_eq!(memory.reads.lock().iter().filter(|address| **address == scope.1 + 0x4100).count(), 1);

}

#[test]
fn cached_motion_sampling_reads_both_balls_without_child_lists() {

    let (memory, scope, _) = catalog_memory(true);
    let now = Instant::now();
    let mut catalog = balls::BallCatalog::default();
    let (_, discovered) = catalog.read(&memory, Some(scope), 1, now).unwrap();
    let mut cache = ReadCache {
        workspace: scope.0,
        balls_folder: Some(scope.1),
        ..Default::default()
    };
    cache.ball_candidates.extend(discovered.iter().map(|ball| (ball.address, ball.clone())));
    memory.reads.lock().clear();
    for tick in 0..100 {

        let balls = cache.read_balls(&memory, scope.0, now + Duration::from_millis(tick)).unwrap();
        assert_eq!(balls.len(), 2);

    }
    let reads = memory.reads.lock();
    for address in [
        scope.1 + offsets::instance::children_start(),
        0x30000 + offsets::instance::children_start(),
        0x40000 + offsets::instance::children_start(),
    ] {
        assert_eq!(reads.iter().filter(|read| **read == address).count(), 0);
    }

}

#[test]
fn published_command_bindings_refresh_without_control_discovery() {

    let (memory, scope, _) = catalog_memory(true);
    let now = Instant::now();
    let mut catalog = balls::BallCatalog::default();
    let (_, discovered) = catalog.read(&memory, Some(scope), 1, now).unwrap();
    let reader = ParryReader {
        mailbox: Arc::new(Mailbox {
            state: Mutex::new(State { ball_scope: Some(scope), ..Default::default() }),
            ..Default::default()
        }),
        thread: None,
    };
    let mut cache = ReadCache {
        workspace: scope.0,
        balls_folder: Some(scope.1),
        parry_reader: Some(reader),
        ..Default::default()
    };
    cache.ball_candidates.extend(discovered.iter().map(|ball| (ball.address, ball.clone())));
    for (revision, component, velocity) in [(1, 0x90000, -85.0), (2, 0xa0000, -60.0)] {

        if revision == 2 {
            memory.set(0x90000 + offsets::instance::parent(), 0_usize);
        }
        memory.instance(component, 0x30000, "zoomies", "LinearVelocity");
        memory.children(0x30000, &[component]);
        memory.set(component + offsets::linear_velocity::vector_velocity(), Vec3 { x: velocity, y: 0.0, z: 0.0 });
        let observed_at = now + cache_validation * revision;
        let (_, published) = catalog.read(&memory, Some(scope), 1, observed_at).unwrap();
        assert_eq!(published.iter().find(|ball| ball.address == 0x30000).unwrap().linear_velocity, Some(component));
        let reader = cache.parry_reader.as_ref().unwrap();
        {

            let mut state = reader.mailbox.state.lock();
            state.ball_revision = revision as u64;
            state.balls = Some((scope.1, published));

        }
        memory.reads.lock().clear();
        let balls = cache.read_balls(&memory, scope.0, observed_at).unwrap();
        assert_eq!(balls.iter().find(|ball| ball.address == 0x30000).unwrap().command_velocity.unwrap().x, velocity);
        for address in [scope.1, 0x30000, 0x40000] {
            assert!(!memory.reads.lock().contains(&(address + offsets::instance::children_start())));
        }

    }
    memory.set(0xa0000 + offsets::instance::parent(), 0_usize);
    let balls = cache.read_balls(&memory, scope.0, now + cache_validation * 2 + Duration::from_millis(1)).unwrap();
    assert!(balls.iter().find(|ball| ball.address == 0x30000).unwrap().command_velocity.is_none());

}

#[test]
fn cached_children_are_reenumerated_after_same_size_replacement() {

    let (memory, scope, _) = catalog_memory(true);
    let now = Instant::now();
    let mut catalog = balls::BallCatalog::default();
    assert_eq!(catalog.read(&memory, Some(scope), 1, now).unwrap().1.len(), 2);
    memory.set(0x40000 + offsets::instance::parent(), 0_usize);
    memory.instance(0x50000, scope.1, "decoy", "Part");
    memory.children(scope.1, &[0x30000, 0x50000]);
    let (_, replaced) = catalog.read(&memory, Some(scope), 1, now + other_target_scan).unwrap();
    assert_eq!(replaced.len(), 1);
    assert_eq!(replaced[0].address, 0x30000);

}

#[test]
fn frozen_flags_belong_to_their_own_ball() {

    let (memory, scope, _) = catalog_memory(true);
    let now = Instant::now();
    let mut catalog = balls::BallCatalog::default();
    catalog.read(&memory, Some(scope), 1, now).unwrap();
    let samples = catalog.signals(&memory, Some((0, true, false, false)), 0x90000, None);
    let reader = ParryReader {
        mailbox: Arc::new(Mailbox {
            state: Mutex::new(State { ball_signal_sample: samples, ..Default::default() }),
            ..Default::default()
        }),
        thread: None,
    };
    let sampled = Instant::now();
    assert_eq!(reader.poll_ball_signals((scope.0, scope.1, 0x30000, 0x70000), sampled), (true, false, false));
    assert_eq!(reader.poll_ball_signals((scope.0, scope.1, 0x40000, 0x80000), sampled), (false, false, false));
    assert_eq!(reader.poll_ball_signals((scope.0, scope.1, 0x30000, 0x87000), sampled), (false, false, false));
    assert_eq!(reader.poll_ball_signals((scope.0, scope.1, 0x30000, 0x70000), sampled + sample_max_age + Duration::from_millis(1)), (false, false, false));

}

#[test]
fn missing_folder_retries_are_bounded_on_the_worker() {

    let memory = Memory::default();
    let now = Instant::now();
    let mut catalog = balls::BallCatalog::default();
    for tick in 0..15 {
        assert_eq!(catalog.read(&memory, Some((0x10000, 0)), 1, now + other_target_scan * tick).unwrap().0, 0);
    }
    assert_eq!(memory.reads.lock().iter().filter(|address| **address == 0x10000 + offsets::instance::children_start()).count(), 1);

}

#[test]
fn disabled_catalogue_and_detectors_do_not_discover_anything() {

    let (memory, scope, _) = catalog_memory(true);
    let mut catalog = balls::BallCatalog::default();
    catalog.read(&memory, Some(scope), 1, Instant::now()).unwrap();
    memory.reads.lock().clear();
    assert!(catalog.read(&memory, None, 2, Instant::now()).is_none());
    assert!(catalog.signals(&memory, None, 0x90000, None).is_empty());
    assert!(memory.reads.lock().is_empty());

}

#[test]
fn changing_catalogue_scope_rejects_old_published_balls_and_flags() {

    let (memory, scope, _) = catalog_memory(true);
    let now = Instant::now();
    let mut catalog = balls::BallCatalog::default();
    let discovered = catalog.read(&memory, Some(scope), 1, now).unwrap();
    let reader = ParryReader {
        mailbox: Arc::new(Mailbox {
            state: Mutex::new(State {
                ball_scope: Some(scope),
                balls: Some(discovered),
                ..Default::default()
            }),
            ..Default::default()
        }),
        thread: None,
    };
    assert!(reader.poll_balls(scope).is_some());
    reader.set_balls(Some((scope.0 + 0x100000, scope.1)));
    assert!(reader.poll_balls(scope).is_none());
    assert!(reader.poll_balls((scope.0 + 0x100000, scope.1)).is_none());

}
