use super::*;
use crate::shared::math::Vec3;

fn sample_time(id: u64) -> SampleTime {

    SampleTime { id, at: std::time::Instant::now(), unix_ms: id }

}

fn player(address: usize, character: usize) -> PlayerSnapshot {

    PlayerSnapshot {
        key: PlayerKey { player_address: address, generation: 0 },
        character_address: character,
        name: format!("player-{address}"),
        display_name: format!("Player {address}"),
        part_addresses: HashMap::from([("HumanoidRootPart".to_string(), character + 1)]),
        parts: HashMap::from([("HumanoidRootPart".to_string(), Vec3::default())]),
        ..Default::default()
    }

}

fn motion(target: &PlayerMotionTarget, position: Vec3) -> PlayerMotionSample {

    PlayerMotionSample {
        key: target.key,
        character_address: target.character_address,
        parts_generation: target.parts_generation,
        position: Some(position),
        parts: HashMap::from([(
            "HumanoidRootPart".to_string(),
            PlayerPartMotion { position: Some(position), rotation: None },
        )]),
        ..Default::default()
    }

}

#[test]
fn accepted_roster_publishes_the_same_order_keys_and_layout_to_motion() {

    let mut service = PlayerService::default();
    let mut bot = player(20, 200);
    bot.bot = true;
    service.commit_roster(vec![bot, player(10, 100)], sample_time(1)).unwrap();
    let roster = service.snapshot();
    let layout = service.motion_snapshot();

    assert_eq!(layout.players.len(), roster.players.len());
    for (target, player) in layout.players.iter().zip(roster.players.iter()) {
        assert_eq!(target, &PlayerMotionTarget::from(player));
    }
    assert_eq!(layout.players[0].key.player_address, 10);
    assert!(layout.players[1].bot);

}

#[test]
fn retained_motion_requests_do_not_copy_the_live_player_payload_on_publication() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let first = service.motion_snapshot();
    let pending = service.motion_snapshot();
    let players = Arc::as_ptr(&service.snapshot.players);
    assert_eq!(Arc::strong_count(&service.snapshot.players), 1);
    assert!(Arc::ptr_eq(&first.players, &pending.players));
    for tick in 2..102 {

        let position = Vec3 { x: tick as f32, y: 0.0, z: 0.0 };
        service.commit_motion(&[motion(&first.players[0], position)], sample_time(tick));
        assert_eq!(Arc::strong_count(&service.snapshot.players), 1);
        assert!(std::ptr::eq(Arc::as_ptr(&service.snapshot.players), players));
        assert!(Arc::ptr_eq(&first.players, &service.motion_snapshot().players));
        assert_eq!(service.snapshot.players[0].position, Some(position));
        assert_eq!(service.snapshot.sample_time, Some(service.snapshot.players[0].sample_time.unwrap()));
        assert_eq!(service.sequence, tick);

    }
    assert_eq!(first.players[0].part_addresses["HumanoidRootPart"], 101);

}

#[test]
fn real_snapshot_readers_still_keep_an_immutable_generation() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let layout = service.motion_snapshot();
    let reader = service.snapshot();
    let original = reader.players[0].clone();
    let position = Vec3 { x: 5.0, y: 6.0, z: 7.0 };
    service.commit_motion(&[motion(&layout.players[0], position)], sample_time(2));
    let current = service.snapshot();

    assert!(!Arc::ptr_eq(&reader.players, &current.players));
    assert_eq!(reader.players[0], original);
    assert_eq!(reader.sequence, 1);
    assert_eq!(current.players[0].position, Some(position));
    assert!(Arc::ptr_eq(&layout.players, &service.motion_snapshot().players));

}

#[test]
fn unchanged_layouts_survive_roster_reordering_and_fresh_metadata() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(20, 200), player(10, 100)], sample_time(1)).unwrap();
    let old = service.motion_snapshot();
    for id in 2..52 {

        let mut first = player(10, 100);
        first.health = id as f32;
        first.position = Some(Vec3 { x: id as f32, y: 0.0, z: 0.0 });
        let roster = if id % 2 == 0 {
            vec![first, player(20, 200)]
        } else {
            vec![player(20, 200), first]
        };
        let capture = sample_time(id);
        service.commit_roster(roster, capture).unwrap();
        assert!(Arc::ptr_eq(&old.players, &service.motion_snapshot().players));
        assert_eq!(service.snapshot.players[0].health, id as f32);
        assert_eq!(service.snapshot.players[0].sample_time, Some(capture));

    }

}

