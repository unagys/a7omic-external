use super::*;

fn fixture(address: usize) -> PlayerData {

    let now = Instant::now();
    PlayerData {
        key: PlayerKey { player_address: address, generation: 7 },
        user_id: Some(address as u64),
        address,
        character_address: address + 100,
        parts_generation: 12,
        name: format!("player_{address}"),
        display_name: format!("display_{address}"),
        health: 75.0,
        max_health: 100.0,
        forcefield: true,
        equipped_ability: Some("ability".into()),
        equipped_tool: Some("tool".into()),
        position: Some(Vec3 { x: 1.0, y: 2.0, z: 3.0 }),
        root_velocity: Some(Vec3 { x: 4.0, y: 5.0, z: 6.0 }),
        parts: HashMap::from([("Head".into(), Vec3 { x: 7.0, y: 8.0, z: 9.0 })]),
        part_addresses: HashMap::from([("Head".into(), address + 200)]),
        part_rotations: HashMap::from([("Head".into(), Default::default())]),
        part_sizes: HashMap::from([("Head".into(), Vec3 { x: 2.0, y: 2.0, z: 2.0 })]),
        updated_at_ms: 123,
        sample_time: Some(crate::services::players::SampleTime { id: 123, at: now, unix_ms: 123 }),
        sequence: 456,
        ..Default::default()
    }

}

fn baseline(players: &[PlayerData]) -> Vec<PlayerData> {

    players
        .iter()
        .cloned()
        .map(|mut player| {

            player.visible = None;
            player.part_visibility.clear();
            player

        })
        .collect()

}

#[test]
fn empty_snapshot_shares_the_same_allocation() {

    let players: Arc<[PlayerData]> = Arc::from([]);
    let output = unknown(&players);
    assert!(Arc::ptr_eq(&players, &output));
    assert!(output.is_empty());

}

#[test]
fn unknown_snapshot_shares_all_payload_and_freshness() {

    let players: Arc<[PlayerData]> = Arc::from([fixture(1), fixture(2)]);
    let expected = baseline(&players);
    let output = unknown(&players);
    assert!(Arc::ptr_eq(&players, &output));
    assert_eq!(output.as_ref(), expected.as_slice());

}

#[test]
fn known_visibility_detaches_before_clearing() {

    for visible in [false, true] {

        let mut player = fixture(1);
        player.visible = Some(visible);
        let players: Arc<[PlayerData]> = Arc::from([player]);
        let retained = players.clone();
        let expected = baseline(&players);
        let output = unknown(&players);
        assert!(!Arc::ptr_eq(&players, &output));
        assert_eq!(output.as_ref(), expected.as_slice());
        assert_eq!(retained[0].visible, Some(visible));

    }

}

#[test]
fn part_visibility_without_overall_visibility_is_cleared() {

    let mut player = fixture(1);
    player.part_visibility = HashMap::from([("Head".into(), false), ("Arm".into(), true)]);
    let players: Arc<[PlayerData]> = Arc::from([player]);
    let expected = baseline(&players);
    let output = unknown(&players);
    assert!(!Arc::ptr_eq(&players, &output));
    assert_eq!(output.as_ref(), expected.as_slice());
    assert_eq!(players[0].part_visibility.len(), 2);

}

#[test]
fn mixed_roster_preserves_order_and_all_other_fields() {

    let mut known = fixture(2);
    known.visible = Some(true);
    known.part_visibility.insert("Head".into(), true);
    let players: Arc<[PlayerData]> = Arc::from([fixture(1), known, fixture(3)]);
    let original = players.to_vec();
    let expected = baseline(&players);
    let output = unknown(&players);
    assert_eq!(output.as_ref(), expected.as_slice());
    assert_eq!(players.as_ref(), original.as_slice());

}

#[test]
fn repeated_clear_reuses_the_clean_result() {

    let mut player = fixture(1);
    player.visible = Some(false);
    let players: Arc<[PlayerData]> = Arc::from([player]);
    let first = unknown(&players);
    for _ in 0..32 {
        assert!(Arc::ptr_eq(&first, &unknown(&first)));
    }
    assert_eq!(players[0].visible, Some(false));

}

