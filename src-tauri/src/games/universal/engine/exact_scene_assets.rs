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

const __MAX_MESH_BYTES: usize = 80 * 1024 * 1024;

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
}

impl PartAsset {
    pub(super) fn id(self) -> u64 {
        match self {
            Self::Mesh { id, .. } => id,
        }
    }
}

pub(super) fn asset_worker(requests: Receiver<AssetRequest>, results: Sender<AssetResult>) {
    let mut process = None;
    let mut cache_roots = Vec::new();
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

fn discover_cache_root(
    process: &TargetProcess,
    id: u64,
    character: usize,
) -> Option<(usize, usize)> {
    let node = content_node(process, character, id)?;
    let record = process
        .read::<usize>(node + offsets::mesh_content_provider::TO_MESH_DATA)
        .ok()?;
    let mut pointers = [0_usize; 96];
    process
        .read_bytes(record, bytemuck::cast_slice_mut(&mut pointers))
        .ok()?;
    for state in pointers
        .into_iter()
        .filter(|address| heap_address(*address))
    {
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

fn content_node(process: &TargetProcess, character: usize, id: u64) -> Option<usize> {
    let mut root = Instance::new(process, character);
    for _ in 0..64 {
        let Some(parent) = root.parent().ok()? else {
            break;
        };
        root = parent;
    }
    let provider = root.find_class("ContentProvider").ok()??;
    let (_, head, count) = (0..=0x800)
        .step_by(8)
        .find_map(|offset| content_map(process, provider.address + offset))?;
    let mut node = process.read::<usize>(head).ok()?;
    for _ in 0..count.min(100_000) {
        if node == 0 || node == head {
            break;
        }
        let key = read_string(process, node + offsets::mesh_content_provider::ASSET_ID)
            .unwrap_or_default();
        if asset_id(&key) == Some(id) || key == id.to_string() {
            return Some(node);
        }
        node = process.read::<usize>(node).ok()?;
    }
    None
}

fn content_map(process: &TargetProcess, address: usize) -> Option<(usize, usize, usize)> {
    let head = process.read::<usize>(address).ok()?;
    let count = process.read::<usize>(address + 0x8).ok()?;
    let start = process.read::<usize>(address + 0x10).ok()?;
    let end = process.read::<usize>(address + 0x18).ok()?;
    let capacity = process.read::<usize>(address + 0x20).ok()?;
    let mask = process.read::<usize>(address + 0x28).ok()?;
    let buckets = process.read::<usize>(address + 0x30).ok()?;
    let span = end.checked_sub(start)?;
    (heap_address(head)
        && count > 0
        && count < 1_000_000
        && heap_address(start)
        && capacity >= end
        && span == buckets.checked_mul(16)?
        && buckets >= 8
        && buckets.is_power_of_two()
        && mask + 1 == buckets)
        .then_some((address, head, count))
}

fn cache_mesh_data(process: &TargetProcess, root: usize, id: u64) -> Option<usize> {
    let region = process.private_region(root)?;
    let slab_start = root & !0xffff;
    let slab_end = slab_start.checked_add(0x10000)?;
    if root < region.base || root >= region.base.checked_add(region.size)? {
        return None;
    }
    let mut queue = VecDeque::from([root]);
    let mut seen = HashSet::new();
    while let Some(node) = queue.pop_front() {
        if seen.len() >= 512 || !seen.insert(node) {
            continue;
        }
        let mut words = [0_usize; 104];
        if process
            .read_bytes(node, bytemuck::cast_slice_mut(&mut words))
            .is_err()
        {
            continue;
        }
        for value in words {
            if value >= slab_start && value < slab_end && value % 8 == 0 {
                queue.push_back(value);
                continue;
            }
            if heap_address(value)
                && process.read::<usize>(value + 0x28).ok() == Some(15)
                && let Some(mesh_data) = record_mesh_data(process, value, id)
            {
                return Some(mesh_data);
            }
        }
    }
    None
}

fn find_bytes(data: &[u8], pattern: &[u8]) -> Vec<usize> {
    data.windows(pattern.len())
        .enumerate()
        .filter_map(|(index, value)| (value == pattern).then_some(index))
        .collect()
}

fn heap_address(address: usize) -> bool {
    address >= 0x1_0000_0000 && address < 0x0000_8000_0000_0000 && address % 8 == 0
}

fn record_mesh_data(process: &TargetProcess, record: usize, id: u64) -> Option<usize> {
    let content = process.read::<usize>(record).ok()?;
    let mut url = [0_u8; 128];
    process.read_bytes(content, &mut url).ok()?;
    let needle = id.to_string();
    if !find_bytes(&url, needle.as_bytes())
        .into_iter()
        .any(|index| {
            index >= 3
                && url.get(index - 3..index) == Some(b"id=")
                && url
                    .get(index + needle.len())
                    .is_none_or(|byte| !byte.is_ascii_digit())
        })
    {
        return None;
    }
    let cached_item = process.read::<usize>(record + 0x38).ok()?;
    let cached_ref = process.read::<usize>(record + 0x40).ok()?;
    if cached_item != cached_ref.checked_add(0x18)?
        || !rtti_name(process, cached_ref)?.contains("CachedItem@CacheableContentProvider")
    {
        return None;
    }
    let mesh_data = process.read::<usize>(cached_ref + 0x40).ok()?;
    let mesh_ref = process.read::<usize>(cached_ref + 0x48).ok()?;
    (mesh_data == mesh_ref.checked_add(0x18)?
        && rtti_name(process, mesh_ref)?.contains("FileMeshData"))
    .then_some(mesh_data)
}

fn rtti_name(process: &TargetProcess, object: usize) -> Option<String> {
    let table = process.read::<usize>(object).ok()?;
    if table < process.module_base
        || table >= process.module_base.checked_add(process.module_size)?
    {
        return None;
    }
    let locator = process.read::<usize>(table.checked_sub(8)?).ok()?;
    if process.read::<u32>(locator).ok()? != 1 {
        return None;
    }
    let type_rva = process.read::<u32>(locator + 0xc).ok()? as usize;
    let self_rva = process.read::<u32>(locator + 0x14).ok()? as usize;
    let image = locator.checked_sub(self_rva)?;
    let address = image.checked_add(type_rva)?.checked_add(0x10)?;
    let mut bytes = [0_u8; 192];
    process.read_bytes(address, &mut bytes).ok()?;
    let end = bytes.iter().position(|byte| *byte == 0)?;
    std::str::from_utf8(&bytes[..end]).ok().map(str::to_string)
}

fn read_file_mesh(process: &dyn ProcessIo, mesh_data: usize) -> Result<MeshAsset, String> {
    let vertex_start = read_usize(process, mesh_data)?;
    let vertex_end = read_usize(process, mesh_data + 0x8)?;
    let vertex_capacity = read_usize(process, mesh_data + 0x10)?;
    let face_start = read_usize(process, mesh_data + 0x30)?;
    let face_end = read_usize(process, mesh_data + 0x38)?;
    let face_capacity = read_usize(process, mesh_data + 0x40)?;
    let vertex_size = valid_span(vertex_start, vertex_end, vertex_capacity, 40)?;
    let face_size = valid_span(face_start, face_end, face_capacity, 12)?;
    let mut vertex_bytes = vec![0; vertex_size];
    let mut face_bytes = vec![0; face_size];
    process
        .read_bytes(vertex_start, &mut vertex_bytes)
        .map_err(|error| error.to_string())?;
    process
        .read_bytes(face_start, &mut face_bytes)
        .map_err(|error| error.to_string())?;
    let vertices = vertex_bytes
        .chunks_exact(40)
        .map(|row| {
            Ok(MeshVertex {
                position: [float(row, 0)?, float(row, 4)?, float(row, 8)?],
                normal: [float(row, 12)?, float(row, 16)?, float(row, 20)?],
                joints: [0; 4],
                weights: [1.0, 0.0, 0.0, 0.0],
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let indices = face_bytes
        .chunks_exact(4)
        .map(|row| u32::from_le_bytes(row.try_into().unwrap()))
        .collect::<Vec<_>>();
    from_memory_geometry(vertices, indices)
}

fn valid_span(start: usize, end: usize, capacity: usize, stride: usize) -> Result<usize, String> {
    let size = end
        .checked_sub(start)
        .filter(|size| *size >= stride && *size <= __MAX_MESH_BYTES && *size % stride == 0)
        .ok_or_else(|| "memory mesh span is invalid".to_string())?;
    if start == 0 || capacity < end || capacity - start > __MAX_MESH_BYTES {
        return Err("memory mesh capacity is invalid".to_string());
    }
    Ok(size)
}

fn read_usize(process: &dyn ProcessIo, address: usize) -> Result<usize, String> {
    let mut bytes = [0_u8; 8];
    process
        .read_bytes(address, &mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(usize::from_le_bytes(bytes))
}

fn float(data: &[u8], offset: usize) -> Result<f32, String> {
    let value = f32::from_le_bytes(
        data.get(offset..offset + 4)
            .ok_or_else(|| "memory mesh vertex is truncated".to_string())?
            .try_into()
            .unwrap(),
    );
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| "memory mesh contains a non-finite vertex".to_string())
}

fn mesh_cache_path(id: u64) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|root| {
        PathBuf::from(root)
            .join("Fatomic")
            .join("mesh_assets")
            .join(format!("{id}.mesh"))
    })
}

fn asset_id(value: &str) -> Option<u64> {
    let digits = value
        .strip_prefix("rbxassetid://")
        .or_else(|| value.split("id=").nth(1))?
        .split(|character: char| !character.is_ascii_digit())
        .next()?;
    digits.parse().ok().filter(|id| *id != 0)
}

pub(super) fn part_asset_id(
    process: &TargetProcess,
    character: usize,
    name: &str,
    address: usize,
) -> (Option<PartAsset>, &'static str) {
    let class = Instance::new(process, address).class().unwrap_or_default();
    if class == "MeshPart"
        && let Some(id) = read_asset_id(process, address + offsets::mesh_part::MESH_ID)
    {
        return (
            Some(PartAsset::Mesh {
                id,
                fit: MeshFit::Bounds,
            }),
            "mesh_part",
        );
    }
    if let Some(mesh) = Instance::new(process, address)
        .find_class("SpecialMesh")
        .ok()
        .flatten()
    {
        return match read_asset_id(process, mesh.address + offsets::special_mesh::MESH_ID) {
            Some(id) => (
                Some(PartAsset::Mesh {
                    id,
                    fit: MeshFit::Authored(
                        process
                            .read::<Vec3>(mesh.address + offsets::special_mesh::SCALE)
                            .ok()
                            .filter(valid_scale)
                            .unwrap_or(Vec3 {
                                x: 1.0,
                                y: 1.0,
                                z: 1.0,
                            }),
                    ),
                }),
                "special_mesh",
            ),
            None => (None, "special_mesh_empty"),
        };
    }
    let (asset, status) = character_asset_id(process, character, name);
    if asset.is_some() || class != "Part" || !body_part(name) {
        return (asset, status);
    }
    (None, "body_part_mesh_missing")
}

fn character_asset_id(
    process: &TargetProcess,
    character: usize,
    name: &str,
) -> (Option<PartAsset>, &'static str) {
    let body_part = match name {
        "Head" => 0,
        "Torso" | "UpperTorso" | "LowerTorso" => 1,
        "Left Arm" | "LeftUpperArm" | "LeftLowerArm" | "LeftHand" => 2,
        "Right Arm" | "RightUpperArm" | "RightLowerArm" | "RightHand" => 3,
        "Left Leg" | "LeftUpperLeg" | "LeftLowerLeg" | "LeftFoot" => 4,
        "Right Leg" | "RightUpperLeg" | "RightLowerLeg" | "RightFoot" => 5,
        _ => return (None, "body_part_unsupported"),
    };
    let Ok(children) = Instance::new(process, character).children() else {
        return (None, "character_children_error");
    };
    let mesh = children
        .into_iter()
        .filter(|child| child.class().ok().as_deref() == Some("CharacterMesh"))
        .find(|child| {
            process
                .read::<u32>(child.address + offsets::character_mesh::BODY_PART)
                .ok()
                == Some(body_part)
        });
    let Some(mesh) = mesh else {
        return (None, "character_mesh_missing");
    };
    match read_asset_id(process, mesh.address + offsets::character_mesh::MESH_ID) {
        Some(id) => (
            Some(PartAsset::Mesh {
                id,
                fit: MeshFit::Bounds,
            }),
            "character_mesh",
        ),
        None => (None, "character_mesh_empty"),
    }
}

pub(super) fn body_part(name: &str) -> bool {
    matches!(
        name,
        "Head"
            | "Torso"
            | "UpperTorso"
            | "LowerTorso"
            | "Left Arm"
            | "LeftUpperArm"
            | "LeftLowerArm"
            | "LeftHand"
            | "Right Arm"
            | "RightUpperArm"
            | "RightLowerArm"
            | "RightHand"
            | "Left Leg"
            | "LeftUpperLeg"
            | "LeftLowerLeg"
            | "LeftFoot"
            | "Right Leg"
            | "RightUpperLeg"
            | "RightLowerLeg"
            | "RightFoot"
    )
}

fn valid_scale(scale: &Vec3) -> bool {
    scale.x.is_finite()
        && scale.y.is_finite()
        && scale.z.is_finite()
        && scale.x.abs() > 0.0001
        && scale.y.abs() > 0.0001
        && scale.z.abs() > 0.0001
}

fn read_asset_id(process: &TargetProcess, address: usize) -> Option<u64> {
    read_string(process, address)
        .ok()
        .and_then(|value| asset_id(&value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::ProcessError;

    struct Memory {
        base: usize,
        data: Vec<u8>,
    }

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            let offset = address.saturating_sub(self.base);
            let end = offset.saturating_add(buffer.len());
            let source = self
                .data
                .get(offset..end)
                .ok_or(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                })?;
            buffer.copy_from_slice(source);
            Ok(())
        }
    }

    fn put(memory: &mut [u8], offset: usize, value: &[u8]) {
        memory[offset..offset + value.len()].copy_from_slice(value);
    }

    #[test]
    fn parses_asset_content_ids() {
        assert_eq!(asset_id("rbxassetid://6768917255"), Some(6768917255));
        assert_eq!(asset_id("https://www.roblox.com/asset/?id=42"), Some(42));
        assert_eq!(asset_id(""), None);
    }

    #[test]
    fn reads_decoded_file_mesh_data() {
        let base = 0x1000;
        let vertices = base + 0x100;
        let faces = base + 0x200;
        let mut data = vec![0_u8; 0x300];
        for (offset, value) in [
            (0x00, vertices),
            (0x08, vertices + 120),
            (0x10, vertices + 120),
            (0x30, faces),
            (0x38, faces + 12),
            (0x40, faces + 12),
        ] as [(usize, usize); 6]
        {
            put(&mut data, offset, &value.to_le_bytes());
        }
        for (index, position) in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
            .into_iter()
            .enumerate()
        {
            for (axis, value) in position.into_iter().enumerate() {
                put(
                    &mut data,
                    0x100 + index * 40 + axis * 4,
                    &value.to_le_bytes(),
                );
            }
        }
        put(&mut data, 0x200, &0_u32.to_le_bytes());
        put(&mut data, 0x204, &1_u32.to_le_bytes());
        put(&mut data, 0x208, &2_u32.to_le_bytes());
        let mesh = read_file_mesh(&Memory { base, data }, base).unwrap();
        assert_eq!(mesh.vertices.len(), 3);
        assert_eq!(&*mesh.indices, &[0, 1, 2]);
        assert_eq!(mesh.bones.len(), 0);
    }

    #[test]
    fn rejects_invalid_file_mesh_spans() {
        let mut data = vec![0_u8; 0x100];
        put(&mut data, 0x00, &0x1100_usize.to_le_bytes());
        put(&mut data, 0x08, &0x1101_usize.to_le_bytes());
        put(&mut data, 0x10, &0x1101_usize.to_le_bytes());
        assert!(read_file_mesh(&Memory { base: 0x1000, data }, 0x1000).is_err());
    }

    #[test]
    fn rejects_overflowing_cache_pointer_offsets() {
        assert_eq!(checked_offset(usize::MAX, 1), None);
        assert_eq!(checked_offset(0x1000, 0x188), Some(0x1188));
    }
}
