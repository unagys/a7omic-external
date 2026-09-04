use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use self::mesh::{MeshAsset, from_memory_geometry, parse_mesh};
use crate::offsets;
use crate::process::{ProcessIo, TargetProcess};
use crate::sdk::{Instance, read_string};
use crate::shared::frame::MeshVertex;
use crate::shared::shared_math::Vec3;

const __MAX_MESH_BYTES: usize = 80 * 1024 * 1024;
const __ASSET_DELIVERY: &str = "https://assetdelivery.roblox.com/v1/asset/";

pub(crate) mod mesh;

mod __native_shape;
pub(crate) use __native_shape::{NativeShape, read_native_shape};

pub(super) enum AssetRequest {
    Bind(TargetProcess),
    Load { id: u64, character: usize },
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
    Native(NativeShape),
}

impl PartAsset {
    pub(super) fn id(self) -> Option<u64> {
        match self {
            Self::Mesh { id, .. } => Some(id),
            Self::Native(_) => None,
        }
    }
}

pub(super) fn asset_worker(requests: Receiver<AssetRequest>, results: Sender<AssetResult>) {
    let mut process = None;
    let mut cache_roots: Vec<__mesh_lru::Root> = Vec::new();
    while let Ok(request) = requests.recv() {
        match request {
            AssetRequest::Bind(next) => {
                process = Some(next);
                cache_roots.clear();
            }
            AssetRequest::Load { id, character } => {
                let mesh =
                    load_mesh(process.as_ref(), id, character, &mut cache_roots).map(Arc::new);
                if results.send(AssetResult { id, mesh }).is_err() {
                    break;
                }
            }
        }
    }
}

pub(crate) fn load_mesh(
    process: Option<&TargetProcess>,
    id: u64,
    character: usize,
    cache_roots: &mut Vec<__mesh_lru::Root>,
) -> Result<MeshAsset, String> {
    let cached = load_cached_mesh(id);
    match cached {
        Ok(mesh) => Ok(mesh),
        Err(cache_error) => {
            let process = process.ok_or_else(|| format!("mesh {id}: {cache_error}"))?;
            match load_memory_mesh(process, id, character, cache_roots) {
                Ok(mesh) => Ok(mesh),
                Err(memory_error) => load_remote_mesh(id).map_err(|remote_error| {
                    format!(
                        "mesh {id}: {cache_error}; memory lookup failed: {memory_error}; asset delivery failed: {remote_error}"
                    )
                }),
            }
        }
    }
}

fn load_cached_mesh(id: u64) -> Result<MeshAsset, String> {
    let path = mesh_cache_path(id).ok_or_else(|| "local mesh cache is unavailable".to_string())?;
    // model-pack shape guesses cannot establish the requested asset's identity.
    let data = fs::read(path).map_err(|error| format!("mesh {id} local cache unavailable: {error}"))?;
    parse_mesh(&data)
}


fn load_remote_mesh(id: u64) -> Result<MeshAsset, String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(8))
        .redirect(reqwest::redirect::Policy::limited(3))
        .user_agent("A7OMIC/1.0")
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(format!("{__ASSET_DELIVERY}?id={id}"))
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| error.to_string())?;
    if response
        .content_length()
        .is_some_and(|length| length == 0 || length > __MAX_MESH_BYTES as u64)
    {
        return Err("remote mesh size is invalid".to_string());
    }
    let mut data = Vec::new();

    response
        .take(__MAX_MESH_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|error| error.to_string())?;
    if data.is_empty() || data.len() > __MAX_MESH_BYTES {
        return Err("remote mesh size is invalid".to_string());
    }
    let mesh = parse_mesh(&data)?;

    if let Some(path) = mesh_cache_path(id)
        && let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_ok()
    {
        let _ = fs::write(path, &data);
    }
    Ok(mesh)
}

fn load_memory_mesh(
    process: &TargetProcess,
    id: u64,
    character: usize,
    cache_roots: &mut Vec<__mesh_lru::Root>,
) -> Result<MeshAsset, String> {

    let end = process.module_base.checked_add(process.module_size)
        .ok_or_else(|| "resident module bounds overflowed".to_string())?;
    let image = process.module_base..end;
    cache_roots.retain(|root| __mesh_lru::current(process, *root, &image));
    if cache_roots.is_empty() {
        let image_regions = process
            .readable_regions(image.clone(), false)
            .into_iter()
            .map(|region| region.base..region.base + region.size)
            .collect::<Vec<_>>();
        let private_regions = process
            .readable_regions(0x1_0000..0x8000_0000_0000, true)
            .into_iter()
            .map(|region| region.base..region.base + region.size)
            .collect::<Vec<_>>();
        *cache_roots = __mesh_lru::discover(
            process,
            character,
            &image,
            &image_regions,
            &private_regions,
        );
    }
    cache_roots
        .iter()
        .find_map(|root| __mesh_lru::load(process, *root, id, &image).ok())
        .ok_or_else(|| format!("mesh {id} is not in a current typed mesh cache"))

}

mod memory;
use memory::*;
mod __mesh_lru;
mod asset_cache;
pub(crate) use asset_cache::read_asset_id;
use asset_cache::*;
pub(super) use asset_cache::{body_part, part_asset_id};

#[cfg(test)]
mod __model_pack_tests;
