use std::sync::Arc;

use crate::shared::frame::MeshVertex;
use crate::shared::math::Mat4;

#[path = "mesh_asset_v1.rs"]
mod v1;

const __MAX_VERTICES: usize = 2_000_000;
const __MAX_FACES: usize = 4_000_000;
const __MAX_BONES: usize = 256;

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(super) struct MeshBone {
    pub(super) name: String,
    pub(super) parent: Option<u16>,
    pub(super) bind: Mat4,
}

#[derive(Clone, Debug)]
pub(super) struct MeshAsset {
    pub(super) vertices: Arc<[MeshVertex]>,
    pub(super) indices: Arc<[u32]>,
    pub(super) bones: Arc<[MeshBone]>,
    pub(super) center: [f32; 3],
    pub(super) extent: [f32; 3],
}

#[derive(Clone, Copy)]
struct Header {
    vertex_stride: usize,
    face_stride: usize,
    vertices: usize,
    faces: usize,
    lods: usize,
    bones: usize,
    bone_names: usize,
    subsets: usize,
    padding: usize,
    facs: usize,
}

#[derive(Clone, Copy)]
struct MeshSubset {
    vertices_begin: usize,
    vertices_length: usize,
    bone_indices: [u16; 26],
    bone_count: usize,
}

pub(super) fn parse_mesh(data: &[u8]) -> Result<MeshAsset, String> {
    let version = data
        .get(..12)
        .ok_or_else(|| "mesh header is truncated".to_string())?;
    let mut cursor = data
        .iter()
        .position(|byte| *byte == b'\n')
        .map(|position| position + 1)
        .ok_or_else(|| "mesh version line is missing".to_string())?;
    let header = match version {
        b"version 1.00" => return v1::parse(data, cursor, 0.5),
        b"version 1.01" => return v1::parse(data, cursor, 1.0),
        b"version 2.00" => parse_v2_header(data, &mut cursor)?,
        b"version 3.00" | b"version 3.01" => parse_v3_header(data, &mut cursor)?,
        b"version 4.00" | b"version 4.01" => parse_v4_header(data, &mut cursor)?,
        b"version 5.00" | b"version 5.01" => parse_v5_header(data, &mut cursor)?,
        b"version 6.00" | b"version 7.00" => return parse_chunked(data),
        _ => {
            let label = String::from_utf8_lossy(version);
            return Err(format!("mesh version {label:?} is unsupported"));
        }
    };
    validate_header(header)?;

    let vertex_bytes = take(
        data,
        &mut cursor,
        checked(header.vertices, header.vertex_stride)?,
    )?;
    let mut vertices = Vec::with_capacity(header.vertices);
    for index in 0..header.vertices {
        let start = checked(index, header.vertex_stride)?;
        let row = slice(vertex_bytes, start, header.vertex_stride)?;
        vertices.push(MeshVertex {
            position: [f32_at(row, 0)?, f32_at(row, 4)?, f32_at(row, 8)?],
            normal: [f32_at(row, 12)?, f32_at(row, 16)?, f32_at(row, 20)?],
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        });
    }

    let envelopes = if header.bones > 0 {
        Some(take(data, &mut cursor, checked(header.vertices, 8)?)?.to_vec())
    } else {
        None
    };

    let face_bytes = take(
        data,
        &mut cursor,
        checked(header.faces, header.face_stride)?,
    )?;
    let mut indices = Vec::with_capacity(checked(header.faces, 3)?);
    for index in 0..header.faces {
        let row = slice(
            face_bytes,
            checked(index, header.face_stride)?,
            header.face_stride,
        )?;
        indices.extend([u32_at(row, 0)?, u32_at(row, 4)?, u32_at(row, 8)?]);
    }

    let lod_bytes = take(data, &mut cursor, checked(header.lods, 4)?)?;
    if header.lods > 1 {
        let face_count = u32_at(lod_bytes, 4)? as usize;
        if face_count <= header.faces {
            indices.truncate(checked(face_count, 3)?);
        }
    }

    let bone_bytes = take(data, &mut cursor, checked(header.bones, 60)?)?;
    let names = take(data, &mut cursor, header.bone_names)?;
    let bones = parse_bones(bone_bytes, names, header.bones)?;
    let subset_bytes = take(data, &mut cursor, checked(header.subsets, 72)?)?;
    let subsets = parse_subsets(subset_bytes, header.subsets)?;
    if let Some(envelopes) = envelopes {
        apply_skinning(&mut vertices, &envelopes, &subsets, bones.len())?;
    }
    take(data, &mut cursor, header.padding)?;
    take(data, &mut cursor, header.facs)?;
    if cursor != data.len() {
        return Err("mesh has unexpected trailing data".to_string());
    }
    if indices
        .iter()
        .any(|index| *index as usize >= vertices.len())
    {
        return Err("mesh face references an invalid vertex".to_string());
    }
    if vertices.iter().any(|vertex| {
        vertex
            .joints
            .iter()
            .any(|joint| *joint as usize >= header.bones.max(1))
    }) {
        return Err("mesh envelope references an invalid bone".to_string());
    }

    ensure_normals(&mut vertices, &indices)?;
    let (center, extent) = mesh_bounds(&vertices)?;
    Ok(MeshAsset {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        bones: Arc::from(bones),
        center,
        extent,
    })
}

