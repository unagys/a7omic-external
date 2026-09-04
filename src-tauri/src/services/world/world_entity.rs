use std::sync::Arc;

use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::{Mat3, Vec3};

use super::GeneratorProgress;

const __WORLD_MAX_AGE_MS: u64 = 1_000;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[allow(dead_code)]
pub(crate) enum WorldEntityKind {
    Generator,
    Pallet,
    Window,
    ExitGate,
    Hook,
    Hatch,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum PalletState {
    Available,
    Dropped,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct WorldEntityKey {
    pub address: usize,
    pub generation: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WorldMeshTriangle {
    pub vertices: [u32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WorldMeshEdge {
    pub vertices: [u32; 2],
    pub faces: [u32; 2],
    pub face_count: u8,
    pub crease: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WorldMeshGeometry {
    pub vertices: Arc<[Vec3]>,
    pub triangles: Arc<[WorldMeshTriangle]>,
    pub edges: Arc<[WorldMeshEdge]>,
    pub render_vertices: Arc<[MeshVertex]>,
    pub render_indices: Arc<[u32]>,
    pub center: Vec3,
    pub extent: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WorldPartGeometry {
    pub address: usize,
    pub position: Vec3,
    pub rotation: Mat3,
    pub size: Vec3,
    pub authored_scale: Option<Vec3>,
    pub mesh_id: Option<u64>,
    pub mesh: Option<Arc<WorldMeshGeometry>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WorldEntityObservation {
    pub address: usize,
    pub kind: WorldEntityKind,
    pub name: String,
    pub position: Vec3,
    pub geometry: Vec<WorldPartGeometry>,
    pub occlusion_parts: Vec<usize>,
    pub generator_progress: Option<GeneratorProgress>,
    pub pallet_state: Option<PalletState>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WorldObservation {
    pub updated_at_ms: u64,
    pub entities: Vec<WorldEntityObservation>,
    pub issues: Vec<String>,
}

impl WorldObservation {
    pub(crate) fn fresh(&self, now_ms: u64) -> bool {

        world_time_is_fresh(self.updated_at_ms, now_ms)

    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WorldEntitySnapshot {
    pub key: WorldEntityKey,
    pub kind: WorldEntityKind,
    pub name: String,
    pub position: Vec3,
    pub distance: f32,
    pub geometry: Arc<[WorldPartGeometry]>,
    pub occlusion_parts: Arc<[usize]>,
    pub generator_progress: Option<f32>,
    pub pallet_state: Option<PalletState>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WorldSnapshot {
    pub sequence: u64,
    pub updated_at_ms: u64,
    pub entities: Arc<[WorldEntitySnapshot]>,
}

impl WorldSnapshot {
    pub(crate) fn fresh(&self, now_ms: u64) -> bool {

        self.sequence != 0 && world_time_is_fresh(self.updated_at_ms, now_ms)

    }
}

fn world_time_is_fresh(updated_at_ms: u64, now_ms: u64) -> bool {

    updated_at_ms != 0 && updated_at_ms <= now_ms && now_ms - updated_at_ms <= __WORLD_MAX_AGE_MS

}
