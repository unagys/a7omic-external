use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use super::{PlayerData, VisibilityObb};
use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::Instance;
use crate::settings::UniversalEspSettings;
use crate::shared::frame::{DepthMesh, ExactScene};
use crate::shared::shared_math::{Mat3, Mat4, Vec3};

const __RETRY_DELAY: Duration = Duration::from_secs(30);
const __RESCAN_DELAY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
struct PartPose {
    position: Vec3,
    rotation: Mat3,
}

enum PoseRequest {
    Bind(TargetProcess),
    Scan(Arc<[usize]>),
}

struct PoseResult {
    poses: HashMap<usize, PartPose>,
}

mod assets;
use assets::mesh::MeshAsset;
use assets::{AssetRequest, AssetResult, PartAsset, asset_worker, body_part, part_asset_id};

mod geometry;
use geometry::{depth_mesh, eligible, skinned_part};

mod preview;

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
    request: Sender<AssetRequest>,
    result: Receiver<AssetResult>,
    pose_request: SyncSender<PoseRequest>,
    pose_result: Receiver<PoseResult>,
    requested: HashSet<u64>,
    retry_at: HashMap<u64, Instant>,
    assets: HashMap<u64, Arc<MeshAsset>>,
    part_assets: HashMap<usize, (Option<PartAsset>, Instant)>,
    poses: HashMap<usize, PartPose>,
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

impl ExactSceneCache {
    pub(super) fn prepare(
        &mut self,
        process: &TargetProcess,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        settings: &UniversalEspSettings,
    ) {
        if !self.asset_bound
            && let Ok(reader) = process.try_clone_reader()
            && self.request.send(AssetRequest::Bind(reader)).is_ok()
        {
            self.asset_bound = true;
        }
        if !self.pose_bound
            && let Ok(reader) = process.try_clone_reader()
            && self
                .pose_request
                .try_send(PoseRequest::Bind(reader))
                .is_ok()
        {
            self.pose_bound = true;
        }
        self.poll_assets();
        self.poll_pose();
        let local_preview = local_preview.filter(|_| {
            crate::shared::esp_preview_scene::requested()
                && !crate::shared::esp_preview_scene::ready()
        });

        if local_preview.is_some() || settings.enabled && settings.wallcheck {
            self.refresh_one_part(process, players, local_preview, settings);
            self.request_pose(players, local_preview, settings);
        }
        if local_preview.is_some() {
            crate::shared::esp_preview_scene::mark(4);
        }
        preview::capture(self, local_preview, settings);
    }

