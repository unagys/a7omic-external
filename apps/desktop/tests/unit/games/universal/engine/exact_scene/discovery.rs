use super::*;

fn fixture() -> PlayerData {

    PlayerData {
        key: PlayerKey { player_address: 100, generation: 1 },
        character_address: 200,
        parts_generation: 1,
        health: 100.0,
        distance: Some(10.0),
        part_addresses: HashMap::from([("Head".into(), 300)]),
        ..Default::default()
    }

}

fn settings() -> UniversalEspSettings {

    UniversalEspSettings {
        enabled: true,
        wallcheck: true,
        max_distance: 1000.0,
        render_bots: true,
        team_check: false,
        ..Default::default()
    }

}

fn cache() -> (ExactSceneCache, Receiver<AssetRequest>) {

    let (request, requests) = mpsc::channel();
    let (_assets, result) = mpsc::channel();
    let (pose_request, _poses) = mpsc::sync_channel(1);
    let (_results, pose_result) = mpsc::channel();
    (
        ExactSceneCache {
            request: Some(request),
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
            asset_bound: true,
            pose_bound: true,
        },
        requests,
    )

}

fn result(player: &PlayerData, id: Option<u64>, sampled_at: Instant) -> PartResult {

    PartResult {
        request: Arc::new(PartRequest {
            key: player.key,
            character: player.character_address,
            parts_generation: player.parts_generation,
            bot: player.bot,
            name: "Head".into(),
            address: player.part_addresses["Head"],
        }),
        asset: id.map(|id| PartAsset::Mesh { id, fit: assets::MeshFit::Bounds }),
        status: "mesh_part",
        sampled_at,
    }

}

#[test]
fn accepted_metadata_keeps_the_worker_read_start_and_original_load_request() {

    let player = fixture();
    let (mut cache, requests) = cache();
    let sampled_at = Instant::now();
    cache.next_part_scan = Some(sampled_at + part_rescan_delay);
    cache.apply_part(std::slice::from_ref(&player), &settings(), result(&player, Some(42), sampled_at));
    assert_eq!(cache.part_assets[&300].1, sampled_at);
    assert_eq!(cache.part_assets[&300].0.unwrap().id(), 42);
    assert!(cache.next_part_scan.is_none());
    assert!(cache.requested.contains(&42));
    assert!(matches!(requests.try_recv(), Ok(AssetRequest::Load { id: 42, character: 200 })));

}

#[test]
fn changed_player_character_generation_bot_name_or_address_rejects_the_result() {

    let original = fixture();
    for change in 0..7 {

        let mut current = original.clone();
        match change {

            0 => current.key.player_address += 1,
            1 => current.key.generation += 1,
            2 => current.character_address += 1,
            3 => current.parts_generation += 1,
            4 => current.bot = !current.bot,
            5 => {
                current.part_addresses.remove("Head");
            },
            _ => {
                current.part_addresses.insert("Head".into(), 400);
            },

        }
        let (mut cache, requests) = cache();
        cache.apply_part(&[current], &settings(), result(&original, Some(42), Instant::now()));
        assert!(cache.part_assets.is_empty());
        assert!(cache.requested.is_empty());
        assert!(requests.try_recv().is_err());
        assert_eq!(cache.last_scan, "idle");

    }
    let (mut cache, _) = cache();
    cache.apply_part(&[], &settings(), result(&original, Some(42), Instant::now()));
    assert!(cache.part_assets.is_empty());

}

#[test]
fn failed_metadata_retries_at_the_original_two_second_boundary() {

    let player = fixture();
    let (mut cache, requests) = cache();
    let sampled_at = Instant::now();
    cache.refresh_parts(std::slice::from_ref(&player));
    cache.apply_part(std::slice::from_ref(&player), &settings(), result(&player, None, sampled_at));
    assert!(requests.try_recv().is_err());
    assert!(cache.due_part(std::slice::from_ref(&player), &settings(), sampled_at + part_rescan_delay - Duration::from_nanos(1)).is_none());
    assert_eq!(cache.due_part(&[player], &settings(), sampled_at + part_rescan_delay), Some((200, "Head".into(), 300)));

}

