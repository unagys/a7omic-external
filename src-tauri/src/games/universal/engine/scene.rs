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
use crate::shared::frame::{DepthMesh, ExactMeshStyle, ExactScene};
use crate::shared::shared_math::{Mat3, Mat4, Vec3};

const __RETRY_DELAY: Duration = Duration::from_secs(30);
const __RESCAN_DELAY: Duration = Duration::from_secs(2);
const __MAX_WORLD_ASSET_REQUESTS: usize = 8;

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

pub(crate) mod assets;
mod __cache;

use assets::mesh::MeshAsset;
use assets::{
    AssetRequest, AssetResult, MeshFit, NativeShape, PartAsset, asset_worker, body_part,
    part_asset_id,
};

mod geometry;
use geometry::{depth_mesh, eligible, native_part, skinned_part, world_depth_meshes};
pub(crate) use geometry::native_asset;

enum ReadyPart<'a> {
    Mesh(&'a MeshAsset, MeshFit),
    Native(NativeShape),
}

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

pub(crate) struct ExactSceneCache {
    request: Sender<AssetRequest>,
    result: Receiver<AssetResult>,
    pose_request: SyncSender<PoseRequest>,
    pose_result: Receiver<PoseResult>,
    requested: HashSet<u64>,
    retry_at: HashMap<u64, Instant>,
    assets: HashMap<u64, Arc<MeshAsset>>,
    depth_vertices: HashMap<u64, Arc<[Vec3]>>,
    asset_generation: u64,
    part_assets: HashMap<usize, (Option<PartAsset>, Instant)>,
    poses: HashMap<usize, PartPose>,
    pose_pending: bool,
    depth_generation: u64,
    depth: Arc<[DepthMesh]>,
    world_depth_generation: Option<u64>,
    world_depth_asset_generation: u64,
    world_depth_ignored: Arc<[usize]>,
    world_depth_geometry: Vec<VisibilityObb>,
    world_depth: Arc<[DepthMesh]>,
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
    pub(super) fn clear_world_depth(&mut self) {

        self.world_depth_generation = None;
        self.world_depth_asset_generation = 0;
        self.world_depth_ignored = Arc::from([]);
        self.world_depth_geometry.clear();
        self.world_depth = Arc::from([]);

    }

    pub(super) fn world_depth(
        &mut self,
        geometry: &[VisibilityObb],
        generation: u64,
        ignored_parts: Arc<[usize]>,
    ) -> Arc<[DepthMesh]> {
        self.poll_assets();
        let geometry_changed = self.world_depth_generation != Some(generation)
            || !(Arc::ptr_eq(&self.world_depth_ignored, &ignored_parts)
                || self.world_depth_ignored.as_ref() == ignored_parts.as_ref());
        if geometry_changed {
            self.world_depth_geometry = geometry.iter().copied()
                .filter(|part| world_depth_candidate(*part, &ignored_parts)).collect();
        }
        self.request_world_asset();
        if !geometry_changed && self.world_depth_asset_generation == self.asset_generation {
            return Arc::clone(&self.world_depth);
        }

        self.world_depth_generation = Some(generation);
        self.world_depth_asset_generation = self.asset_generation;
        self.world_depth_ignored = ignored_parts;
        self.world_depth = world_depth_meshes(&self.world_depth_geometry, &self.assets, &self.depth_vertices);
        Arc::clone(&self.world_depth)
    }

    fn request_world_asset(&mut self) {
        if self.requested.len() >= __MAX_WORLD_ASSET_REQUESTS {
            return;
        }
        let now = Instant::now();
        let Some((id, address)) = self.world_depth_geometry.iter().find_map(|part| {
            let id = part.mesh_id()?;

            (!self.assets.contains_key(&id)
                && !self.requested.contains(&id)
                && self.retry_at.get(&id).is_none_or(|retry| now >= *retry))
            .then_some((id, part.address()))
        }) else {
            return;
        };
        if self
            .request
            .send(AssetRequest::Load {
                id,
                character: address,
            })
            .is_ok()
        {
            self.requested.insert(id);
        }
    }

    pub(super) fn bind_assets(&mut self, process: &TargetProcess) {
        if !self.asset_bound
            && let Ok(reader) = process.try_clone_reader()
            && self.request.send(AssetRequest::Bind(reader)).is_ok()
        {
            self.asset_bound = true;
        }
    }

    pub(crate) fn prepare(
        &mut self,
        process: &TargetProcess,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        settings: &UniversalEspSettings,
    ) {
        self.bind_assets(process);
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

    pub(crate) fn build_outlines(
        &mut self,
        players: &[PlayerData],
        view_projection: Mat4,
        settings: &UniversalEspSettings,
        colors: &[(crate::services::players::PlayerKey, [u8; 4], ExactMeshStyle)],
    ) -> Option<ExactScene> {
        self.build_with_outline_colors(
            players,
            None,
            view_projection,
            &[],
            0,
            settings,
            Some(colors),
        )
        .scene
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
        self.build_with_outline_colors(
            players,
            local_preview,
            view_projection,
            geometry,
            geometry_generation,
            settings,
            None,
        )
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

fn avatar_part(name: &str) -> bool {
    name != "HumanoidRootPart"
}

fn ready_part<'a>(
    part: PartAsset,
    assets: &'a HashMap<u64, Arc<MeshAsset>>,
) -> Option<ReadyPart<'a>> {
    match part {
        PartAsset::Mesh { id, fit } => assets
            .get(&id)
            .map(|asset| ReadyPart::Mesh(asset.as_ref(), fit)),
        PartAsset::Native(shape) => Some(ReadyPart::Native(shape)),
    }
}

fn world_depth_candidate(part: VisibilityObb, ignored_parts: &[usize]) -> bool {
    ignored_parts.binary_search(&part.address()).is_err()
}

#[cfg(test)]
mod world_depth_tests {
    use super::*;

    #[test]
    fn thin_visual_mesh_is_eligible_for_its_exact_triangle_depth() {
        let part = VisibilityObb::fixture(
            41,
            42,
            true,
            false,
            Some(103433791647461),
            Vec3::default(),
            Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            Vec3 {
                x: 8.0,
                y: 6.0,
                z: 0.1,
            },
        );

        assert!(world_depth_candidate(part, &[]));
    }

    #[test]
    fn ignored_exact_mesh_never_blocks_its_own_esp() {
        let part = VisibilityObb::fixture(
            41,
            42,
            true,
            false,
            Some(103433791647461),
            Vec3::default(),
            Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            Vec3 {
                x: 8.0,
                y: 6.0,
                z: 1.0,
            },
        );

        assert!(!world_depth_candidate(part, &[41]));
    }
}

#[cfg(test)]
mod exact_part_tests {
    use super::*;

    #[test]
    fn missing_mesh_never_downgrades_to_a_native_proxy() {
        let part = PartAsset::Mesh {
            id: 42,
            fit: MeshFit::Bounds,
        };

        assert!(ready_part(part, &HashMap::new()).is_none());
    }

    #[test]
    fn real_native_part_keeps_its_actual_shape() {
        let assets = HashMap::new();
        let part = ready_part(PartAsset::Native(NativeShape::Cylinder), &assets);

        assert!(matches!(
            part,
            Some(ReadyPart::Native(NativeShape::Cylinder))
        ));
    }
}

#[cfg(test)]
#[path = "scene/__world_depth_cache_tests.rs"]
mod __world_depth_cache_tests;