    pub(super) fn stats(&self) -> ExactSceneStats {
        ExactSceneStats {
            pending: self.requested.len(),
            assets: self.assets.len(),
            failed: self.retry_at.len(),
            mapped: self
                .part_assets
                .values()
                .filter(|entry| entry.0.is_some())
                .count(),
            scan_status: self.last_scan,
            asset_error: self.last_error.clone(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build(
        &mut self,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        view_projection: Mat4,
        geometry: &[VisibilityObb],
        geometry_generation: u64,
        settings: &UniversalEspSettings,
    ) -> ExactSceneBuild {
        preview::capture(self, local_preview, settings);
        if !settings.enabled || !settings.wallcheck {
            return ExactSceneBuild {
                scene: None,
                players: HashSet::new(),
                parts: 0,
                mesh_parts: 0,
                block_parts: 0,
                pending: self.requested.len(),
                assets: self.assets.len(),
                failed: self.retry_at.len(),
                mapped: self
                    .part_assets
                    .values()
                    .filter(|entry| entry.0.is_some())
                    .count(),
                scan_status: self.last_scan,
                asset_error: self.last_error.clone(),
            };
        }
        self.refresh_depth(geometry, geometry_generation);

        let mut exact_players = HashSet::new();
        let mut avatars = Vec::new();
        let mut eligible_players = 0;
        let mut mapped_parts = 0;
        let mut ready_parts = 0;
        let mut transformed_parts = 0;
        let mut mesh_parts = 0;
        let block_parts = 0;
        for player in players.iter().filter(|player| eligible(player, settings)) {
            eligible_players += 1;
            let live_pose = player
                .part_addresses
                .iter()
                .filter_map(|(name, address)| {
                    let pose = self.poses.get(address).copied()?;
                    Some((name.clone(), (pose.position, pose.rotation)))
                })
                .collect::<HashMap<_, _>>();
            let expected_body_parts = player
                .part_addresses
                .keys()
                .filter(|name| body_part(name))
                .count();
            let mut rendered_body_parts = 0;
            let mut player_meshes = Vec::new();
            for (name, address) in &player.part_addresses {
                let Some(part_asset) = self.part_assets.get(address).and_then(|entry| entry.0)
                else {
                    continue;
                };
                let Some(pose) = self.poses.get(address).copied() else {
                    continue;
                };
                let Some(size) = player.part_sizes.get(name).copied() else {
                    continue;
                };
                mapped_parts += 1;
                transformed_parts += 1;
                let mesh = match part_asset {
                    PartAsset::Mesh { id, fit } => {
                        if let Some(asset) = self.assets.get(&id) {
                            ready_parts += 1;
                            skinned_part(
                                asset,
                                pose.position,
                                pose.rotation,
                                size,
                                fit,
                                &live_pose,
                                settings,
                            )
                        } else {
                            continue;
                        }
                    }
                };
                let Some(mesh) = mesh else {
                    continue;
                };
                if body_part(name) {
                    rendered_body_parts += 1;
                }
                mesh_parts += 1;
                player_meshes.push(mesh);
            }
            if expected_body_parts > 0 && rendered_body_parts == expected_body_parts {
                avatars.extend(player_meshes);
                exact_players.insert(player.key);
            }
        }
        let parts = avatars.len();
        self.last_scan = match () {
            _ if eligible_players == 0 => "build_no_eligible_players",
            _ if mapped_parts == 0 => "build_no_mapped_parts",
            _ if ready_parts == 0 => "build_assets_not_ready",
            _ if transformed_parts == 0 => "build_transform_missing",
            _ if avatars.is_empty() => "build_avatar_empty",
            _ => "build_exact_ready",
        };
        let scene = (!avatars.is_empty()).then(|| ExactScene {
            view_projection,
            depth_meshes: self.depth.clone(),
            avatars: Arc::from(avatars),
        });
        ExactSceneBuild {
            scene,
            players: exact_players,
            parts,
            mesh_parts,
            block_parts,
            pending: self.requested.len(),
            assets: self.assets.len(),
            failed: self.retry_at.len(),
            mapped: self
                .part_assets
                .values()
                .filter(|entry| entry.0.is_some())
                .count(),
            scan_status: self.last_scan,
            asset_error: self.last_error.clone(),
        }
    }

    fn poll_assets(&mut self) {
        while let Ok(result) = self.result.try_recv() {
            self.requested.remove(&result.id);
            match result.mesh {
                Ok(mesh) => {
                    self.retry_at.remove(&result.id);
                    self.assets.insert(result.id, mesh);
                }
                Err(error) => {
                    self.last_error = error;
                    self.retry_at
                        .insert(result.id, Instant::now() + __RETRY_DELAY);
                }
            }
        }
    }

    fn poll_pose(&mut self) {
        while let Ok(result) = self.pose_result.try_recv() {
            self.pose_pending = false;
            self.poses = result.poses;
        }
    }

    fn request_pose(
        &mut self,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        settings: &UniversalEspSettings,
    ) {
        if !self.pose_bound || self.pose_pending {
            return;
        }
        let addresses = tracked_players(players, local_preview, settings)
            .flat_map(|player| player.part_addresses.values().copied())
            .collect::<HashSet<_>>();
        if addresses.is_empty() {
            self.poses.clear();
            return;
        }
        if self
            .pose_request
            .try_send(PoseRequest::Scan(Arc::from(
                addresses.into_iter().collect::<Vec<_>>(),
            )))
            .is_ok()
        {
            self.pose_pending = true;
        }
    }

    fn refresh_one_part(
        &mut self,
        process: &TargetProcess,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        settings: &UniversalEspSettings,
    ) {
        let now = Instant::now();
        let active = tracked_players(players, local_preview, settings)
            .flat_map(|player| player.part_addresses.values().copied())
            .collect::<HashSet<_>>();
        self.part_assets
            .retain(|address, _| active.contains(address));
        let due = tracked_players(players, local_preview, settings).find_map(|player| {
            player.part_addresses.iter().find_map(|(name, address)| {
                self.part_assets
                    .get(address)
                    .is_none_or(|(_, checked)| now.duration_since(*checked) >= __RESCAN_DELAY)
                    .then(|| (player.character_address, name.clone(), *address))
            })
        });
        let Some((character, name, address)) = due else {
            return;
        };
        let (asset, status) = part_asset_id(process, character, &name, address);
        self.last_scan = status;
        self.part_assets.insert(address, (asset, now));
        let Some(asset) = asset else {
            return;
        };
        let id = asset.id();
        if self.assets.contains_key(&id)
            || self.requested.contains(&id)
            || self.retry_at.get(&id).is_some_and(|retry| now < *retry)
        {
            return;
        }
        if self
            .request
            .send(AssetRequest::Load { id, character })
            .is_ok()
        {
            self.requested.insert(id);
        }
    }

    fn refresh_depth(&mut self, geometry: &[VisibilityObb], generation: u64) {
        if self.depth_generation == generation {
            return;
        }
        self.depth_generation = generation;
        self.depth = depth_mesh(geometry)
            .map(|mesh| Arc::from([mesh]))
            .unwrap_or_else(|| Arc::from([]));
    }
}

mod scene_worker;
use scene_worker::pose_worker;

fn tracked_players<'a>(
    players: &'a [PlayerData],
    local_preview: Option<&'a PlayerData>,
    settings: &'a UniversalEspSettings,
) -> impl Iterator<Item = &'a PlayerData> {
    let __remote_enabled = settings.enabled && settings.wallcheck;

    local_preview.into_iter().chain(
        players
            .iter()
            .filter(move |player| __remote_enabled && eligible(player, settings)),
    )
}
