use super::*;

impl Default for ExactSceneCache {
    fn default() -> Self {

        Self::create(true)

    }
}

impl ExactSceneCache {
    pub(in crate::games::universal::engine) fn world_cache() -> Self {

        Self::create(false)

    }

    fn create(with_pose: bool) -> Self {

        let (request, requests) = mpsc::channel();
        let (results, result) = mpsc::channel();
        let (pose_request, pose_requests) = mpsc::sync_channel(1);
        let (pose_results, pose_result) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("a7omic-mesh-assets".to_string())
            .spawn(move || asset_worker(requests, results));
        if with_pose {
            let _ = thread::Builder::new()
                .name("a7omic-avatar-pose".to_string())
                .spawn(move || pose_worker(pose_requests, pose_results));
        }
        Self {
            request,
            result,
            pose_request,
            pose_result,
            requested: HashSet::new(),
            retry_at: HashMap::new(),
            assets: HashMap::new(),
            depth_vertices: HashMap::new(),
            asset_generation: 0,
            part_assets: HashMap::new(),
            poses: HashMap::new(),
            pose_pending: false,
            depth_generation: 0,
            depth: Arc::from([]),
            world_depth_generation: None,
            world_depth_asset_generation: 0,
            world_depth_ignored: Arc::from([]),
            world_depth_geometry: Vec::new(),
            world_depth: Arc::from([]),
            last_scan: "idle",
            last_error: String::new(),
            asset_bound: false,
            pose_bound: false,
        }

    }
}
