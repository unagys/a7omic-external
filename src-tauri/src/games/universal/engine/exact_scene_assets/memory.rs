use super::*;

pub(super) fn content_node(process: &TargetProcess, character: usize, id: u64) -> Option<usize> {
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
        let key = read_string(process, node + offsets::mesh_content_provider::asset_id())
            .unwrap_or_default();
        if asset_id(&key) == Some(id) || key == id.to_string() {
            return Some(node);
        }
        node = process.read::<usize>(node).ok()?;
    }
    None
}

pub(super) fn content_map(
    process: &TargetProcess,
    address: usize,
) -> Option<(usize, usize, usize)> {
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

pub(super) fn cache_mesh_data(process: &TargetProcess, root: usize, id: u64) -> Option<usize> {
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

pub(super) fn find_bytes(data: &[u8], pattern: &[u8]) -> Vec<usize> {
    data.windows(pattern.len())
        .enumerate()
        .filter_map(|(index, value)| (value == pattern).then_some(index))
        .collect()
}

pub(super) fn heap_address(address: usize) -> bool {
    address >= 0x1_0000_0000 && address < 0x0000_8000_0000_0000 && address % 8 == 0
}

pub(super) fn record_mesh_data(process: &TargetProcess, record: usize, id: u64) -> Option<usize> {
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

pub(super) fn rtti_name(process: &TargetProcess, object: usize) -> Option<String> {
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

pub(super) fn read_file_mesh(
    process: &dyn ProcessIo,
    mesh_data: usize,
) -> Result<MeshAsset, String> {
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

pub(super) fn valid_span(
    start: usize,
    end: usize,
    capacity: usize,
    stride: usize,
) -> Result<usize, String> {
    let size = end
        .checked_sub(start)
        .filter(|size| *size >= stride && *size <= __MAX_MESH_BYTES && *size % stride == 0)
        .ok_or_else(|| "memory mesh span is invalid".to_string())?;
    if start == 0 || capacity < end || capacity - start > __MAX_MESH_BYTES {
        return Err("memory mesh capacity is invalid".to_string());
    }
    Ok(size)
}

pub(super) fn read_usize(process: &dyn ProcessIo, address: usize) -> Result<usize, String> {
    let mut bytes = [0_u8; 8];
    process
        .read_bytes(address, &mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(usize::from_le_bytes(bytes))
}

pub(super) fn float(data: &[u8], offset: usize) -> Result<f32, String> {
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
