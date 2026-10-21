use super::*;

impl Default for ExactSceneCache {
    fn default() -> Self {

        let (request, requests) = mpsc::channel();
        let (results, result) = mpsc::channel();
        let (pose_request, pose_requests) = mpsc::sync_channel(1);
        let (pose_results, pose_result) = mpsc::channel();
        let parts = Arc::new(PartQueue::default());
        let asset_parts = parts.clone();

        let asset_started = thread::Builder::new()
            .name("fatomic-mesh-assets".to_string())
            .spawn(move || asset_worker(requests, results, asset_parts))
            .is_ok();
        let pose_started = thread::Builder::new()
            .name("fatomic-avatar-pose".to_string())
            .spawn(move || pose_worker(pose_requests, pose_results))
            .is_ok();

        let workers_started = asset_started && pose_started;
        let last_error = match (asset_started, pose_started) {

            (true, true) => "",
            (false, true) => "mesh asset worker failed to start",
            (true, false) => "avatar pose worker failed to start",
            (false, false) => "mesh asset and avatar pose workers failed to start",

        };
        Self {
            request: workers_started.then_some(request),
            result,
            pose_request: workers_started.then_some(pose_request),
            pose_result,

            requested: HashSet::new(),
            retry_at: HashMap::new(),
            assets: HashMap::new(),
            part_assets: HashMap::new(),
            part_owners: HashMap::new(),
            parts,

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
            last_error: last_error.to_string(),

            asset_bound: false,
            pose_bound: false,
        }

    }
}