#[test]
fn retained_reader_does_not_change_with_the_next_motion() {

    let mut players: Arc<[PlayerData]> = Arc::from([fixture(1)]);
    let reader = unknown(&players);
    let previous = reader.to_vec();
    assert!(Arc::ptr_eq(&players, &reader));
    let player = &mut Arc::make_mut(&mut players)[0];
    player.position.as_mut().unwrap().x = 50.0;
    player.updated_at_ms += 1;
    player.sequence += 1;
    assert_eq!(reader.as_ref(), previous.as_slice());
    assert!(!Arc::ptr_eq(&players, &reader));
    assert_eq!(players[0].position.unwrap().x, 50.0);
    assert_eq!(reader[0].position.unwrap().x, 1.0);

}

#[test]
fn idle_preserves_geometry_status_and_shared_reader() {

    let now = Instant::now();
    let mut cache = VisibilityCache {
        published_at: Some(now),
        generation: 19,
        capability: VisibilityCapability::Ready,
        ..Default::default()
    };
    let players: Arc<[PlayerData]> = Arc::from([fixture(1)]);
    let (output, status) = cache.idle(&players, now);
    assert!(Arc::ptr_eq(&players, &output));
    assert_eq!(status.capability, VisibilityCapability::Ready);
    assert_eq!(status.generation, 19);
    assert_eq!(status.age_ms, Some(0));

}

fn check_player_sets(cache: &mut VisibilityCache, players: &[PlayerData]) {

    let ignored = players.iter().flat_map(|player| player.part_addresses.values().copied()).collect::<HashSet<_>>();
    let valid = players.iter().map(|player| player.key).collect::<HashSet<_>>();
    cache.refresh_players(players);
    assert_eq!(cache.ignored_parts, ignored);
    assert_eq!(cache.valid_players, valid);
    assert_eq!(cache.player_layout.len(), players.len());
    cache.player_visibility.retain(|key, _| cache.valid_players.contains(key));
    assert!(cache.player_visibility.keys().all(|key| valid.contains(key)));

}

fn capture(id: u64) -> crate::services::players::SampleTime {

    crate::services::players::SampleTime { id, at: Instant::now(), unix_ms: id }

}

#[test]
fn empty_layout_clears_cached_sets() {

    let mut cache = VisibilityCache::default();
    check_player_sets(&mut cache, &[]);
    check_player_sets(&mut cache, &[fixture(1), fixture(2)]);
    check_player_sets(&mut cache, &[]);
    assert!(cache.player_layout.is_empty());
    assert!(cache.ignored_parts.is_empty());
    assert!(cache.valid_players.is_empty());
    check_player_sets(&mut cache, &[]);

}

#[test]
fn motion_and_metadata_do_not_retain_or_replace_layouts() {

    let mut cache = VisibilityCache::default();
    let mut players: Arc<[PlayerData]> = Arc::from([fixture(1), fixture(2)]);
    check_player_sets(&mut cache, &players);
    let layout = cache.player_layout.clone();
    let storage = cache.player_layout.as_ptr();
    assert_eq!(Arc::strong_count(&players), 1);

    for frame in 1..=128 {

        let player = &mut Arc::make_mut(&mut players)[0];
        player.position = Some(Vec3 { x: frame as f32, y: 2.0, z: 3.0 });
        player.parts.insert("Head".into(), Vec3 { x: frame as f32, y: 8.0, z: 9.0 });
        player.name = format!("changed_{frame}");
        player.sample_time = Some(capture(frame));
        player.sequence = frame;
        check_player_sets(&mut cache, &players);
        assert_eq!(cache.player_layout, layout);
        assert_eq!(cache.player_layout.as_ptr(), storage);
        assert_eq!(Arc::strong_count(&players), 1);

    }

}

#[test]
fn part_generation_replaces_the_complete_ignored_union() {

    let mut cache = VisibilityCache::default();
    let mut players = vec![fixture(1), fixture(2)];
    check_player_sets(&mut cache, &players);
    players[0].part_addresses = HashMap::from([("Head".into(), 900), ("Arm".into(), 901)]);
    players[0].parts_generation += 1;
    check_player_sets(&mut cache, &players);
    assert!(!cache.ignored_parts.contains(&201));
    assert!(cache.ignored_parts.contains(&900));
    players[0].part_addresses.clear();
    players[0].parts_generation += 1;
    check_player_sets(&mut cache, &players);
    assert_eq!(cache.ignored_parts, HashSet::from([202]));

}

