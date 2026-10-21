use super::*;

fn fixture(address: usize) -> PlayerData {

    PlayerData {
        key: PlayerKey { player_address: address, generation: 1 },
        address,
        character_address: address + 100,
        parts_generation: 1,
        health: 100.0,
        distance: Some(10.0),
        position: Some(Vec3 { x: 1.0, y: 2.0, z: 3.0 }),
        part_addresses: HashMap::from([("Head".into(), address + 200), ("Root".into(), address + 300)]),
        ..Default::default()
    }

}

fn settings() -> UniversalEspSettings {

    UniversalEspSettings {
        enabled: true,
        wallcheck: true,
        max_distance: 100.0,
        render_bots: true,
        team_check: false,
        ..Default::default()
    }

}

fn cache() -> (ExactSceneCache, Receiver<PoseRequest>, Sender<PoseResult>) {

    let (_assets, result) = mpsc::channel();
    let (pose_request, requests) = mpsc::sync_channel(1);
    let (poses, pose_result) = mpsc::channel();
    let cache = ExactSceneCache {
        request: None,
        result,
        pose_request: Some(pose_request),
        pose_result,
        requested: HashSet::new(),
        retry_at: HashMap::new(),
        assets: HashMap::new(),
        part_assets: HashMap::new(),
        part_owners: HashMap::new(),
        parts: Arc::new(PartQueue::default()),
        active_parts: HashSet::new(),
        part_layout: None,
        part_players: Vec::new(),
        next_part_scan: None,
        poses: HashMap::new(),
        pose_players: Vec::new(),
        pose_addresses: Arc::from([]),
        pose_layout: Arc::new(()),
        pose_active: false,
        pose_pending: false,
        depth_generation: 0,
        depth: Arc::from([]),
        last_scan: "idle",
        last_error: String::new(),
        asset_bound: false,
        pose_bound: true,
    };
    (cache, requests, poses)

}

fn baseline(
    players: &[PlayerData],
    settings: &UniversalEspSettings,
    now: Instant,
    pose_ready: bool,
    part_assets: &mut HashMap<usize, (Option<PartAsset>, Instant)>,
) -> (HashSet<usize>, HashSet<usize>, Option<(usize, String, usize)>) {

    let mut active_parts = HashSet::new();
    let mut pose_addresses = HashSet::new();
    let mut due = None;
    for player in players {

        let needs_pose = pose_ready && eligible(&player, settings);
        for (name, address) in &player.part_addresses {

            active_parts.insert(*address);
            if needs_pose {
                pose_addresses.insert(*address);
            }
            if eligible(&player, settings)
                && due.is_none()
                && part_assets
                    .get(address)
                    .is_none_or(|(_, checked)| now.duration_since(*checked) >= part_rescan_delay)
            {
                due = Some((player.character_address, name.clone(), *address));
            }

        }

    }

    part_assets.retain(|address, _| active_parts.contains(address));
    (active_parts, pose_addresses, due)

}

fn check_plan(
    cache: &mut ExactSceneCache,
    players: &[PlayerData],
    settings: &UniversalEspSettings,
    now: Instant,
    pose_ready: bool,
) -> (Option<(usize, String, usize)>, Option<Arc<[usize]>>) {

    let mut expected_assets = cache.part_assets.iter().map(|(address, (_, at))| (*address, (None, *at))).collect();
    let (active, expected_pose, expected_due) = baseline(players, settings, now, pose_ready, &mut expected_assets);
    cache.refresh_parts(players);
    cache.refresh_part_players(players, settings);
    let due = cache.due_part(players, settings, now);
    let addresses = pose_ready.then(|| cache.pose_addresses(players, settings));
    assert_eq!(cache.active_parts, active);
    assert_eq!(due, expected_due);
    assert_eq!(cache.part_assets.len(), expected_assets.len());
    for (address, (_, checked)) in &expected_assets {
        assert_eq!(cache.part_assets[address].1, *checked);
    }
    if let Some(addresses) = addresses.as_ref() {
        assert_eq!(addresses.iter().copied().collect::<HashSet<_>>(), expected_pose);
    }
    (due, addresses)

}

