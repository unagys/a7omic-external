#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use super::mesh_asset::MeshAsset;
use super::{PlayerData, VisibilityObb};
use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::Instance;
use crate::services::players::PlayerKey;
use crate::settings::UniversalEspSettings;
use crate::shared::esp_preview_scene::EspPreviewAvatarCapture;
use crate::shared::frame::{DepthMesh, ExactScene};
use crate::shared::math::{Mat3, Mat4, Vec3};

const asset_retry_delay: Duration = Duration::from_secs(30);
const part_rescan_delay: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
struct PartPose {
    position: Vec3,
    rotation: Mat3,
}

enum PoseRequest {
    Bind(TargetProcess),
    Scan { addresses: Arc<[usize]>, layout: Arc<()> },
}

struct PoseResult {
    layout: Arc<()>,
    poses: HashMap<usize, PartPose>,
}

#[path = "exact_scene_assets.rs"]
mod assets;
use assets::{AssetRequest, AssetResult, PartAsset, PartQueue, PartRequest, PartResult, asset_worker, body_part};

#[path = "exact_scene_geometry.rs"]
mod geometry;
use geometry::{depth_mesh, eligible, skinned_part};

pub(super) struct ExactSceneBuild {
    pub(super) scene: Option<ExactScene>,
    pub(super) players: HashSet<crate::services::players::PlayerKey>,
    pub(super) parts: usize,
    pub(super) mesh_parts: usize,
    pub(super) block_parts: usize,
    pub(super) pending: usize,
    pub(super) assets: usize,
    pub(super) failed: usize,
    pub(super) mapped: usize,
    pub(super) scan_status: &'static str,
    pub(super) asset_error: String,
}

pub(super) struct ExactSceneCache {
    request: Option<Sender<AssetRequest>>,
    result: Receiver<AssetResult>,
    pose_request: Option<SyncSender<PoseRequest>>,
    pose_result: Receiver<PoseResult>,
    requested: HashSet<u64>,
    retry_at: HashMap<u64, Instant>,
    assets: HashMap<u64, Arc<MeshAsset>>,
    part_assets: HashMap<usize, (Option<PartAsset>, Instant)>,
    part_owners: HashMap<usize, Arc<PartRequest>>,
    parts: Arc<PartQueue>,
    active_parts: HashSet<usize>,
    part_layout: Option<Vec<(PlayerKey, usize, u64, bool)>>,
    part_players: Vec<PlayerKey>,
    next_part_scan: Option<Instant>,
    poses: HashMap<usize, PartPose>,
    pose_players: Vec<PlayerKey>,
    pose_addresses: Arc<[usize]>,
    pose_layout: Arc<()>,
    pose_active: bool,
    pose_pending: bool,
    depth_generation: u64,
    depth: Arc<[DepthMesh]>,
    last_scan: &'static str,
    last_error: String,
    asset_bound: bool,
    pose_bound: bool,
}

#[derive(Clone)]
pub(super) struct ExactSceneStats {
    pub(super) pending: usize,
    pub(super) assets: usize,
    pub(super) failed: usize,
    pub(super) mapped: usize,
    pub(super) scan_status: &'static str,
    pub(super) asset_error: String,
}

mod defaults;
mod build;
mod layout;
mod discovery;

