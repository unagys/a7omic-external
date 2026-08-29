use super::*;

pub(super) fn parse_chunked(data: &[u8]) -> Result<MeshAsset, String> {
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

pub(super) fn parse_bones(
    data: &[u8],
    names: &[u8],
    count: usize,
) -> Result<Vec<MeshBone>, String> {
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

pub(super) fn parse_subsets(data: &[u8], count: usize) -> Result<Vec<MeshSubset>, String> {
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

pub(super) fn apply_skinning(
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