#[test]
fn stable_pose_addresses_do_not_retain_player_payloads() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    let mut players: Arc<[PlayerData]> = Arc::from([fixture(1), fixture(2)]);
    let (_, first) = check_plan(&mut cache, &players, &settings, now, true);
    let first = first.unwrap();
    for frame in 0..128 {

        Arc::make_mut(&mut players)[0].position = Some(Vec3 { x: frame as f32, y: 2.0, z: 3.0 });
        let (_, packet) = check_plan(&mut cache, &players, &settings, now, true);
        assert!(Arc::ptr_eq(&first, &packet.unwrap()));
        assert_eq!(Arc::strong_count(&players), 1);

    }

}

#[test]
fn eligibility_uses_current_health_distance_team_and_bot_settings() {

    let (mut cache, _requests, _results) = cache();
    let mut settings = settings();
    let now = Instant::now();
    let mut player = fixture(1);
    for distance in [Some(10.0), None, Some(f32::NAN), Some(200.0), Some(10.0)] {

        player.distance = distance;
        check_plan(&mut cache, &[player.clone()], &settings, now, true);

    }
    player.bot = true;
    settings.render_bots = false;
    assert!(check_plan(&mut cache, &[player.clone()], &settings, now, true).1.unwrap().is_empty());
    settings.render_bots = true;
    player.teammate = true;
    settings.team_check = true;
    assert!(check_plan(&mut cache, &[player.clone()], &settings, now, true).1.unwrap().is_empty());
    settings.team_check = false;
    for health in [0.0, -1.0, f32::NAN, 100.0] {

        player.health = health;
        check_plan(&mut cache, &[player.clone()], &settings, now, true);

    }

}

#[test]
fn layout_changes_replace_packets_without_mutating_retained_readers() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    let mut players = vec![fixture(1)];
    let first = check_plan(&mut cache, &players, &settings, now, true).1.unwrap();
    players[0].parts_generation += 1;
    players[0].part_addresses = HashMap::from([("Head".into(), 900)]);
    let second = check_plan(&mut cache, &players, &settings, now, true).1.unwrap();
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(second.as_ref(), &[900]);
    assert_eq!(first.iter().copied().collect::<HashSet<_>>(), HashSet::from([201, 301]));
    players[0].key.generation += 1;
    players[0].character_address += 1;
    players[0].part_addresses.insert("Head".into(), 901);
    check_plan(&mut cache, &players, &settings, now, true);
    assert_eq!(cache.pose_addresses.as_ref(), &[901]);

}

#[test]
fn membership_shared_addresses_and_initial_empty_rosters_prune_assets() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    cache.part_assets.insert(999, (None, now));
    check_plan(&mut cache, &[], &settings, now, true);
    assert!(cache.part_assets.is_empty());
    let mut players = vec![fixture(1), fixture(2)];
    players[1].part_addresses = HashMap::from([("Head".into(), 201), ("Zero".into(), 0)]);
    check_plan(&mut cache, &players, &settings, now, true);
    cache.part_assets.insert(201, (None, now));
    players.reverse();
    check_plan(&mut cache, &players, &settings, now, true);
    players.pop();
    check_plan(&mut cache, &players, &settings, now, true);
    assert!(cache.part_assets.contains_key(&201));
    check_plan(&mut cache, &[], &settings, now, true);
    assert!(cache.part_assets.is_empty());
    assert!(cache.pose_addresses.is_empty());

}

#[test]
fn rescan_keeps_the_earliest_original_deadline_and_exact_boundary() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    let players = vec![fixture(1)];
    cache.part_assets.insert(201, (None, now));
    cache.part_assets.insert(301, (None, now - Duration::from_secs(1)));
    assert!(check_plan(&mut cache, &players, &settings, now, true).0.is_none());
    let deadline = now + Duration::from_secs(1);
    assert_eq!(cache.next_part_scan, Some(deadline));
    assert!(check_plan(&mut cache, &players, &settings, deadline - Duration::from_nanos(1), true).0.is_none());
    assert_eq!(check_plan(&mut cache, &players, &settings, deadline, true).0.unwrap().2, 301);

}