#[test]
fn respawn_and_character_replacement_invalidate_layout() {

    let mut cache = VisibilityCache::default();
    let mut players = vec![fixture(1)];
    check_player_sets(&mut cache, &players);
    players[0].key.generation += 1;
    players[0].part_addresses.insert("Head".into(), 800);
    check_player_sets(&mut cache, &players);
    assert_eq!(cache.ignored_parts, HashSet::from([800]));
    players[0].character_address += 1;
    players[0].part_addresses.insert("Head".into(), 801);
    check_player_sets(&mut cache, &players);
    assert_eq!(cache.ignored_parts, HashSet::from([801]));

}

#[test]
fn membership_reorder_and_shared_addresses_match_original_sets() {

    let mut cache = VisibilityCache::default();
    let mut players = vec![fixture(1), fixture(2), fixture(3)];
    players[1].part_addresses.insert("Head".into(), 201);
    check_player_sets(&mut cache, &players);
    players.swap(0, 2);
    check_player_sets(&mut cache, &players);
    players.pop();
    check_player_sets(&mut cache, &players);
    assert!(cache.ignored_parts.contains(&201));
    players[1] = fixture(4);
    check_player_sets(&mut cache, &players);
    assert!(!cache.ignored_parts.contains(&201));
    players.push(fixture(5));
    check_player_sets(&mut cache, &players);

}

#[test]
fn part_layout_cache_preserves_original_visibility_pruning() {

    let mut cache = VisibilityCache::default();
    let players = vec![fixture(1), fixture(2)];
    let removed = PlayerKey { player_address: 99, generation: 9 };
    for _ in 0..8 {

        cache
            .player_visibility
            .insert(players[0].key, PlayerVisibility { visible: Some(false), parts: HashMap::new() });
        cache
            .player_visibility
            .insert(removed, PlayerVisibility { visible: Some(true), parts: HashMap::new() });
        check_player_sets(&mut cache, &players);
        assert_eq!(cache.player_visibility.len(), 1);
        assert_eq!(cache.player_visibility[&players[0].key].visible, Some(false));

    }

}

#[test]
fn player_service_versions_address_edits_but_not_motion() {

    use crate::services::players::{PlayerMotionSample, PlayerService};

    let mut service = PlayerService::default();
    let mut cache = VisibilityCache::default();
    service.commit_roster(vec![fixture(1)], capture(1)).unwrap();
    let first = service.snapshot();
    check_player_sets(&mut cache, &first.players);
    let generation = first.players[0].parts_generation;
    service.commit_motion(
        &[PlayerMotionSample {
            key: first.players[0].key,
            character_address: first.players[0].character_address,
            parts_generation: generation,
            position: Some(Vec3 { x: 20.0, y: 2.0, z: 3.0 }),
            ..Default::default()
        }],
        capture(2),
    );
    let moved = service.snapshot();
    check_player_sets(&mut cache, &moved.players);
    assert_eq!(moved.players[0].parts_generation, generation);
    assert_eq!(moved.players[0].position.unwrap().x, 20.0);

    let mut discovered = fixture(1);
    discovered.part_addresses.insert("Arm".into(), 700);
    service.commit_roster(vec![discovered], capture(3)).unwrap();
    let changed = service.snapshot();
    assert_ne!(changed.players[0].parts_generation, generation);
    check_player_sets(&mut cache, &changed.players);
    assert!(cache.ignored_parts.contains(&700));
    assert_eq!(first.players[0].position.unwrap().x, 1.0);
    assert!(!first.players[0].part_addresses.contains_key("Arm"));

}

#[test]
fn clear_and_rejoin_replace_old_part_ownership() {

    use crate::services::players::PlayerService;

    let mut service = PlayerService::default();
    let mut cache = VisibilityCache::default();
    service.commit_roster(vec![fixture(1)], capture(1)).unwrap();
    let first = service.snapshot();
    check_player_sets(&mut cache, &first.players);
    service.clear(capture(2));
    check_player_sets(&mut cache, &service.snapshot().players);
    let mut replacement = fixture(1);
    replacement.part_addresses.insert("Head".into(), 900);
    service.commit_roster(vec![replacement], capture(3)).unwrap();
    let joined = service.snapshot();
    assert_ne!(joined.players[0].key, first.players[0].key);
    check_player_sets(&mut cache, &joined.players);
    assert_eq!(cache.ignored_parts, HashSet::from([900]));

}