#[test]
fn requested_and_retrying_meshes_keep_original_deduplication() {

    let player = fixture();
    let sampled_at = Instant::now();
    let (mut cache, requests) = cache();
    cache.requested.insert(42);
    cache.apply_part(std::slice::from_ref(&player), &settings(), result(&player, Some(42), sampled_at));
    assert!(requests.try_recv().is_err());
    cache.requested.clear();
    cache.retry_at.insert(42, sampled_at + asset_retry_delay);
    cache.apply_part(std::slice::from_ref(&player), &settings(), result(&player, Some(42), sampled_at));
    assert!(requests.try_recv().is_err());
    cache.apply_part(
        std::slice::from_ref(&player),
        &settings(),
        result(&player, Some(42), sampled_at + asset_retry_delay),
    );
    assert!(matches!(requests.try_recv(), Ok(AssetRequest::Load { id: 42, .. })));

}

#[test]
fn requests_one_wake_and_layout_change_cancels_pending_work() {

    let player = fixture();
    let (mut cache, requests) = cache();
    cache.refresh_parts(std::slice::from_ref(&player));
    cache.request_part(std::slice::from_ref(&player), &settings(), Some((200, "Head".into(), 300)));
    cache.request_part(std::slice::from_ref(&player), &settings(), Some((200, "Head".into(), 300)));
    assert!(matches!(requests.try_recv(), Ok(AssetRequest::Wake)));
    assert!(requests.try_recv().is_err());
    assert!(cache.parts.busy());
    cache.refresh_parts(&[]);
    assert!(!cache.parts.busy());

}

#[test]
fn stop_drop_and_disconnected_wake_release_pending_jobs() {

    let player = fixture();
    let (mut cache, requests) = cache();
    cache.request_part(std::slice::from_ref(&player), &settings(), Some((200, "Head".into(), 300)));
    let parts = cache.parts.clone();
    cache.stop_workers("stopped");
    assert!(!parts.busy());
    drop(cache);
    drop(requests);
    let (mut cache, _) = self::cache();
    cache.request_part(std::slice::from_ref(&player), &settings(), Some((200, "Head".into(), 300)));
    assert!(cache.request.is_none());
    assert!(!cache.parts.busy());
    let (mut cache, _requests) = self::cache();
    cache.request_part(std::slice::from_ref(&player), &settings(), Some((200, "Head".into(), 300)));
    let parts = cache.parts.clone();
    drop(cache);
    assert!(!parts.busy());

}

#[test]
fn changed_identity_drops_tagged_mapping_and_its_fresh_retry_clock() {

    let original = fixture();
    for change in 0..7 {

        let (mut cache, _requests) = cache();
        cache.refresh_parts(std::slice::from_ref(&original));
        let now = Instant::now();
        cache.apply_part(std::slice::from_ref(&original), &settings(), result(&original, Some(42), now));
        assert_eq!(cache.mapped_part(&original, "Head", 300).unwrap().id(), 42);
        let mut current = original.clone();
        match change {

            0 => current.key.player_address += 1,
            1 => current.key.generation += 1,
            2 => current.character_address += 1,
            3 => current.parts_generation += 1,
            4 => current.bot = !current.bot,
            5 => {

                current.parts_generation += 1;
                current.part_addresses = HashMap::from([("Torso".into(), 300)]);

            },
            _ => {

                current.parts_generation += 1;
                current.part_addresses.insert("Head".into(), 400);

            },

        }
        assert!(cache.mapped_part(&current, "Head", 300).is_none());
        cache.refresh_parts(std::slice::from_ref(&current));
        assert!(!cache.part_assets.contains_key(&300));
        assert!(!cache.part_owners.contains_key(&300));
        assert!(cache.due_part(std::slice::from_ref(&current), &settings(), now).is_some());

    }

}

#[test]
fn stable_and_reordered_rosters_preserve_owner_arc_mapping_and_timestamp() {

    let player = fixture();
    let mut other = fixture();
    other.key.player_address += 1;
    other.character_address += 1;
    other.part_addresses.insert("Head".into(), 400);
    let (mut cache, _requests) = cache();
    cache.refresh_parts(&[player.clone(), other.clone()]);
    let now = Instant::now();
    cache.apply_part(std::slice::from_ref(&player), &settings(), result(&player, Some(42), now));
    let owner = cache.part_owners[&300].clone();
    for players in [[player.clone(), other.clone()], [other.clone(), player.clone()]] {

        cache.refresh_parts(&players);
        assert!(Arc::ptr_eq(&owner, &cache.part_owners[&300]));
        assert_eq!(cache.part_assets[&300].1, now);
        assert_eq!(cache.mapped_part(&player, "Head", 300).unwrap().id(), 42);

    }

}