#[test]
fn first_due_part_tracks_current_iteration_order_until_all_are_fresh() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    let players = vec![fixture(1), fixture(2), fixture(3)];
    for _ in 0..6 {

        let due = check_plan(&mut cache, &players, &settings, now, true).0.unwrap();
        cache.part_assets.insert(due.2, (None, now));

    }
    assert!(check_plan(&mut cache, &players, &settings, now, true).0.is_none());
    assert_eq!(cache.next_part_scan, Some(now + part_rescan_delay));

}

#[test]
fn new_layout_invalidates_a_future_rescan_deadline() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    let mut players = vec![fixture(1)];
    for address in [201, 301] {
        cache.part_assets.insert(address, (None, now));
    }
    check_plan(&mut cache, &players, &settings, now, true);
    players[0].parts_generation += 1;
    players[0].part_addresses.insert("Arm".into(), 700);
    assert_eq!(check_plan(&mut cache, &players, &settings, now, true).0.unwrap().2, 700);

}

#[test]
fn failed_asset_discovery_retains_its_original_retry_clock() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    let players = vec![fixture(1)];
    cache.part_assets.insert(201, (None, now));
    cache.part_assets.insert(301, (None, now));
    for milliseconds in 0..100 {
        assert!(check_plan(&mut cache, &players, &settings, now + Duration::from_millis(milliseconds), true).0.is_none());
    }
    assert!(cache.part_assets[&201].0.is_none());
    assert_eq!(cache.part_assets[&201].1, now);

}

#[test]
fn pending_pose_keeps_its_packet_without_clearing_existing_poses() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    let mut players = vec![fixture(1)];
    let packet = check_plan(&mut cache, &players, &settings, now, true).1.unwrap();
    cache.poses.insert(
        201,
        PartPose {
            position: Vec3 { x: 7.0, y: 0.0, z: 0.0 },
            rotation: Mat3::default(),
        },
    );
    players[0].health = 0.0;
    assert!(check_plan(&mut cache, &players, &settings, now, false).1.is_none());
    assert!(Arc::ptr_eq(&packet, &cache.pose_addresses));
    assert_eq!(cache.poses[&201].position.x, 7.0);
    let empty = check_plan(&mut cache, &players, &settings, now, true).1.unwrap();
    cache.request_pose(empty);
    assert!(cache.poses.is_empty());

}

#[test]
fn completed_pose_requests_reuse_addresses_and_publish_each_new_result() {

    let (mut cache, requests, results) = cache();
    let players = vec![fixture(1)];
    let settings = settings();
    cache.refresh_parts(&players);
    let packet = cache.pose_addresses(&players, &settings);
    for frame in 0..2 {

        cache.request_pose(packet.clone());
        assert!(cache.pose_pending);
        let PoseRequest::Scan { addresses: received, layout } = requests.try_recv().unwrap() else {
            panic!("expected pose scan")
        };
        assert!(Arc::ptr_eq(&packet, &received));
        assert!(results
            .send(PoseResult {
                layout,
                poses: HashMap::from([(
                    201,
                    PartPose {
                        position: Vec3 { x: frame as f32, y: 0.0, z: 0.0 },
                        rotation: Mat3::default(),
                    },
                )]),
            })
            .is_ok());
        cache.poll_pose();
        assert!(!cache.pose_pending);
        assert_eq!(cache.poses[&201].position.x, frame as f32);

    }

}

#[test]
fn full_or_disconnected_pose_channels_keep_the_original_pending_contract() {

    let (mut cache, requests, _results) = cache();
    let players = vec![fixture(1)];
    cache.refresh_parts(&players);
    let packet = cache.pose_addresses(&players, &settings());
    assert!(cache.pose_request.as_ref().unwrap().try_send(PoseRequest::Scan {
        addresses: Arc::from([999]), layout: cache.pose_layout.clone(),
    }).is_ok());
    cache.request_pose(packet.clone());
    assert!(!cache.pose_pending);
    assert!(matches!(requests.try_recv(), Ok(PoseRequest::Scan { .. })));
    cache.request_pose(packet.clone());
    assert!(cache.pose_pending);
    let PoseRequest::Scan { addresses: received, .. } = requests.try_recv().unwrap() else {
        panic!("expected pose scan")
    };
    assert!(Arc::ptr_eq(&packet, &received));
    drop(requests);
    cache.pose_pending = false;
    cache.request_pose(packet);
    assert!(!cache.pose_pending);

}

