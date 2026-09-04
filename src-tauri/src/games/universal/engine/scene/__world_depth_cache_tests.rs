use super::*;

fn wall(address: usize, mesh_id: Option<u64>) -> VisibilityObb {

    VisibilityObb::fixture(address, address + 1, true, mesh_id.is_none(), mesh_id, Vec3::default(),
        Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        Vec3 { x: 8.0, y: 6.0, z: 1.0 })

}

#[test]
fn an_unchanged_world_reuses_its_filtered_geometry_and_depth() {

    let mut cache = ExactSceneCache::default();
    let parts = [wall(41, None)];
    let first = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(!first.is_empty());
    let storage = cache.world_depth_geometry.as_ptr();
    for _ in 0..8 {
        let repeated = cache.world_depth(&parts, 7, Arc::from([]));
        assert!(Arc::ptr_eq(&first, &repeated));
        assert_eq!(cache.world_depth_geometry.as_ptr(), storage);
    }

}

#[test]
fn changing_an_ignored_part_rebuilds_depth_without_a_new_world_generation() {

    let mut cache = ExactSceneCache::default();
    let parts = [wall(41, None)];
    let visible = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(!visible.is_empty());
    let ignored = cache.world_depth(&parts, 7, Arc::from([41]));
    assert!(ignored.is_empty());
    assert!(cache.world_depth_geometry.is_empty());
    let restored = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(!restored.is_empty());
    assert!(!Arc::ptr_eq(&visible, &restored));

}

#[test]
fn a_new_world_generation_replaces_cached_geometry() {

    let mut cache = ExactSceneCache::default();
    let first = cache.world_depth(&[wall(41, None)], 7, Arc::from([]));
    let mut moved = wall(42, None);
    moved.position.x = 10.0;
    let next = cache.world_depth(&[moved], 8, Arc::from([]));
    assert!(!Arc::ptr_eq(&first, &next));
    assert_eq!(cache.world_depth_geometry[0].address(), 42);
    assert_eq!(cache.world_depth_geometry[0].position.x, 10.0);

}

#[test]
fn a_cached_world_keeps_requesting_missing_meshes_without_box_fallbacks() {

    let mut cache = ExactSceneCache::default();
    let (request, requests) = mpsc::channel();
    cache.request = request;
    let parts = [wall(41, Some(11)), wall(42, Some(12))];
    let first = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(first.is_empty());
    assert!(matches!(requests.try_recv(), Ok(AssetRequest::Load { id: 11, character: 41 })));
    let next = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(Arc::ptr_eq(&first, &next));
    assert!(matches!(requests.try_recv(), Ok(AssetRequest::Load { id: 12, character: 42 })));
    assert_eq!(cache.requested.len(), 2);

}

#[test]
fn an_asset_generation_change_invalidates_the_depth_cache() {

    let mut cache = ExactSceneCache::default();
    let parts = [wall(41, None)];
    let first = cache.world_depth(&parts, 7, Arc::from([]));
    let storage = cache.world_depth_geometry.as_ptr();
    cache.asset_generation += 1;
    let next = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(!Arc::ptr_eq(&first, &next));
    assert_eq!(cache.world_depth_geometry.as_ptr(), storage);
    assert_eq!(cache.world_depth_asset_generation, cache.asset_generation);

}

#[test]
fn a_new_scope_cannot_reuse_an_equal_geometry_generation_from_the_old_scope() {

    let mut cache = ExactSceneCache::world_cache();
    let first = cache.world_depth(&[wall(41, None)], 1, Arc::from([]));
    cache.clear_world_depth();
    assert!(cache.world_depth.is_empty());
    assert!(cache.world_depth_geometry.is_empty());
    let next = cache.world_depth(&[wall(42, None)], 1, Arc::from([]));
    assert!(!Arc::ptr_eq(&first, &next));
    assert_eq!(cache.world_depth_geometry[0].address(), 42);

}

#[test]
fn thin_and_moving_visual_parts_still_provide_exact_depth() {

    let mut cache = ExactSceneCache::world_cache();
    let mut part = wall(41, None);
    part.anchored = false;
    part.size.z = 0.01;
    let visible = cache.world_depth(&[part], 1, Arc::from([]));
    assert_eq!(visible.len(), 1);
    assert!(visible[0].vertices.iter().all(|vertex| vertex.z.abs() <= 0.0051));
    let ignored = cache.world_depth(&[part], 1, Arc::from([41]));
    assert!(ignored.is_empty());

}