#[test]
fn missing_tags_alias_names_and_other_players_cannot_reuse_a_mapping() {

    let mut player = fixture();
    let (mut cache, _requests) = cache();
    cache
        .part_assets
        .insert(300, (Some(PartAsset::Mesh { id: 42, fit: assets::MeshFit::Bounds }), Instant::now()));
    assert!(cache.mapped_part(&player, "Head", 300).is_none());
    cache.refresh_parts(std::slice::from_ref(&player));
    assert!(cache.part_assets.is_empty());
    player.part_addresses.insert("Torso".into(), 300);
    cache.apply_part(std::slice::from_ref(&player), &settings(), result(&player, Some(42), Instant::now()));
    assert_eq!(cache.mapped_part(&player, "Head", 300).unwrap().id(), 42);
    assert!(cache.mapped_part(&player, "Torso", 300).is_none());
    let mut other = player.clone();
    other.key.player_address += 1;
    assert!(cache.mapped_part(&other, "Head", 300).is_none());

}

#[test]
fn owner_removal_prunes_mapping_even_when_another_avatar_keeps_the_address() {

    let original = fixture();
    let mut other = original.clone();
    other.key.player_address += 1;
    other.character_address += 1;
    let (mut cache, _requests) = cache();
    cache.refresh_parts(&[original.clone(), other.clone()]);
    cache.apply_part(std::slice::from_ref(&original), &settings(), result(&original, Some(42), Instant::now()));
    cache.refresh_parts(std::slice::from_ref(&other));
    assert!(cache.active_parts.contains(&300));
    assert!(!cache.part_assets.contains_key(&300));
    assert!(!cache.part_owners.contains_key(&300));
    cache.apply_part(std::slice::from_ref(&other), &settings(), result(&other, Some(7), Instant::now()));
    assert_eq!(cache.mapped_part(&other, "Head", 300).unwrap().id(), 7);
    assert!(cache.mapped_part(&original, "Head", 300).is_none());
    cache.refresh_parts(&[]);
    assert!(cache.part_assets.is_empty() && cache.part_owners.is_empty());

}

#[test]
fn failed_mapping_is_tagged_and_identity_change_releases_its_retry_delay() {

    let mut player = fixture();
    let (mut cache, _requests) = cache();
    cache.refresh_parts(std::slice::from_ref(&player));
    let now = Instant::now();
    cache.apply_part(std::slice::from_ref(&player), &settings(), result(&player, None, now));
    assert!(cache.part_owners[&300].matches(&player));
    assert!(cache.due_part(std::slice::from_ref(&player), &settings(), now).is_none());
    player.parts_generation += 1;
    cache.refresh_parts(std::slice::from_ref(&player));
    assert!(cache.part_assets.is_empty() && cache.part_owners.is_empty());
    assert_eq!(cache.due_part(&[player], &settings(), now), Some((200, "Head".into(), 300)));

}

#[test]
fn current_value_changes_keep_identity_mapping_without_new_discovery() {

    let mut player = fixture();
    let (mut cache, _requests) = cache();
    cache.refresh_parts(std::slice::from_ref(&player));
    let now = Instant::now();
    cache.apply_part(std::slice::from_ref(&player), &settings(), result(&player, Some(42), now));
    let owner = cache.part_owners[&300].clone();
    for frame in 0..128 {

        player.position = Some(Vec3 { x: frame as f32, y: 0.0, z: 0.0 });
        player.health = 100.0 - frame as f32;
        player.distance = Some(frame as f32);
        cache.refresh_parts(std::slice::from_ref(&player));
        assert!(Arc::ptr_eq(&owner, &cache.part_owners[&300]));
        assert_eq!(cache.mapped_part(&player, "Head", 300).unwrap().id(), 42);
        assert!(cache.due_part(std::slice::from_ref(&player), &settings(), now).is_none());

    }

}