impl ExactSceneCache {
    pub(super) fn prepare(&mut self, process: &TargetProcess, players: &[PlayerData], settings: &UniversalEspSettings) {

        if let Some(request) = self.request.as_ref()
            && !self.asset_bound
            && let Ok(reader) = process.try_clone_reader()
            && request.send(AssetRequest::Bind(reader)).is_ok()
        {
            self.asset_bound = true;
        }
        if let Some(request) = self.pose_request.as_ref()
            && !self.pose_bound
            && let Ok(reader) = process.try_clone_reader()
            && request.try_send(PoseRequest::Bind(reader)).is_ok()
        {
            self.pose_bound = true;
        }
        self.poll_assets();
        if settings.enabled && settings.wallcheck && self.request.is_some() && self.pose_request.is_some() {

            self.pose_active = true;
            self.refresh_parts(players);
            self.refresh_part_players(players, settings);

        } else if self.pose_active {

            self.clear_pose();
            self.pose_active = false;
            self.part_players.clear();
            self.next_part_scan = None;

        }
        self.poll_pose();
        if self.pose_active && self.request.is_some() && self.pose_request.is_some() {

            let now = Instant::now();
            let pose_ready = self.pose_bound && !self.pose_pending;
            self.poll_parts(players, settings);
            if !self.parts.busy() {

                let due = self.due_part(players, settings, now);
                self.request_part(players, settings, due);

            }
            if pose_ready {

                let pose_addresses = self.pose_addresses(players, settings);
                self.request_pose(pose_addresses);

            }

        } else {
            self.parts.cancel();
        }

    }

    pub(super) fn stats(&self) -> ExactSceneStats {

        ExactSceneStats {
            pending: self.requested.len(),
            assets: self.assets.len(),
            failed: self.retry_at.len(),
            mapped: self.part_assets.values().filter(|entry| entry.0.is_some()).count(),
            scan_status: self.last_scan,
            asset_error: self.last_error.clone(),
        }

    }

    fn poll_assets(&mut self) {

        loop {

            let result = match self.result.try_recv() {

                Ok(result) => result,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {

                    if self.request.is_some() {
                        self.stop_workers("mesh asset worker stopped");
                    }
                    break;

                }

            };

            self.requested.remove(&result.id);
            match result.mesh {

                Ok(mesh) => {

                    self.retry_at.remove(&result.id);
                    self.assets.insert(result.id, mesh);

                }
                Err(error) => {

                    self.last_error = error;
                    self.retry_at.insert(result.id, Instant::now() + asset_retry_delay);

                }

            }

        }

    }

    fn poll_pose(&mut self) {

        if self.pose_request.is_none() {

            self.poses.clear();
            return;

        }
        loop {

            let result = match self.pose_result.try_recv() {

                Ok(result) => result,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {

                    self.stop_workers("avatar pose worker stopped");
                    break;

                }

            };

            self.pose_pending = false;
            if Arc::ptr_eq(&result.layout, &self.pose_layout) {
                self.poses = result.poses;
            }

        }

    }

    fn clear_pose(&mut self) {

        self.pose_layout = Arc::new(());
        self.poses.clear();
        self.pose_players.clear();
        self.pose_addresses = Arc::from([]);
        // an old scan keeps the worker slot until its result returns.

    }

    fn stop_workers(&mut self, error: &str) {

        self.parts.cancel();
        self.request = None;
        self.pose_request = None;
        self.asset_bound = false;
        self.pose_bound = false;
        self.pose_pending = false;
        self.pose_active = false;
        self.requested.clear();
        self.clear_pose();
        self.part_players.clear();
        self.next_part_scan = None;
        self.last_error = error.to_string();

    }

    fn request_pose(&mut self, addresses: Arc<[usize]>) {

        if self.pose_pending {
            return;
        }
        if addresses.is_empty() {

            self.poses.clear();
            return;

        }
        if self.pose_request.as_ref().is_some_and(|request| {
            request.try_send(PoseRequest::Scan { addresses, layout: self.pose_layout.clone() }).is_ok()
        }) {
            self.pose_pending = true;
        }

    }

    fn refresh_depth(&mut self, geometry: &[VisibilityObb], generation: u64) {

        if self.depth_generation == generation {
            return;
        }
        self.depth_generation = generation;
        self.depth = depth_mesh(geometry).map(|mesh| Arc::from([mesh])).unwrap_or_else(|| Arc::from([]));

    }
}

mod worker;
use worker::{pose_worker, preview_forward};
