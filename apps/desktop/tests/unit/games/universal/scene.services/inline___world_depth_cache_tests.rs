use super::*;

fn wall(address: usize, mesh_id: Option<u64>) -> VisibilityObb {

    VisibilityObb::fixture(
        address,
        address + 1,
        true,
        mesh_id.is_none(),
        mesh_id,
        Vec3::default(),
        Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
        Vec3 { x: 8.0, y: 6.0, z: 1.0 },
    )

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
fn changes_to_ignored_geometry_preserve_the_uploaded_depth() {

    let mut cache = ExactSceneCache::default();
    let mut parts = [wall(41, None), wall(42, None)];
    let first = cache.world_depth(&parts, 7, Arc::from([42]));
    parts[1].position.x = 10.0;
    let next = cache.world_depth(&parts, 8, Arc::from([42]));
    assert!(Arc::ptr_eq(&first, &next));
    assert_eq!(cache.world_depth_generation, Some(8));

}

#[test]
fn moving_one_world_part_preserves_other_depth_chunks() {

    let mut cache = ExactSceneCache::default();
    let mut parts = (0..128).map(|index| wall(100 + index, None)).collect::<Vec<_>>();
    let first = cache.world_depth(&parts, 1, Arc::from([]));
    assert_eq!(first.len(), 2);
    parts[127].position.x = 10.0;
    let next = cache.world_depth(&parts, 2, Arc::from([]));
    assert_eq!(next.len(), 2);
    assert!(Arc::ptr_eq(&first[0].vertices, &next[0].vertices));
    assert!(!Arc::ptr_eq(&first[1].vertices, &next[1].vertices));
    assert_eq!(
        first.iter().map(|mesh| mesh.indices.len()).sum::<usize>(),
        next.iter().map(|mesh| mesh.indices.len()).sum::<usize>()
    );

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
fn missing_world_meshes_wait_for_exact_assets_before_occluding() {

    let mut cache = ExactSceneCache::default();
    let (request, requests) = mpsc::channel();
    cache.request = request;
    let parts = [wall(41, Some(11)), wall(42, Some(12))];
    let first = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(first.is_empty());
    assert!(matches!(
        requests.try_recv(),
        Ok(AssetRequest::Load {
            id: 11,
            character: 41
        })
    ));
    let next = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(Arc::ptr_eq(&first, &next));
    assert!(matches!(
        requests.try_recv(),
        Ok(AssetRequest::Load {
            id: 12,
            character: 42
        })
    ));
    assert_eq!(cache.requested.len(), 2);

}

#[test]
fn one_world_depth_call_fills_asset_capacity_without_duplicate_requests() {

    let mut cache = ExactSceneCache::world_cache();
    let (request, requests) = mpsc::channel();
    cache.request = request;
    let parts = (0_usize..9).map(|index| wall(41 + index, Some(11 + index as u64))).collect::<Vec<_>>();

    assert!(cache.world_depth(&parts, 1, Arc::from([])).is_empty());
    assert_eq!(
        requests
            .try_iter()
            .map(|request| match request {
                AssetRequest::Load { id, .. } => id,
                AssetRequest::Bind(_) => panic!("world cache must not bind through this channel"),
            })
            .collect::<Vec<_>>(),
        (11_u64..19).collect::<Vec<_>>()
    );
    assert_eq!(cache.requested.len(), __max_world_asset_requests);

    assert!(cache.world_depth(&parts, 1, Arc::from([])).is_empty());
    assert!(requests.try_recv().is_err());
    assert_eq!(cache.requested.len(), __max_world_asset_requests);

}

#[test]
fn exhausted_world_asset_candidates_wait_for_a_due_retry() {

    let mut cache = ExactSceneCache::world_cache();
    let (request, requests) = mpsc::channel();
    cache.request = request;
    let parts = [wall(41, Some(11))];
    cache.retry_at.insert(11, Instant::now() + Duration::from_secs(60));

    assert!(cache.world_depth(&parts, 1, Arc::from([])).is_empty());
    assert_eq!(cache.world_asset_cursor, 1);
    for _ in 0..16 {
        cache.world_depth(&parts, 1, Arc::from([]));
    }
    assert_eq!(cache.world_asset_cursor, 1);
    assert!(requests.try_recv().is_err());

    cache.retry_at.insert(11, Instant::now() - Duration::from_millis(1));
    cache.world_depth(&parts, 1, Arc::from([]));

    assert!(matches!(
        requests.try_recv(),
        Ok(AssetRequest::Load {
            id: 11,
            character: 41
        })
    ));

}

#[test]
fn unresolved_foliage_cannot_turn_its_empty_bounds_into_a_wall() {

    let mut cache = ExactSceneCache::world_cache();
    let (request, requests) = mpsc::channel();
    cache.request = request;
    let mut foliage = wall(42, Some(430327350));
    foliage.size = Vec3 { x: 270.94516, y: 202.37329, z: 316.99554 };
    let parts = [wall(41, None), foliage];
    let depth = cache.world_depth(&parts, 1, Arc::from([]));

    assert_eq!(depth.len(), 1);
    assert_eq!(
        depth[0].vertices.len(),
        8,
        "an unavailable tree mesh must not fill visible generators and pallets through a solid bounding box"
    );
    assert_eq!(
        depth[0].indices.len(),
        36,
        "the real block wall must remain"
    );
    assert!(matches!(
        requests.try_recv(),
        Ok(AssetRequest::Load {
            id: 430327350,
            character: 42
        })
    ));

}

#[test]
fn unavailable_union_geometry_cannot_invent_occlusion_surfaces() {

    let mut part = wall(41, None);
    part.native_shape = None;
    part.position.x = 20.0;
    part.rotation.data = [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0];
    let mut cache = ExactSceneCache::world_cache();
    let depth = cache.world_depth(&[part], 1, Arc::from([]));
    assert!(depth.is_empty());
    assert!(cache.world_depth(&[part], 1, Arc::from([41])).is_empty());

}

#[test]
fn unrelated_assets_preserve_the_uploaded_depth() {

    let mut cache = ExactSceneCache::default();
    let parts = [wall(41, None)];
    let first = cache.world_depth(&parts, 7, Arc::from([]));
    let storage = cache.world_depth_geometry.as_ptr();
    cache.asset_generation += 1;
    let next = cache.world_depth(&parts, 7, Arc::from([]));
    assert!(Arc::ptr_eq(&first, &next));
    assert_eq!(cache.world_depth_geometry.as_ptr(), storage);
    assert_eq!(cache.world_depth_asset_generation, cache.asset_generation);

}

#[test]
fn an_arriving_asset_only_rebuilds_its_depth_chunk() {

    let mut cache = ExactSceneCache::world_cache();
    let (results, result) = mpsc::channel();
    cache.result = result;
    let mut parts = (0..128).map(|index| wall(100 + index, None)).collect::<Vec<_>>();
    parts[127] = wall(227, Some(11));
    let first = cache.world_depth(&parts, 1, Arc::from([]));
    let full = cache.full_world_depth();
    cache.requested.insert(11);
    results.send(AssetResult { id: 11, mesh: Ok(Arc::new(native_asset(NativeShape::Ball))) }).unwrap();
    let next = cache.world_depth(&parts, 1, Arc::from([]));
    assert!(Arc::ptr_eq(&first[0].vertices, &next[0].vertices));
    assert!(!Arc::ptr_eq(&first[1].vertices, &next[1].vertices));
    assert!(next[1].indices.len() > first[1].indices.len());
    assert!(!Arc::ptr_eq(&full, &cache.full_world_depth()));
    assert!(Arc::ptr_eq(
        &next,
        &cache.world_depth(&parts, 1, Arc::from([]))
    ));

}

#[test]
fn changing_scope_releases_assets_and_discards_late_results() {

    let mut cache = ExactSceneCache::world_cache();
    let (results, result) = mpsc::channel();
    cache.result = result;
    cache.world_depth(&[wall(41, Some(11))], 1, Arc::from([]));
    let mesh = Arc::new(native_asset(NativeShape::Ball));
    cache.requested.insert(11);
    results.send(AssetResult { id: 11, mesh: Ok(mesh) }).unwrap();
    cache.poll_assets();
    let retained = Arc::downgrade(&cache.depth_assets.get(&11).unwrap().vertices);
    assert!(retained.upgrade().is_some());
    cache.requested.insert(12);
    results.send(AssetResult { id: 12, mesh: Ok(Arc::new(native_asset(NativeShape::Ball))) }).unwrap();
    cache.clear_world_depth();
    cache.poll_assets();
    assert!(retained.upgrade().is_none());
    assert!(cache.assets.is_empty());
    assert!(cache.depth_assets.is_empty());
    assert!(cache.requested.is_empty());

}

#[test]
fn disappearing_parts_release_only_unused_assets() {

    let mut cache = ExactSceneCache::default();
    let (results, result) = mpsc::channel();
    cache.result = result;
    let parts = [wall(41, Some(11)), wall(42, Some(12))];
    cache.world_depth(&parts, 1, Arc::from([42]));
    cache
        .part_assets
        .insert(51, (Some(PartAsset::Mesh { id: 13, fit: MeshFit::Bounds }), Instant::now()));
    let mut retained = Vec::new();
    for id in [11, 12, 13, 14] {

        let asset = Arc::new(native_asset(NativeShape::Ball));
        retained.push(Arc::downgrade(&asset));
        cache.requested.insert(id);
        results.send(AssetResult { id, mesh: Ok(asset) }).unwrap();

    }
    cache.poll_assets();
    let original = cache.world_depth(&parts, 1, Arc::from([42]));
    cache.world_depth(&parts, 2, Arc::from([42]));
    assert!(
        retained[3].upgrade().is_none(),
        "unused mesh survived a geometry update"
    );
    assert!((0..3).all(|index| retained[index].upgrade().is_some()));
    assert!(!cache.depth_assets.contains_key(&14));
    assert!(Arc::ptr_eq(&original, &cache.world_depth));
    assert!(
        cache.full_world_depth().len() > original.len(),
        "marker blockers still need exact wall depth"
    );
    cache.world_depth(&[parts[1]], 3, Arc::from([42]));
    assert!(retained[0].upgrade().is_none());
    assert!(retained[1].upgrade().is_some());
    assert!(retained[2].upgrade().is_some());

}

#[test]
fn world_cache_releases_unused_vertex_attributes() {

    let mut cache = ExactSceneCache::world_cache();
    let (results, result) = mpsc::channel();
    cache.result = result;
    let parts = [wall(41, Some(11))];
    cache.world_depth(&parts, 1, Arc::from([]));
    let mut asset = native_asset(NativeShape::Ball);
    asset.vertices = asset.vertices.to_vec().into();
    let full_vertices = Arc::downgrade(&asset.vertices);
    let vertex_count = asset.vertices.len();
    let indices = Arc::clone(&asset.indices);
    cache.requested.insert(11);
    results.send(AssetResult { id: 11, mesh: Ok(Arc::new(asset)) }).unwrap();
    let depth = cache.world_depth(&parts, 1, Arc::from([]));
    assert_eq!(depth.len(), 1);
    assert_eq!(depth[0].vertices.len(), vertex_count);
    assert_eq!(depth[0].indices.as_ref(), indices.as_ref());
    assert!(
        full_vertices.upgrade().is_none(),
        "wall depth retained unused skinning and normal attributes"
    );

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
    assert!(
        visible[0]
            .vertices
            .iter()
            .all(|vertex| vertex.z.abs() <= 0.0051)
    );
    let ignored = cache.world_depth(&[part], 1, Arc::from([41]));
    assert!(ignored.is_empty());

}

#[test]
fn character_depth_restores_marker_blockers_without_rebuilding_map_meshes() {

    let mut cache = ExactSceneCache::default();
    let mut parts = [wall(41, None), wall(42, None)];
    let map = cache.world_depth(&parts, 1, Arc::from([42]));
    let full = cache.full_world_depth();
    assert_eq!(map.len(), 1);
    assert_eq!(full.len(), 2);
    assert!(Arc::ptr_eq(&map[0].vertices, &full[0].vertices));
    assert!(Arc::ptr_eq(&full, &cache.full_world_depth()));
    parts[1].position.x = 10.0;
    let next_map = cache.world_depth(&parts, 2, Arc::from([42]));
    let next_full = cache.full_world_depth();
    assert!(Arc::ptr_eq(&map, &next_map));
    assert!(!Arc::ptr_eq(&full[1].vertices, &next_full[1].vertices));
    cache.world_depth(&parts, 2, Arc::from([]));
    let restored = cache.full_world_depth();
    assert_eq!(restored.len(), 1);
    assert!(Arc::ptr_eq(&restored, &cache.world_depth));
    cache.clear_world_depth();
    assert!(cache.full_world_depth().is_empty());

}
