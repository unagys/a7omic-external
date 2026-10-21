use super::*;

fn matrix() -> Mat4 {

    Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -0.1, 0.0, 0.0, 1.0, 0.0],
    }

}

fn actor(address: usize, x: f32, z: f32) -> PlayerData {

    PlayerData {
        key: crate::services::players::PlayerKey { player_address: address, generation: 1 },
        health: 100.0,
        distance: 10.0,
        part_addresses: [("Torso".into(), address)].into(),
        parts: [("Torso".into(), Vec3 { x, y: 0.0, z })].into(),
        part_sizes: [("Torso".into(), Vec3 { x: 2.0, y: 2.0, z: 2.0 })].into(),
        part_rotations: [("Torso".into(), Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] })].into(),
        ..Default::default()
    }

}

fn settings() -> UniversalEspSettings {

    UniversalEspSettings { enabled: true, wallcheck: true, ..Default::default() }

}

#[test]
fn pose_worker_skips_offscreen_actors_and_already_sampled_parts() {

    let mut cache = ExactSceneCache::default();
    let (request, pending) = mpsc::sync_channel(1);
    cache.pose_request = request;
    cache.pose_bound = true;
    cache.frustum = Frustum::new(matrix());
    let mut players = [actor(1, 0.0, 10.0), actor(2, 50.0, 10.0), actor(3, 0.0, -10.0)];
    cache.request_pose(&players, None, &settings(), &[]);
    assert!(
        pending.try_recv().is_err(),
        "the shared pose must not be read a second time"
    );
    for player in &mut players {
        player.part_rotations.clear();
    }
    let mut preview = actor(4, 0.0, -10.0);
    preview.part_rotations.clear();
    cache.request_pose(&players, Some(&preview), &settings(), &[]);
    let PoseRequest::Scan(addresses) = pending.try_recv().unwrap() else {
        panic!("expected pose work");
    };
    let addresses = addresses.iter().copied().collect::<HashSet<_>>();
    assert_eq!(addresses, HashSet::from([1, 4]));

}

#[test]
fn camera_reentry_renders_from_the_shared_pose_without_losing_wall_depth() {

    let mut cache = ExactSceneCache::default();
    let players = [actor(1, 0.0, 10.0), actor(2, 0.0, -10.0), actor(3, 10.8, 10.0)];
    for address in 1..=3 {
        cache.part_assets.insert(address, (Some(PartAsset::Native(NativeShape::Block)), Instant::now()));
    }
    let walls = [VisibilityObb::fixture(
        90,
        91,
        true,
        true,
        None,
        Vec3 { x: 0.0, y: 0.0, z: 5.0 },
        Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        Vec3 { x: 30.0, y: 30.0, z: 1.0 },
    )];
    let mut view = matrix();
    let first = cache.build(&players, None, view, &walls, 1, &settings(), &[], None);
    assert_eq!(
        first.players,
        HashSet::from([players[0].key, players[2].key])
    );
    let depth = first.scene.unwrap().depth_meshes;
    assert!(!depth.is_empty());
    view.data[14] = -1.0;
    let turned = cache.build(&players, None, view, &walls, 1, &settings(), &[], None);
    assert_eq!(turned.players, HashSet::from([players[1].key]));
    assert!(Arc::ptr_eq(&depth, &turned.scene.unwrap().depth_meshes));
    view.data[14] = 1.0;
    let returned = cache.build(&players, None, view, &walls, 1, &settings(), &[], None);
    assert_eq!(returned.players, first.players);
    assert!(Arc::ptr_eq(&depth, &returned.scene.unwrap().depth_meshes));
    assert_eq!(cache.part_assets.len(), 3);
    assert!(
        cache.poses.is_empty(),
        "reentry must not wait for the dedicated pose worker"
    );

}