pub(super) fn from_memory_geometry(
    mut vertices: Vec<MeshVertex>,
    indices: Vec<u32>,
) -> Result<MeshAsset, String> {
    if vertices.is_empty()
        || vertices.len() > __MAX_VERTICES
        || indices.is_empty()
        || indices.len() % 3 != 0
        || indices.len() / 3 > __MAX_FACES
        || indices
            .iter()
            .any(|index| *index as usize >= vertices.len())
    {
        return Err("memory mesh geometry is invalid".to_string());
    }
    ensure_normals(&mut vertices, &indices)?;
    let (center, extent) = mesh_bounds(&vertices)?;
    Ok(MeshAsset {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        bones: Arc::from([]),
        center,
        extent,
    })
}

fn parse_chunked(data: &[u8]) -> Result<MeshAsset, String> {
    use draco_oxide_core::attribute::{AttributeType, ComponentDataType};
    use draco_oxide_core::types::{NdVector, PointIdx, Vector};

    let mut cursor = data
        .iter()
        .position(|byte| *byte == b'\n')
        .map(|position| position + 1)
        .ok_or_else(|| "mesh version line is missing".to_string())?;
    let mut core = None;
    let mut lods = None;
    let mut skinning = None;
    while cursor < data.len() {
        let header = slice(data, cursor, 16)?;
        let version = u32_at(header, 8)?;
        let size = u32_at(header, 12)? as usize;
        cursor = cursor
            .checked_add(16)
            .ok_or_else(|| "mesh cursor overflowed".to_string())?;
        let payload = slice(data, cursor, size)?;
        cursor = cursor
            .checked_add(size)
            .ok_or_else(|| "mesh cursor overflowed".to_string())?;
        let tag = header[..8]
            .split(|byte| *byte == 0)
            .next()
            .unwrap_or_default();
        match tag {
            b"COREMESH" if version >= 2 => core = Some(payload),
            b"COREMESH" => {
                return Err("mesh v6 uncompressed core is unsupported".to_string());
            }
            b"LODS" => lods = Some(payload),
            b"SKINNING" => skinning = Some((version, payload)),
            _ => {}
        }
    }
    let core = core.ok_or_else(|| "mesh container has no core geometry".to_string())?;
    let blob_size = u32_at(core, 0)? as usize;
    let blob = slice(core, 4, blob_size)?;
    let decoded = draco_oxide_decoder::decode_mesh(blob)
        .map_err(|error| format!("mesh draco decode failed: {error}"))?;
    let position = decoded
        .attributes
        .iter()
        .find(|attribute| attribute.get_attribute_type() == AttributeType::Position)
        .ok_or_else(|| "mesh draco stream has no position attribute".to_string())?;
    if position.get_component_type() != ComponentDataType::F32
        || position.get_num_components() != 3
        || position.len() == 0
        || position.len() > __MAX_VERTICES
    {
        return Err("mesh draco position attribute is invalid".to_string());
    }
    let normal = decoded.attributes.iter().find(|attribute| {
        attribute.get_attribute_type() == AttributeType::Normal
            && attribute.get_component_type() == ComponentDataType::F32
            && attribute.get_num_components() == 3
            && attribute.len() == position.len()
    });
    let mut vertices = (0..position.len())
        .map(|index| {
            let value = position.get::<NdVector<3, f32>, 3>(PointIdx::from(index));
            let normal = normal
                .map(|normal| normal.get::<NdVector<3, f32>, 3>(PointIdx::from(index)))
                .map(|normal| [*normal.get(0), *normal.get(1), *normal.get(2)])
                .unwrap_or([0.0; 3]);
            MeshVertex {
                position: [*value.get(0), *value.get(1), *value.get(2)],
                normal,
                joints: [0; 4],
                weights: [1.0, 0.0, 0.0, 0.0],
            }
        })
        .collect::<Vec<_>>();
    let mut indices = decoded
        .faces
        .iter()
        .flat_map(|face| face.map(|index| usize::from(index) as u32))
        .collect::<Vec<_>>();
    if let Some(end) = lods.and_then(|payload| first_lod_end(payload, indices.len() / 3)) {
        indices.truncate(end.saturating_mul(3));
    }
    if indices.is_empty() || indices.len() / 3 > __MAX_FACES {
        return Err("mesh draco face buffer is invalid".to_string());
    }
    if indices
        .iter()
        .any(|index| *index as usize >= vertices.len())
    {
        return Err("mesh face references an invalid vertex".to_string());
    }
    let bones = if let Some((version, payload)) = skinning {
        if version != 1 {
            return Err(format!("mesh skinning version {version} is unsupported"));
        }
        parse_skinning(payload, &mut vertices)?
    } else {
        Vec::new()
    };
    ensure_normals(&mut vertices, &indices)?;
    let (center, extent) = mesh_bounds(&vertices)?;
    Ok(MeshAsset {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        bones: Arc::from(bones),
        center,
        extent,
    })
}

