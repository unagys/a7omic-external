use super::*;

impl Default for ExactSceneCache {
    fn default() -> Self {
        let (request, requests) = mpsc::channel();
        let (results, result) = mpsc::channel();
        let (pose_request, pose_requests) = mpsc::sync_channel(1);
        let (pose_results, pose_result) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("fatomic-mesh-assets".to_string())
            .spawn(move || asset_worker(requests, results));
        let _ = thread::Builder::new()
            .name("fatomic-avatar-pose".to_string())
            .spawn(move || pose_worker(pose_requests, pose_results));
        Self {
            request,
            result,
            pose_request,
            pose_result,
            requested: HashSet::new(),
            retry_at: HashMap::new(),
            assets: HashMap::new(),
            part_assets: HashMap::new(),
            poses: HashMap::new(),
            pose_pending: false,
            depth_generation: 0,
            depth: Arc::from([]),
            last_scan: "idle",
            last_error: String::new(),
            asset_bound: false,
            pose_bound: false,
        }
    }
}
