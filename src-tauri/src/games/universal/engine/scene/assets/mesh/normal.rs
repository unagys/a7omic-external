use super::*;

pub(super) fn ensure_normals(vertices: &mut [MeshVertex], indices: &[u32]) -> Result<(), String> {
    let valid = vertices
        .iter()
        .all(|vertex| normal_length(vertex.normal).is_some());
    if valid {
        for vertex in vertices {
            vertex.normal = normalized(vertex.normal).unwrap();
        }
        return Ok(());
    }
    for vertex in vertices.iter_mut() {
        vertex.normal = [0.0; 3];
    }
    for face in indices.chunks_exact(3) {
        let a = vertices[face[0] as usize].position;
        let b = vertices[face[1] as usize].position;
        let c = vertices[face[2] as usize].position;
        let edge_a = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let edge_b = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let normal = [
            edge_a[1] * edge_b[2] - edge_a[2] * edge_b[1],
            edge_a[2] * edge_b[0] - edge_a[0] * edge_b[2],
            edge_a[0] * edge_b[1] - edge_a[1] * edge_b[0],
        ];
        for index in face {
            let target = &mut vertices[*index as usize].normal;
            target[0] += normal[0];
            target[1] += normal[1];
            target[2] += normal[2];
        }
    }
    for vertex in vertices {
        vertex.normal = normalized(vertex.normal).unwrap_or([0.0, 1.0, 0.0]);
    }
    Ok(())
}

pub(super) fn normal_length(normal: [f32; 3]) -> Option<f32> {
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    (length.is_finite() && length > 0.00001).then_some(length)
}

pub(super) fn normalized(normal: [f32; 3]) -> Option<[f32; 3]> {
    let length = normal_length(normal)?;
    Some([normal[0] / length, normal[1] / length, normal[2] / length])
}

pub(super) fn first_lod_end(payload: &[u8], faces: usize) -> Option<usize> {
    for start in 0..payload.len().saturating_sub(4) {
        let count = u32_at(payload, start).ok()? as usize;
        if !(2..=64).contains(&count) || start + 4 + count * 4 > payload.len() {
            continue;
        }
        let offsets = (0..count)
            .map(|index| u32_at(payload, start + 4 + index * 4).ok())
            .collect::<Option<Vec<_>>>()?;
        if offsets.first() == Some(&0)
            && offsets.last().copied() == Some(faces as u32)
            && offsets.windows(2).all(|window| window[0] <= window[1])
        {
            return offsets.get(1).copied().map(|end| end as usize);
        }
    }
    None
}

pub(super) fn mesh_bounds(vertices: &[MeshVertex]) -> Result<([f32; 3], [f32; 3]), String> {
    let first = vertices
        .first()
        .ok_or_else(|| "mesh has no vertices".to_string())?
        .position;
    let mut minimum = first;
    let mut maximum = first;
    for vertex in vertices.iter().skip(1) {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(vertex.position[axis]);
            maximum[axis] = maximum[axis].max(vertex.position[axis]);
        }
    }
    let center = [
        (minimum[0] + maximum[0]) * 0.5,
        (minimum[1] + maximum[1]) * 0.5,
        (minimum[2] + maximum[2]) * 0.5,
    ];
    let extent = [
        (maximum[0] - minimum[0]).max(0.0001),
        (maximum[1] - minimum[1]).max(0.0001),
        (maximum[2] - minimum[2]).max(0.0001),
    ];
    Ok((center, extent))
}

pub(super) fn parse_v2_header(data: &[u8], cursor: &mut usize) -> Result<Header, String> {
    let row = take(data, cursor, 12)?;
    if u16_at(row, 0)? != 12 {
        return Err("mesh v2 header size is invalid".to_string());
    }
    Ok(Header {
        vertex_stride: row[2] as usize,
        face_stride: row[3] as usize,
        vertices: u32_at(row, 4)? as usize,
        faces: u32_at(row, 8)? as usize,
        lods: 0,
        bones: 0,
        bone_names: 0,
        subsets: 0,
        padding: 0,
        facs: 0,
    })
}