#[test]
fn replacement_layout_is_published_without_mutating_or_accepting_old_requests() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let old = service.motion_snapshot();
    let old_target = old.players[0].clone();
    for (id, next) in [(2, player(10, 100)), (3, player(10, 200))] {

        let mut next = next;
        next.part_addresses.insert("Head".to_string(), next.character_address + 2);
        next.bot = true;
        service.commit_roster(vec![next], sample_time(id)).unwrap();
        let before = service.snapshot();
        let sequence = service.sequence;
        let position = Vec3 { x: 90.0, y: 0.0, z: 0.0 };
        service.commit_motion(&[motion(&old_target, position)], sample_time(id + 10));
        assert_eq!(service.sequence, sequence);
        assert!(Arc::ptr_eq(&before.players, &service.snapshot().players));
        assert_eq!(old.players[0], old_target);
        let current = service.motion_snapshot();
        assert_ne!(current.players[0].parts_generation, old_target.parts_generation);
        assert!(current.players[0].bot);
        assert_eq!(current.players[0].part_addresses["Head"], current.players[0].character_address + 2);

    }

}

#[test]
fn removed_players_and_clear_leave_old_layouts_immutable_and_reject_their_samples() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100), player(20, 200)], sample_time(1)).unwrap();
    let old = service.motion_snapshot();
    service.commit_roster(vec![player(20, 200)], sample_time(2)).unwrap();
    let sequence = service.sequence;
    service.commit_motion(&[motion(&old.players[0], Vec3::default())], sample_time(3));
    assert_eq!(service.sequence, sequence);
    assert_eq!(service.motion_snapshot().players.len(), 1);
    service.clear(sample_time(4));
    assert!(service.motion_snapshot().players.is_empty());
    assert_eq!(old.players.len(), 2);
    service.commit_motion(&[motion(&old.players[1], Vec3::default())], sample_time(5));
    assert!(service.snapshot().players.is_empty());
    assert!(service.motion_snapshot().players.is_empty());

}

#[test]
fn stale_invalid_and_exhausted_rosters_do_not_replace_motion_layouts() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(5)).unwrap();
    let old = service.motion_snapshot();
    service.commit_roster(vec![player(20, 200)], sample_time(4)).unwrap();
    assert!(Arc::ptr_eq(&old.players, &service.motion_snapshot().players));
    assert!(service.commit_roster(vec![player(0, 200)], sample_time(6)).is_err());
    assert!(Arc::ptr_eq(&old.players, &service.motion_snapshot().players));
    assert!(service.commit_roster(vec![player(10, 100), player(10, 200)], sample_time(7)).is_err());
    assert!(Arc::ptr_eq(&old.players, &service.motion_snapshot().players));
    service.generation = u64::MAX;
    assert!(service.commit_roster(vec![player(10, 200)], sample_time(8)).is_err());
    assert!(Arc::ptr_eq(&old.players, &service.motion_snapshot().players));

}

#[test]
fn metadata_and_freshness_changes_publish_layouts_without_reusing_live_values() {

    let mut service = PlayerService::default();
    service.commit_roster(vec![player(10, 100)], sample_time(1)).unwrap();
    let old = service.motion_snapshot();
    let mut next = player(10, 100);
    next.bot = true;
    next.health = 15.0;
    next.position = Some(Vec3 { x: 7.0, y: 0.0, z: 0.0 });
    service.commit_roster(vec![next], sample_time(2)).unwrap();
    let current = service.motion_snapshot();
    assert!(!Arc::ptr_eq(&old.players, &current.players));
    assert_eq!(old.players[0].key, current.players[0].key);
    assert!(!old.players[0].bot);
    assert!(current.players[0].bot);
    assert_eq!(service.snapshot().players[0].health, 15.0);
    service.commit_roster(Vec::new(), sample_time(3)).unwrap();
    assert!(service.motion_snapshot().players.is_empty());

}