fn parse_skinning(data: &[u8], vertices: &mut [MeshVertex]) -> Result<Vec<MeshBone>, String> {
    let mut cursor = 0;
    let vertex_count = u32_at(take(data, &mut cursor, 4)?, 0)? as usize;
    if vertex_count != vertices.len() {
        return Err("mesh skinning vertex count does not match geometry".to_string());
    }
    let envelopes = take(data, &mut cursor, checked(vertex_count, 8)?)?;
    let bone_count = u32_at(take(data, &mut cursor, 4)?, 0)? as usize;
    if bone_count == 0 || bone_count > __MAX_BONES {
        return Err("mesh skinning bone count is invalid".to_string());
    }
    let bone_bytes = take(data, &mut cursor, checked(bone_count, 60)?)?;
    let name_size = u32_at(take(data, &mut cursor, 4)?, 0)? as usize;
    let names = take(data, &mut cursor, name_size)?;
    let subset_count = u32_at(take(data, &mut cursor, 4)?, 0)? as usize;
    let subset_bytes = take(data, &mut cursor, checked(subset_count, 72)?)?;
    if cursor != data.len() {
        return Err("mesh skinning has unexpected trailing data".to_string());
    }
    let bones = parse_bones(bone_bytes, names, bone_count)?;
    let subsets = parse_subsets(subset_bytes, subset_count)?;
    apply_skinning(vertices, envelopes, &subsets, bones.len())?;
    Ok(bones)
}

fn parse_bones(data: &[u8], names: &[u8], count: usize) -> Result<Vec<MeshBone>, String> {
    let mut bones = Vec::with_capacity(count);
    for index in 0..count {
        let row = slice(data, checked(index, 60)?, 60)?;
        let name_offset = u32_at(row, 0)? as usize;
        let parent = u16_at(row, 4)?;
        if parent != u16::MAX && parent as usize >= count {
            return Err("mesh bone has an invalid parent".to_string());
        }
        bones.push(MeshBone {
            name: c_string(names, name_offset)?,
            parent: (parent != u16::MAX).then_some(parent),
            bind: Mat4 {
                data: [
                    f32_at(row, 12)?,
                    f32_at(row, 16)?,
                    f32_at(row, 20)?,
                    f32_at(row, 48)?,
                    f32_at(row, 24)?,
                    f32_at(row, 28)?,
                    f32_at(row, 32)?,
                    f32_at(row, 52)?,
                    f32_at(row, 36)?,
                    f32_at(row, 40)?,
                    f32_at(row, 44)?,
                    f32_at(row, 56)?,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ],
            },
        });
    }
    Ok(bones)
}

fn parse_subsets(data: &[u8], count: usize) -> Result<Vec<MeshSubset>, String> {
    let mut subsets = Vec::with_capacity(count);
    for index in 0..count {
        let row = slice(data, checked(index, 72)?, 72)?;
        let bone_count = u16_at(row, 16)? as usize;
        if bone_count > 26 {
            return Err("mesh subset has too many bones".to_string());
        }
        let mut bone_indices = [0; 26];
        for (bone, target) in bone_indices.iter_mut().enumerate().take(bone_count) {
            *target = u16_at(row, 18 + bone * 2)?;
        }
        subsets.push(MeshSubset {
            vertices_begin: u32_at(row, 8)? as usize,
            vertices_length: u32_at(row, 12)? as usize,
            bone_indices,
            bone_count,
        });
    }
    Ok(subsets)
}