#[test]
fn stopping_workers_releases_the_cached_packet_and_preserves_readers() {

    let (mut cache, _requests, _results) = cache();
    let players = vec![fixture(1)];
    cache.refresh_parts(&players);
    let packet = cache.pose_addresses(&players, &settings());
    assert_eq!(Arc::strong_count(&packet), 2);
    cache.stop_workers("test stop");
    assert!(cache.pose_addresses.is_empty());
    assert!(cache.pose_players.is_empty());
    assert!(!cache.pose_pending);
    assert_eq!(Arc::strong_count(&packet), 1);
    assert_eq!(packet.iter().copied().collect::<HashSet<_>>(), HashSet::from([201, 301]));

}

#[test]
fn stable_layout_keeps_the_pose_token_across_motion_and_eligibility_changes() {

    let (mut cache, _requests, _results) = cache();
    let mut players = vec![fixture(1)];
    cache.refresh_parts(&players);
    let layout = cache.pose_layout.clone();
    cache.poses.insert(201, PartPose { position: Vec3::default(), rotation: Mat3::default() });
    for frame in 0..128 {

        players[0].position = Some(Vec3 { x: frame as f32, y: 0.0, z: 0.0 });
        players[0].health = if frame % 2 == 0 { 0.0 } else { 100.0 };
        players[0].teammate = frame % 3 == 0;
        players[0].distance = Some(frame as f32);
        cache.refresh_parts(&players);
        assert!(Arc::ptr_eq(&layout, &cache.pose_layout));
        assert!(cache.poses.contains_key(&201));

    }

}

#[test]
fn each_layout_identity_change_retires_published_poses_at_reused_addresses() {

    for change in 0..6 {

        let (mut cache, _requests, _results) = cache();
        let mut players = vec![fixture(1), fixture(2)];
        cache.refresh_parts(&players);
        let layout = cache.pose_layout.clone();
        let addresses = cache.pose_addresses(&players, &settings());
        cache.poses.insert(201, PartPose { position: Vec3::default(), rotation: Mat3::default() });
        match change {

            0 => players[0].key.generation += 1,
            1 => players[0].character_address += 1,
            2 => players[0].parts_generation += 1,
            3 => players[0].bot = true,
            4 => players.reverse(),
            _ => {
                players.pop();
            }

        }
        cache.refresh_parts(&players);
        assert!(!Arc::ptr_eq(&layout, &cache.pose_layout));
        assert!(cache.poses.is_empty());
        assert!(cache.pose_players.is_empty());
        assert!(cache.pose_addresses.is_empty());
        assert!(addresses.contains(&201));
        assert!(cache.active_parts.contains(&201));

    }

}

#[test]
fn late_old_layout_results_release_the_slot_without_publishing_reused_poses() {

    let (mut cache, requests, results) = cache();
    let mut players = vec![fixture(1)];
    cache.refresh_parts(&players);
    let addresses = cache.pose_addresses(&players, &settings());
    cache.request_pose(addresses);
    let PoseRequest::Scan { layout, .. } = requests.try_recv().unwrap() else {
        panic!("expected pose scan")
    };
    players[0].parts_generation += 1;
    cache.refresh_parts(&players);
    let addresses = cache.pose_addresses(&players, &settings());
    assert!(cache.pose_pending);
    cache.request_pose(addresses.clone());
    assert!(matches!(requests.try_recv(), Err(TryRecvError::Empty)));
    results
        .send(PoseResult {
            layout,
            poses: HashMap::from([(201, PartPose { position: Vec3::default(), rotation: Mat3::default() })]),
        })
        .unwrap();
    cache.poll_pose();
    assert!(!cache.pose_pending);
    assert!(cache.poses.is_empty());
    cache.request_pose(addresses);
    let PoseRequest::Scan { layout, .. } = requests.try_recv().unwrap() else {
        panic!("expected pose scan")
    };
    assert!(Arc::ptr_eq(&layout, &cache.pose_layout));
    results
        .send(PoseResult {
            layout,
            poses: HashMap::from([(
                201,
                PartPose {
                    position: Vec3 { x: 9.0, y: 0.0, z: 0.0 },
                    rotation: Mat3::default(),
                },
            )]),
        })
        .unwrap();
    cache.poll_pose();
    assert_eq!(cache.poses[&201].position.x, 9.0);
    assert!(!cache.pose_pending);

}

