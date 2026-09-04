use super::*;

pub(super) fn heap_address(address: usize) -> bool {
    address >= 0x1_0000_0000 && address < 0x0000_8000_0000_0000 && address % 8 == 0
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
    for (offset, expected) in [
        (0x00, vertex_start), (0x08, vertex_end), (0x10, vertex_capacity),
        (0x30, face_start), (0x38, face_end), (0x40, face_capacity),
    ] {
        let address = mesh_data.checked_add(offset)
            .ok_or_else(|| "memory mesh address overflowed".to_string())?;
        if read_usize(process, address)? != expected {
            return Err("memory mesh spans changed during the read".into());
        }
    }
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