pub(super) fn parse_v3_header(data: &[u8], cursor: &mut usize) -> Result<Header, String> {
    let row = take(data, cursor, 16)?;
    if u16_at(row, 0)? != 16 {
        return Err("mesh v3 header size is invalid".to_string());
    }
    Ok(Header {
        vertex_stride: row[2] as usize,
        face_stride: row[3] as usize,
        vertices: u32_at(row, 8)? as usize,
        faces: u32_at(row, 12)? as usize,
        lods: u16_at(row, 6)? as usize,
        bones: 0,
        bone_names: 0,
        subsets: 0,
        padding: 0,
        facs: 0,
    })
}

pub(super) fn parse_v4_header(data: &[u8], cursor: &mut usize) -> Result<Header, String> {
    parse_modern_header(take(data, cursor, 24)?, false)
}

pub(super) fn parse_v5_header(data: &[u8], cursor: &mut usize) -> Result<Header, String> {
    parse_modern_header(take(data, cursor, 32)?, true)
}

pub(super) fn parse_modern_header(row: &[u8], v5: bool) -> Result<Header, String> {
    let expected = if v5 { 32 } else { 24 };
    if u16_at(row, 0)? as usize != expected {
        return Err("modern mesh header size is invalid".to_string());
    }
    Ok(Header {
        vertex_stride: 40,
        face_stride: 12,
        vertices: u32_at(row, 4)? as usize,
        faces: u32_at(row, 8)? as usize,
        lods: u16_at(row, 12)? as usize,
        bones: u16_at(row, 14)? as usize,
        bone_names: u32_at(row, 16)? as usize,
        subsets: u16_at(row, 20)? as usize,
        padding: row[23] as usize,
        facs: if v5 { u32_at(row, 28)? as usize } else { 0 },
    })
}

pub(super) fn validate_header(header: Header) -> Result<(), String> {
    if header.vertices == 0
        || header.faces == 0
        || header.vertices > __MAX_VERTICES
        || header.faces > __MAX_FACES
        || header.bones > __MAX_BONES
        || header.vertex_stride < 12
        || header.face_stride < 12
    {
        return Err("mesh header exceeds supported limits".to_string());
    }
    Ok(())
}

pub(super) fn take<'a>(
    data: &'a [u8],
    cursor: &mut usize,
    count: usize,
) -> Result<&'a [u8], String> {
    let value = slice(data, *cursor, count)?;
    *cursor = cursor
        .checked_add(count)
        .ok_or_else(|| "mesh cursor overflowed".to_string())?;
    Ok(value)
}

pub(super) fn slice(data: &[u8], offset: usize, count: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(count)
        .ok_or_else(|| "mesh range overflowed".to_string())?;
    data.get(offset..end)
        .ok_or_else(|| "mesh data is truncated".to_string())
}

pub(super) fn checked(left: usize, right: usize) -> Result<usize, String> {
    left.checked_mul(right)
        .ok_or_else(|| "mesh size overflowed".to_string())
}

pub(super) fn u16_at(data: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        slice(data, offset, 2)?.try_into().unwrap(),
    ))
}

pub(super) fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        slice(data, offset, 4)?.try_into().unwrap(),
    ))
}

pub(super) fn f32_at(data: &[u8], offset: usize) -> Result<f32, String> {
    let value = f32::from_le_bytes(slice(data, offset, 4)?.try_into().unwrap());
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| "mesh contains a non-finite float".to_string())
}

pub(super) fn c_string(data: &[u8], offset: usize) -> Result<String, String> {
    let tail = data
        .get(offset..)
        .ok_or_else(|| "mesh bone name offset is invalid".to_string())?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(tail.len());
    std::str::from_utf8(&tail[..end])
        .map(str::to_string)
        .map_err(|_| "mesh bone name is invalid utf-8".to_string())
}