#[test]
fn clearing_pose_retires_delayed_results_without_retaining_their_layout() {

    let (mut cache, requests, results) = cache();
    let players = vec![fixture(1)];
    cache.refresh_parts(&players);
    let addresses = cache.pose_addresses(&players, &settings());
    cache.request_pose(addresses.clone());
    let PoseRequest::Scan { layout, .. } = requests.try_recv().unwrap() else {
        panic!("expected pose scan")
    };
    let retired = Arc::downgrade(&layout);
    cache.clear_pose();
    assert!(cache.pose_pending);
    assert!(retired.upgrade().is_some());
    assert!(cache.poses.is_empty());
    assert!(cache.pose_addresses.is_empty());
    cache.refresh_parts(&players);
    cache.request_pose(addresses.clone());
    assert!(matches!(requests.try_recv(), Err(TryRecvError::Empty)));
    results
        .send(PoseResult {
            layout,
            poses: HashMap::from([(201, PartPose { position: Vec3::default(), rotation: Mat3::default() })]),
        })
        .unwrap();
    cache.poll_pose();
    assert!(!cache.pose_pending);
    assert!(cache.poses.is_empty());
    assert!(retired.upgrade().is_none());
    assert_eq!(addresses.iter().copied().collect::<HashSet<_>>(), HashSet::from([201, 301]));

}

#[test]
fn newly_eligible_parts_bypass_an_old_membership_deadline_without_retiring_pose() {

    let (mut cache, _requests, _results) = cache();
    let settings = settings();
    let now = Instant::now();
    let mut players = vec![fixture(1), fixture(2)];
    players[0].part_addresses = HashMap::from([("Head".into(), 201)]);
    players[1].part_addresses = HashMap::from([("Head".into(), 202)]);
    players[1].health = 0.0;
    cache.part_assets.insert(201, (None, now));
    assert!(check_plan(&mut cache, &players, &settings, now, true).0.is_none());
    assert_eq!(cache.next_part_scan, Some(now + part_rescan_delay));
    let pose_layout = cache.pose_layout.clone();
    cache.pose_pending = true;
    players[1].health = 100.0;
    assert_eq!(check_plan(&mut cache, &players, &settings, now, false).0, Some((102, "Head".into(), 202)));
    assert!(cache.pose_pending);
    assert!(Arc::ptr_eq(&pose_layout, &cache.pose_layout));
    assert_eq!(cache.part_assets[&201].1, now);

}

#[test]
fn all_filtered_parts_have_no_discovery_deadline_or_due_work() {

    let (mut cache, _requests, _results) = cache();
    let mut settings = settings();
    let now = Instant::now();
    for filter in 0..7 {

        let mut player = fixture(1);
        settings.team_check = false;
        settings.render_bots = true;
        match filter {

            0 => player.health = 0.0,
            1 => player.health = f32::NAN,
            2 => player.distance = None,
            3 => player.distance = Some(f32::NAN),
            4 => player.distance = Some(200.0),
            5 => {

                player.teammate = true;
                settings.team_check = true;

            },
            _ => {

                player.bot = true;
                settings.render_bots = false;

            }

        }
        for tick in 0..64 {

            let plan =
                check_plan(&mut cache, std::slice::from_ref(&player), &settings, now + Duration::from_secs(tick), true);
            assert!(plan.0.is_none());
            assert!(plan.1.unwrap().is_empty());
            assert!(cache.part_players.is_empty());
            assert!(cache.next_part_scan.is_none());
            assert!(cache.part_assets.is_empty());
            assert_eq!(cache.active_parts.len(), 2);

        }

    }

}
