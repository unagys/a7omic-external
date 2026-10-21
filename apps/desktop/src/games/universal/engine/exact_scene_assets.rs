#![allow(non_upper_case_globals)]

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

use super::super::mesh_asset::{MeshAsset, from_memory_geometry, parse_mesh};
use crate::offsets;
use crate::process::{ProcessIo, TargetProcess};
use crate::sdk::{Instance, read_string};
use crate::shared::frame::MeshVertex;
use crate::shared::math::Vec3;

const max_mesh_bytes: usize = 80 * 1024 * 1024;

pub(super) enum AssetRequest {
    Bind(TargetProcess),
    Load { id: u64, character: usize },
    Wake,
}

pub(super) struct AssetResult {
    pub(super) id: u64,
    pub(super) mesh: Result<Arc<MeshAsset>, String>,
}

#[derive(Clone, Copy)]
pub(super) enum MeshFit {
    Bounds,
    Authored(Vec3),
}

#[derive(Clone, Copy)]
pub(super) enum PartAsset {
    Mesh { id: u64, fit: MeshFit },
}

impl PartAsset {
    pub(super) fn id(self) -> u64 {

        match self {
            Self::Mesh { id, .. } => id,
        }

    }
}

#[path = "exact_scene_assets/discovery.rs"]
mod discovery;
pub(super) use discovery::{PartQueue, PartRequest, PartResult};

pub(super) fn asset_worker(requests: Receiver<AssetRequest>, results: Sender<AssetResult>, parts: Arc<PartQueue>) {

    let mut process = None;
    let mut cache_roots = Vec::new();
    while let Ok(request) = requests.recv() {

        match request {

            AssetRequest::Bind(next) => {

                process = Some(next);
                cache_roots.clear();

            }
            AssetRequest::Load { id, character } => {

                let mesh = load_mesh(process.as_ref(), id, character, &mut cache_roots).map(Arc::new);
                if results.send(AssetResult { id, mesh }).is_err() {
                    break;
                }

            }
            AssetRequest::Wake => parts.wake_received(),

        }
        if let Some(process) = process.as_ref() {
            parts.run_one(|request| {
                discovery::scan_part(process, request, || {
                    part_asset_id(process, request.character, &request.name, request.address)
                })
            });
        }

    }

}

fn load_mesh(
    process: Option<&TargetProcess>,
    id: u64,
    character: usize,
    cache_roots: &mut Vec<usize>,
) -> Result<MeshAsset, String> {

    let cached = load_cached_mesh(id);
    match cached {

        Ok(mesh) => {

            if cache_roots.is_empty()
                && let Some(process) = process
                && let Some((root, _)) = discover_cache_root(process, id, character)
            {
                cache_roots.push(root);
            }
            Ok(mesh)

        }
        Err(cache_error) => {

            let process = process.ok_or_else(|| format!("mesh {id}: {cache_error}"))?;
            load_memory_mesh(process, id, character, cache_roots).map_err(|memory_error| {
                format!("mesh {id}: {cache_error}; memory lookup failed: {memory_error}")
            })

        }

    }

}

fn load_cached_mesh(id: u64) -> Result<MeshAsset, String> {

    let path = mesh_cache_path(id).ok_or_else(|| "local mesh cache is unavailable".to_string())?;
    let data = fs::read(path).map_err(|_| "not present in the local mesh cache".to_string())?;
    parse_mesh(&data)

}

fn load_memory_mesh(
    process: &TargetProcess,
    id: u64,
    character: usize,
    cache_roots: &mut Vec<usize>,
) -> Result<MeshAsset, String> {

    for root in cache_roots.iter().copied() {
        if let Some(mesh_data) = cache_mesh_data(process, root, id)
            && let Ok(mesh) = read_file_mesh(process, mesh_data)
        {
            return Ok(mesh);
        }
    }

    let Some((root, mesh_data)) = discover_cache_root(process, id, character) else {
        return Err("resident asset has no valid decoded mesh".to_string());
    };
    if !cache_roots.contains(&root) {
        cache_roots.push(root);
    }
    read_file_mesh(process, mesh_data)

}

fn discover_cache_root(process: &TargetProcess, id: u64, character: usize) -> Option<(usize, usize)> {

    let node = content_node(process, character, id)?;
    let record = process.read::<usize>(node + offsets::mesh_content_provider::to_mesh_data()).ok()?;
    let mut pointers = [0_usize; 96];
    process.read_bytes(record, bytemuck::cast_slice_mut(&mut pointers)).ok()?;
    for state in pointers.into_iter().filter(|address| heap_address(*address)) {

        let Some(loader_address) = checked_offset(state, 0x48) else {
            continue;
        };
        let Ok(loader) = process.read::<usize>(loader_address) else {
            continue;
        };
        let Some(cache_root_address) = checked_offset(loader, 0x188) else {
            continue;
        };
        let Ok(cache_root) = process.read::<usize>(cache_root_address) else {
            continue;
        };
        let Some(mesh_data) = cache_mesh_data(process, cache_root, id) else {
            continue;
        };
        return Some((cache_root, mesh_data));

    }
    None

}

fn checked_offset(address: usize, offset: usize) -> Option<usize> {

    address.checked_add(offset)

}

#[path = "exact_scene_assets/memory.rs"]
mod memory;
use memory::*;
#[path = "exact_scene_assets/cache.rs"]
mod cache;
use cache::*;
pub(super) use cache::{body_part, part_asset_id};