#[test]
fn filtered_request_and_delayed_metadata_never_submit_map_or_load() {

    let original = fixture();
    let now = Instant::now();
    for filter in 0..10 {

        let mut player = original.clone();
        let mut settings = settings();
        match filter {

            0 => settings.enabled = false,
            1 => settings.wallcheck = false,
            2 => player.health = 0.0,
            3 => player.health = -1.0,
            4 => player.health = f32::NAN,
            5 => player.distance = None,
            6 => player.distance = Some(f32::NAN),
            7 => player.distance = Some(settings.max_distance + 1.0),
            8 => {

                player.teammate = true;
                settings.team_check = true;

            },
            _ => {

                player.bot = true;
                settings.render_bots = false;

            }

        }
        let (mut cache, requests) = cache();
        cache.next_part_scan = Some(now + part_rescan_delay);
        cache.request_part(std::slice::from_ref(&player), &settings, Some((200, "Head".into(), 300)));
        cache.apply_part(std::slice::from_ref(&player), &settings, result(&player, Some(42), now));
        assert!(!cache.parts.busy());
        assert!(cache.part_assets.is_empty());
        assert!(cache.part_owners.is_empty());
        assert!(cache.requested.is_empty());
        assert!(requests.try_recv().is_err());
        assert_eq!(cache.last_scan, "idle");
        assert_eq!(cache.next_part_scan, Some(now + part_rescan_delay));

    }

}

#[test]
fn eligibility_off_on_keeps_owned_mapping_and_original_retry_boundaries() {

    let mut player = fixture();
    let settings = settings();
    let now = Instant::now();
    let (mut cache, requests) = cache();
    cache.refresh_parts(std::slice::from_ref(&player));
    cache.refresh_part_players(std::slice::from_ref(&player), &settings);
    cache.apply_part(std::slice::from_ref(&player), &settings, result(&player, Some(42), now));
    assert!(matches!(requests.try_recv(), Ok(AssetRequest::Load { id: 42, .. })));
    let owner = cache.part_owners[&300].clone();
    cache.requested.clear();
    cache.retry_at.insert(42, now + asset_retry_delay);
    player.health = 0.0;
    cache.refresh_part_players(std::slice::from_ref(&player), &settings);
    assert!(cache.due_part(std::slice::from_ref(&player), &settings, now + part_rescan_delay).is_none());
    assert!(Arc::ptr_eq(&owner, &cache.part_owners[&300]));
    assert_eq!(cache.part_assets[&300].1, now);
    assert_eq!(cache.retry_at[&42], now + asset_retry_delay);
    player.health = 100.0;
    cache.refresh_part_players(std::slice::from_ref(&player), &settings);
    assert!(cache.due_part(std::slice::from_ref(&player), &settings, now + part_rescan_delay - Duration::from_nanos(1)).is_none());
    assert_eq!(cache.due_part(std::slice::from_ref(&player), &settings, now + part_rescan_delay), Some((200, "Head".into(), 300)));
    cache.apply_part(std::slice::from_ref(&player), &settings, result(&player, Some(42), now + part_rescan_delay));
    assert!(requests.try_recv().is_err());
    assert_eq!(cache.retry_at[&42], now + asset_retry_delay);

}

#[test]
fn membership_cancels_pending_discovery_without_an_extra_wake_or_pose_reset() {

    let mut player = fixture();
    let settings = settings();
    let (mut cache, requests) = cache();
    cache.refresh_parts(std::slice::from_ref(&player));
    cache.refresh_part_players(std::slice::from_ref(&player), &settings);
    let pose_layout = cache.pose_layout.clone();
    cache.pose_pending = true;
    cache.request_part(std::slice::from_ref(&player), &settings, Some((200, "Head".into(), 300)));
    assert!(cache.parts.busy());
    for _ in 0..64 {

        player.health = 0.0;
        cache.refresh_part_players(std::slice::from_ref(&player), &settings);
        assert!(!cache.parts.busy());
        assert!(cache.pose_pending);
        assert!(Arc::ptr_eq(&pose_layout, &cache.pose_layout));
        player.health = 100.0;
        cache.refresh_part_players(std::slice::from_ref(&player), &settings);
        cache.request_part(std::slice::from_ref(&player), &settings, Some((200, "Head".into(), 300)));
        assert!(cache.parts.busy());

    }
    assert!(matches!(requests.try_recv(), Ok(AssetRequest::Wake)));
    assert!(requests.try_recv().is_err());
    player.health = 0.0;
    cache.refresh_part_players(std::slice::from_ref(&player), &settings);
    cache.poll_parts(std::slice::from_ref(&player), &settings);
    assert!(!cache.parts.busy());
    assert!(cache.part_assets.is_empty());
    assert!(cache.requested.is_empty());

}