fn apply_skinning(
    vertices: &mut [MeshVertex],
    envelopes: &[u8],
    subsets: &[MeshSubset],
    bone_count: usize,
) -> Result<(), String> {
    if envelopes.len() != checked(vertices.len(), 8)? {
        return Err("mesh skinning envelope count is invalid".to_string());
    }
    let mut subset_for_vertex = vec![None; vertices.len()];
    for subset in subsets {
        let end = subset
            .vertices_begin
            .checked_add(subset.vertices_length)
            .ok_or_else(|| "mesh subset vertex range overflowed".to_string())?;
        if end > vertices.len() {
            return Err("mesh subset references an invalid vertex".to_string());
        }
        for target in &mut subset_for_vertex[subset.vertices_begin..end] {
            *target = Some(*subset);
        }
    }
    for (index, vertex) in vertices.iter_mut().enumerate() {
        let row = slice(envelopes, checked(index, 8)?, 8)?;
        let subset = subset_for_vertex[index];
        for influence in 0..4 {
            let weight = row[4 + influence];
            if weight == 0 {
                vertex.joints[influence] = 0;
                vertex.weights[influence] = 0.0;
                continue;
            }
            let joint = row[influence] as usize;
            let resolved = match subset {
                Some(subset) => {
                    if joint >= subset.bone_count {
                        return Err("mesh envelope references an invalid subset bone".to_string());
                    }
                    subset.bone_indices[joint] as usize
                }
                None => joint,
            };
            if resolved >= bone_count {
                return Err("mesh envelope references an invalid bone".to_string());
            }
            vertex.joints[influence] = resolved as u32;
            vertex.weights[influence] = weight as f32 / 255.0;
        }
    }
    Ok(())
}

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

fn normal_length(normal: [f32; 3]) -> Option<f32> {
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    (length.is_finite() && length > 0.00001).then_some(length)
}

fn normalized(normal: [f32; 3]) -> Option<[f32; 3]> {
    let length = normal_length(normal)?;
    Some([normal[0] / length, normal[1] / length, normal[2] / length])
}

fn first_lod_end(payload: &[u8], faces: usize) -> Option<usize> {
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

fn mesh_bounds(vertices: &[MeshVertex]) -> Result<([f32; 3], [f32; 3]), String> {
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

fn parse_v2_header(data: &[u8], cursor: &mut usize) -> Result<Header, String> {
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

fn parse_v3_header(data: &[u8], cursor: &mut usize) -> Result<Header, String> {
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

fn parse_v4_header(data: &[u8], cursor: &mut usize) -> Result<Header, String> {
    parse_modern_header(take(data, cursor, 24)?, false)
}

fn parse_v5_header(data: &[u8], cursor: &mut usize) -> Result<Header, String> {
    parse_modern_header(take(data, cursor, 32)?, true)
}

fn parse_modern_header(row: &[u8], v5: bool) -> Result<Header, String> {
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

fn validate_header(header: Header) -> Result<(), String> {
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

fn take<'a>(data: &'a [u8], cursor: &mut usize, count: usize) -> Result<&'a [u8], String> {
    let value = slice(data, *cursor, count)?;
    *cursor = cursor
        .checked_add(count)
        .ok_or_else(|| "mesh cursor overflowed".to_string())?;
    Ok(value)
}

fn slice(data: &[u8], offset: usize, count: usize) -> Result<&[u8], String> {
    let end = offset
        .checked_add(count)
        .ok_or_else(|| "mesh range overflowed".to_string())?;
    data.get(offset..end)
        .ok_or_else(|| "mesh data is truncated".to_string())
}

fn checked(left: usize, right: usize) -> Result<usize, String> {
    left.checked_mul(right)
        .ok_or_else(|| "mesh size overflowed".to_string())
}

fn u16_at(data: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        slice(data, offset, 2)?.try_into().unwrap(),
    ))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        slice(data, offset, 4)?.try_into().unwrap(),
    ))
}

fn f32_at(data: &[u8], offset: usize) -> Result<f32, String> {
    let value = f32::from_le_bytes(slice(data, offset, 4)?.try_into().unwrap());
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| "mesh contains a non-finite float".to_string())
}

fn c_string(data: &[u8], offset: usize) -> Result<String, String> {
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

#[cfg(test)]
#[path = "mesh_asset_tests.rs"]
mod tests;
