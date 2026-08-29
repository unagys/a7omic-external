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

mod chunked;
use chunked::*;
#[path = "mesh_asset/normal.rs"]
mod normal;
use normal::*;

#[cfg(test)]
#[path = "mesh_asset_tests.rs"]
mod tests;
