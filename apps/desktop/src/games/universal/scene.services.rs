use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use super::{PlayerData, VisibilityObb};
use crate::games::esp::Frustum;
use crate::offsets;
use crate::process::TargetProcess;
use crate::sdk::Instance;
use crate::settings::UniversalEspSettings;
use crate::shared::frame::{DepthMesh, ExactMeshStyle, ExactScene};
use crate::shared::render::{parse_color, with_alpha};
use crate::shared::shared_math::{Mat3, Mat4, Vec3};

const __retry_delay: Duration = Duration::from_secs(30);
const __rescan_delay: Duration = Duration::from_secs(2);
const __max_world_asset_requests: usize = 8;

#[derive(Clone, Copy)]
struct PartPose {
    position: Vec3,
    rotation: Mat3,
}

enum PoseRequest {
    Bind(TargetProcess),
    Scan(Arc<[usize]>),
}

struct PoseResult {
    poses: HashMap<usize, PartPose>,
}

pub(crate) mod assets {
    use std::fs;
    use std::io::Read;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, Sender};
    use std::time::{Duration, Instant};

    use self::mesh::{MeshAsset, from_memory_geometry, parse_mesh};
    use crate::offsets;
    use crate::process::{ProcessIo, TargetProcess};
    use crate::sdk::{Instance, read_string};
    use crate::shared::frame::MeshVertex;
    use crate::shared::shared_math::Vec3;

    const __max_mesh_bytes: usize = 80 * 1024 * 1024;
    const __asset_delivery: &str = "https://assetdelivery.roblox.com/v1/asset/";

    pub(crate) mod mesh {
        use std::sync::Arc;

        use crate::shared::frame::MeshVertex;
        use crate::shared::shared_math::Mat4;

        mod v1 {
            use std::sync::Arc;

            use super::{__max_faces, __max_vertices, MeshAsset, checked, ensure_normals, mesh_bounds};
            use crate::shared::frame::MeshVertex;

            pub(super) fn parse(data: &[u8], mut cursor: usize, scale: f32) -> Result<MeshAsset, String> {

                let count_end = data[cursor..]
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .map(|position| cursor + position)
                    .ok_or_else(|| "mesh v1 face count line is missing".to_string())?;
                let faces = std::str::from_utf8(&data[cursor..count_end])
                    .map_err(|_| "mesh v1 face count is not utf-8".to_string())?
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| "mesh v1 face count is invalid".to_string())?;
                let vertex_count = checked(faces, 3)?;
                if faces == 0 || faces > __max_faces || vertex_count > __max_vertices {
                    return Err("mesh v1 exceeds supported limits".to_string());
                }
                cursor = count_end + 1;
                let source =
                    std::str::from_utf8(&data[cursor..]).map_err(|_| "mesh v1 data is not utf-8".to_string())?;
                let vector_count = checked(faces, 9)?;
                let mut vectors = Vec::with_capacity(vector_count);
                for chunk in source.split('[').skip(1) {

                    let value = chunk
                        .split_once(']')
                        .map(|(value, _)| value)
                        .ok_or_else(|| "mesh v1 vector is unterminated".to_string())?;
                    let components = value
                        .split(',')
                        .map(|component| {
                            component.trim().parse::<f32>().map_err(|_| "mesh v1 vector is invalid".to_string())
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    if components.len() != 3 || components.iter().any(|value| !value.is_finite()) {
                        return Err("mesh v1 vector is invalid".to_string());
                    }
                    vectors.push([components[0], components[1], components[2]]);

                }
                if vectors.len() != vector_count {
                    return Err("mesh v1 vector count does not match its faces".to_string());
                }
                let mut vertices = vectors
                    .chunks_exact(3)
                    .map(|vectors| MeshVertex {
                        position: [vectors[0][0] * scale, vectors[0][1] * scale, vectors[0][2] * scale],
                        normal: vectors[1],
                        joints: [0; 4],
                        weights: [1.0, 0.0, 0.0, 0.0],
                    })
                    .collect::<Vec<_>>();
                let indices = (0..vertex_count as u32).collect::<Vec<_>>();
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
        }

        const __max_vertices: usize = 2_000_000;
        const __max_faces: usize = 4_000_000;
        const __max_bones: usize = 256;

        #[derive(Clone, Debug)]
        #[allow(dead_code)]
        pub(in crate::games::universal::engine) struct MeshBone {
            pub(in crate::games::universal::engine) name: String,
            pub(in crate::games::universal::engine) parent: Option<u16>,
            pub(in crate::games::universal::engine) bind: Mat4,
        }

        #[derive(Clone, Debug)]
        pub(crate) struct MeshAsset {
            pub(crate) vertices: Arc<[MeshVertex]>,
            pub(crate) indices: Arc<[u32]>,
            pub(in crate::games::universal::engine) bones: Arc<[MeshBone]>,
            pub(crate) center: [f32; 3],
            pub(crate) extent: [f32; 3],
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

        pub(crate) fn parse_mesh(data: &[u8]) -> Result<MeshAsset, String> {

            let version = data.get(..12).ok_or_else(|| "mesh header is truncated".to_string())?;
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

            let vertex_bytes = take(data, &mut cursor, checked(header.vertices, header.vertex_stride)?)?;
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

            let face_bytes = take(data, &mut cursor, checked(header.faces, header.face_stride)?)?;
            let mut indices = Vec::with_capacity(checked(header.faces, 3)?);
            for index in 0..header.faces {

                let row = slice(face_bytes, checked(index, header.face_stride)?, header.face_stride)?;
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
            if indices.iter().any(|index| *index as usize >= vertices.len()) {
                return Err("mesh face references an invalid vertex".to_string());
            }
            if vertices
                .iter()
                .any(|vertex| {
                    vertex
                        .joints
                        .iter()
                        .any(|joint| *joint as usize >= header.bones.max(1))
                })
            {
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

        pub(in crate::games::universal::engine) fn from_memory_geometry(
            mut vertices: Vec<MeshVertex>,
            indices: Vec<u32>,
        ) -> Result<MeshAsset, String> {

            if vertices.is_empty()
                || vertices.len() > __max_vertices
                || indices.is_empty()
                || indices.len() % 3 != 0
                || indices.len() / 3 > __max_faces
                || indices.iter().any(|index| *index as usize >= vertices.len())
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

        mod chunked {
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
                    cursor = cursor.checked_add(16).ok_or_else(|| "mesh cursor overflowed".to_string())?;
                    let payload = slice(data, cursor, size)?;
                    cursor = cursor.checked_add(size).ok_or_else(|| "mesh cursor overflowed".to_string())?;
                    let tag = header[..8].split(|byte| *byte == 0).next().unwrap_or_default();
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
                    || position.len() > __max_vertices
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
                if indices.is_empty() || indices.len() / 3 > __max_faces {
                    return Err("mesh draco face buffer is invalid".to_string());
                }
                if indices.iter().any(|index| *index as usize >= vertices.len()) {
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
                if bone_count == 0 || bone_count > __max_bones {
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

            pub(super) fn parse_bones(data: &[u8], names: &[u8], count: usize) -> Result<Vec<MeshBone>, String> {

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
        }
        use chunked::*;
        mod normal {
            use super::*;

            pub(super) fn ensure_normals(vertices: &mut [MeshVertex], indices: &[u32]) -> Result<(), String> {

                let valid = vertices.iter().all(|vertex| normal_length(vertex.normal).is_some());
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

                let first = vertices.first().ok_or_else(|| "mesh has no vertices".to_string())?.position;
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
                    || header.vertices > __max_vertices
                    || header.faces > __max_faces
                    || header.bones > __max_bones
                    || header.vertex_stride < 12
                    || header.face_stride < 12
                {
                    return Err("mesh header exceeds supported limits".to_string());
                }
                Ok(())

            }

            pub(super) fn take<'a>(data: &'a [u8], cursor: &mut usize, count: usize) -> Result<&'a [u8], String> {

                let value = slice(data, *cursor, count)?;
                *cursor = cursor.checked_add(count).ok_or_else(|| "mesh cursor overflowed".to_string())?;
                Ok(value)

            }

            pub(super) fn slice(data: &[u8], offset: usize, count: usize) -> Result<&[u8], String> {

                let end = offset.checked_add(count).ok_or_else(|| "mesh range overflowed".to_string())?;
                data.get(offset..end).ok_or_else(|| "mesh data is truncated".to_string())

            }

            pub(super) fn checked(left: usize, right: usize) -> Result<usize, String> {

                left.checked_mul(right).ok_or_else(|| "mesh size overflowed".to_string())

            }

            pub(super) fn u16_at(data: &[u8], offset: usize) -> Result<u16, String> {

                Ok(u16::from_le_bytes(slice(data, offset, 2)?.try_into().unwrap()))

            }

            pub(super) fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {

                Ok(u32::from_le_bytes(slice(data, offset, 4)?.try_into().unwrap()))

            }

            pub(super) fn f32_at(data: &[u8], offset: usize) -> Result<f32, String> {

                let value = f32::from_le_bytes(slice(data, offset, 4)?.try_into().unwrap());
                value.is_finite().then_some(value).ok_or_else(|| "mesh contains a non-finite float".to_string())

            }

            pub(super) fn c_string(data: &[u8], offset: usize) -> Result<String, String> {

                let tail = data.get(offset..).ok_or_else(|| "mesh bone name offset is invalid".to_string())?;
                let end = tail.iter().position(|byte| *byte == 0).unwrap_or(tail.len());
                std::str::from_utf8(&tail[..end])
                    .map(str::to_string)
                    .map_err(|_| "mesh bone name is invalid utf-8".to_string())

            }
        }
        use normal::*;

        #[cfg(test)]
        #[path = "../../../../../tests/unit/games/universal/scene.services/assets/mesh/inline_mesh_asset_tests.rs"]
        mod mesh_asset_tests;
    }

    mod native_shape {
        use crate::offsets;
        use crate::process::{ProcessIo, read_value};
        use crate::sdk::Instance;

        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
        pub(crate) enum NativeShape {
            Block,
            Ball,
            Cylinder,
            Wedge,
            CornerWedge,
        }

        pub(crate) fn read_native_shape(
            process: &dyn ProcessIo,
            address: usize,
            class: &str,
        ) -> Result<Option<NativeShape>, ()> {

            let shape = match class {

                "WedgePart" => NativeShape::Wedge,
                "CornerWedgePart" => NativeShape::CornerWedge,
                "Part" | "SpawnLocation" | "Seat" => {

                    let field = address.checked_add(offsets::base_part::__shape).ok_or(())?;
                    match read_value::<u8>(process, field).map_err(|_| ())? {

                        0 => NativeShape::Ball,
                        1 => NativeShape::Block,
                        2 => NativeShape::Cylinder,
                        3 => NativeShape::Wedge,
                        4 => NativeShape::CornerWedge,
                        _ => return Ok(None),

                    }

                }
                _ => return Ok(None),

            };
            // a mesh child replaces the parent's visible shape, including scale and offset.
            for child in Instance::new(process, address).children_complete(4_096).map_err(|_| ())? {

                let class = child.class().map_err(|_| ())?;
                if class.is_empty() {
                    return Err(());
                }
                if matches!(
                    class.as_str(),
                    "SpecialMesh" | "BlockMesh" | "CylinderMesh" | "FileMesh" | "BevelMesh"
                ) {
                    return Ok(None);
                }

            }
            Ok(Some(shape))

        }
    }
    pub(crate) use native_shape::{NativeShape, read_native_shape};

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
        Body(Vec3),
    }

    /**BEGIN character mesh fit */
    pub(super) fn character_fit(body_part: u32) -> MeshFit {

        let size = match body_part {

            0 => Vec3 { x: 2.0, y: 1.0, z: 1.0 },
            1 => Vec3 { x: 2.0, y: 2.0, z: 1.0 },
            _ => Vec3 { x: 1.0, y: 2.0, z: 1.0 },

        };
        MeshFit::Body(size)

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

    const __resident_retry_delay: Duration = Duration::from_secs(2);

    #[derive(Default)]
    pub(crate) struct ResidentMeshState {
        roots: Vec<mesh_lru::Root>,
        retry_at: Option<Instant>,
    }

    impl ResidentMeshState {
        fn reset(&mut self) {

            self.roots.clear();
            self.retry_at = None;

        }

        fn refresh_roots(
            &mut self,
            now: Instant,
            mut current: impl FnMut(mesh_lru::Root) -> bool,
            discover: impl FnOnce() -> Vec<mesh_lru::Root>,
        ) {

            let had_roots = !self.roots.is_empty();
            self.roots.retain(|root| current(*root));
            let invalidated = had_roots && self.roots.is_empty();
            if !self.roots.is_empty() {

                self.retry_at = None;
                return;

            }
            if !invalidated && self.retry_at.is_some_and(|retry| now < retry) {
                return;
            }
            self.roots = discover();
            self.retry_at = self.roots.is_empty().then_some(now + __resident_retry_delay);

        }
    }

    #[cfg(test)]
    #[path = "../../../../tests/unit/games/universal/scene.services/assets/inline___resident_mesh_state_tests.rs"]
    mod resident_mesh_state_tests;

    pub(super) fn asset_worker(requests: Receiver<AssetRequest>, results: Sender<AssetResult>) {

        let mut process = None;
        let mut resident = ResidentMeshState::default();
        while let Ok(request) = requests.recv() {
            match request {

                AssetRequest::Bind(next) => {

                    process = Some(next);
                    resident.reset();

                }
                AssetRequest::Load { id, character } => {

                    let mesh = load_mesh(process.as_ref(), id, character, &mut resident).map(Arc::new);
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
        resident: &mut ResidentMeshState,
    ) -> Result<MeshAsset, String> {

        let cached = load_cached_mesh(id);
        match cached {

            Ok(mesh) => Ok(mesh),
            Err(cache_error) => {

                let process = process.ok_or_else(|| format!("mesh {id}: {cache_error}"))?;
                match load_memory_mesh(process, id, character, resident) {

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
            .get(format!("{__asset_delivery}?id={id}"))
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| error.to_string())?;
        if response.content_length().is_some_and(|length| length == 0 || length > __max_mesh_bytes as u64) {
            return Err("remote mesh size is invalid".to_string());
        }
        let mut data = Vec::new();

        response
            .take(__max_mesh_bytes as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|error| error.to_string())?;
        if data.is_empty() || data.len() > __max_mesh_bytes {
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
        resident: &mut ResidentMeshState,
    ) -> Result<MeshAsset, String> {

        let end = process
            .module_base
            .checked_add(process.module_size)
            .ok_or_else(|| "resident module bounds overflowed".to_string())?;
        let image = process.module_base..end;
        resident.refresh_roots(
            Instant::now(),
            |root| mesh_lru::current(process, root, &image),
            || {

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
                mesh_lru::discover(process, character, &image, &image_regions, &private_regions)

            },
        );
        resident
            .roots
            .iter()
            .find_map(|root| mesh_lru::load(process, *root, id, &image).ok())
            .ok_or_else(|| format!("mesh {id} is not in a current typed mesh cache"))

    }

    mod memory {
        use super::*;

        pub(super) fn heap_address(address: usize) -> bool {

            address >= 0x1_0000_0000 && address < 0x0000_8000_0000_0000 && address % 8 == 0

        }

        pub(super) fn read_file_mesh(process: &dyn ProcessIo, mesh_data: usize) -> Result<MeshAsset, String> {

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
            process.read_bytes(vertex_start, &mut vertex_bytes).map_err(|error| error.to_string())?;
            process.read_bytes(face_start, &mut face_bytes).map_err(|error| error.to_string())?;
            for (offset, expected) in [
                (0x00, vertex_start),
                (0x08, vertex_end),
                (0x10, vertex_capacity),
                (0x30, face_start),
                (0x38, face_end),
                (0x40, face_capacity),
            ] {

                let address =
                    mesh_data.checked_add(offset).ok_or_else(|| "memory mesh address overflowed".to_string())?;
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

        pub(super) fn valid_span(start: usize, end: usize, capacity: usize, stride: usize) -> Result<usize, String> {

            let size = end
                .checked_sub(start)
                .filter(|size| *size >= stride && *size <= __max_mesh_bytes && *size % stride == 0)
                .ok_or_else(|| "memory mesh span is invalid".to_string())?;
            if start == 0 || capacity < end || capacity - start > __max_mesh_bytes {
                return Err("memory mesh capacity is invalid".to_string());
            }
            Ok(size)

        }

        pub(super) fn read_usize(process: &dyn ProcessIo, address: usize) -> Result<usize, String> {

            let mut bytes = [0_u8; 8];
            process.read_bytes(address, &mut bytes).map_err(|error| error.to_string())?;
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
    }
    use memory::*;
    mod mesh_lru {
        use std::ops::Range;

        use crate::offsets::mesh_content_provider as fields;
        use crate::process::read_value;

        use super::{Instance, MeshAsset, ProcessIo, asset_id, heap_address, read_file_mesh, read_string};

        const __max_nodes: usize = 8192;
        const __rtti_bytes: usize = 1024;
        const __scan_bytes: usize = 1024 * 1024;
        const __local_scan_radius: usize = 512 * 1024 * 1024;
        const __cache_rtti: &[u8] = b".?AV?$MemEnforcedLRUCache@";

        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) struct Root {
            pub(super) cache: usize,
            provider: usize,
        }

        #[cfg(test)]
        pub(super) fn fixture_root(cache: usize, provider: usize) -> Root {

            Root { cache, provider }

        }

        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        struct Header {
            head: usize,
            count: usize,
            first: usize,
            last: usize,
        }

        struct Entry {
            header: Header,
            node: usize,
            links: [usize; 2],
            key: String,
            pointers: [usize; 4],
        }

        pub(super) fn discover(
            process: &dyn ProcessIo,
            anchor: usize,
            image: &Range<usize>,
            image_regions: &[Range<usize>],
            private_regions: &[Range<usize>],
        ) -> Vec<Root> {

            let mut instance = Instance::new(process, anchor);
            let mut seen = std::collections::HashSet::new();
            for _ in 0..64 {

                if !heap_address(instance.address) || !seen.insert(instance.address) {
                    return Vec::new();
                }
                let Ok(parent) = instance.parent() else {
                    return Vec::new();
                };
                let Some(parent) = parent else {
                    break;
                };
                instance = parent;

            }
            if instance.class().ok().is_none_or(|name| name.as_str() != "DataModel") {
                return Vec::new();
            }
            let mut provider = None;
            let Ok(children) = instance.children_complete(1024) else {
                return Vec::new();
            };
            for child in children {

                let Ok(class) = child.class() else {
                    continue;
                };
                if class.as_str() != "MeshContentProvider" {
                    continue;
                }
                if provider.replace(child.address).is_some() {
                    return Vec::new();
                }

            }
            let Some(provider) = provider else {
                return Vec::new();
            };
            let tables = cache_vtables(process, image, image_regions);
            let local_start = provider.saturating_sub(__local_scan_radius);
            let local_end = provider.saturating_add(__local_scan_radius);
            let local_regions = private_regions
                .iter()
                .filter_map(|region| {

                    let start = region.start.max(local_start);
                    let end = region.end.min(local_end);
                    (start < end).then_some(start..end)

                })
                .collect::<Vec<_>>();
            let mut roots = roots_for_regions(process, provider, image, &tables, &local_regions);
            if roots.is_empty() {
                roots = roots_for_regions(process, provider, image, &tables, private_regions);
            }
            roots.sort_unstable_by_key(|root| {
                std::cmp::Reverse(header(process, root.cache).map_or(0, |value| value.count))
            });
            roots.dedup_by_key(|root| root.cache);
            roots

        }

        fn roots_for_regions(
            process: &dyn ProcessIo,
            provider: usize,
            image: &Range<usize>,
            tables: &[usize],
            regions: &[Range<usize>],
        ) -> Vec<Root> {

            tables
                .iter()
                .flat_map(|table| scan(process, regions, &table.to_le_bytes(), 8))
                .map(|cache| Root { provider, cache })
                .filter(|root| current(process, *root, image))
                .collect()

        }

        pub(super) fn load(
            process: &dyn ProcessIo,
            root: Root,
            id: u64,
            image: &Range<usize>,
        ) -> Result<MeshAsset, String> {

            let entry = find(process, root, id, image)
                .ok_or_else(|| format!("mesh {id} is not in the current typed mesh cache"))?;
            let mesh = read_file_mesh(process, entry.pointers[2])?;
            if !entry_current(process, root, &entry, image) {
                return Err("resident mesh identity changed during the read".into());
            }
            Ok(mesh)

        }

        fn find(process: &dyn ProcessIo, root: Root, id: u64, image: &Range<usize>) -> Option<Entry> {

            if id == 0 || !current(process, root, image) {
                return None;
            }
            let header = header(process, root.cache)?;
            let mut node = header.first;
            let mut previous = header.head;
            let mut seen = std::collections::HashSet::new();
            let mut found = None;
            for _ in 0..header.count {

                if node == header.head || !heap_address(node) || !seen.insert(node) {
                    return None;
                }
                let links = [ptr(process, node, 0)?, ptr(process, node, 8)?];
                if links[1] != previous {
                    return None;
                }
                let key = read_string(process, node.checked_add(fields::__asset_id)?).ok()?;
                if asset_id(&key).or_else(|| key.parse::<u64>().ok()) == Some(id) {

                    let pointers = pointers(process, node, image)?;
                    let entry = Entry { header, node, links, key, pointers };
                    if found.replace(entry).is_some() {
                        return None;
                    }

                }
                previous = node;
                node = links[0];

            }
            if node != header.head || previous != header.last {
                return None;
            }
            found.filter(|entry| entry_current(process, root, entry, image))

        }

        fn header(process: &dyn ProcessIo, cache: usize) -> Option<Header> {

            let head = ptr(process, cache, fields::__head)?;
            let count = ptr(process, cache, fields::__count)?;
            if !heap_address(head) || count > __max_nodes {
                return None;
            }
            let first = ptr(process, head, 0)?;
            let last = ptr(process, head, 8)?;
            if !heap_address(first) || !heap_address(last) || (count == 0 && (first != head || last != head)) {
                return None;
            }
            Some(Header { head, count, first, last })

        }

        pub(super) fn current(process: &dyn ProcessIo, root: Root, image: &Range<usize>) -> bool {

            heap_address(root.provider)
                && heap_address(root.cache)
                && rtti(process, root.provider, image).is_some_and(|name| name == ".?AVMeshContentProvider@RBX@@")
                && rtti(process, root.cache, image).is_some_and(|name| {
                    name.contains("MemEnforcedLRUCache@") && name.contains("CachedItem@CacheableContentProvider@")
                })
                && header(process, root.cache).is_some_and(|value| value.count > 0)

        }

        fn cache_vtables(process: &dyn ProcessIo, image: &Range<usize>, image_regions: &[Range<usize>]) -> Vec<usize> {

            let mut tables = std::collections::HashSet::new();
            for name in scan(process, image_regions, __cache_rtti, 1) {

                let Some(text) = ascii(process, name) else {
                    continue;
                };
                if !text.contains("CachedItem@CacheableContentProvider@") {
                    continue;
                }
                let Some(descriptor) = name.checked_sub(16) else {
                    continue;
                };
                let Ok(type_rva) = u32::try_from(descriptor.saturating_sub(image.start)) else {
                    continue;
                };
                for field in scan(process, image_regions, &type_rva.to_le_bytes(), 4) {

                    let Some(locator) = field.checked_sub(12) else {
                        continue;
                    };
                    if read_value::<u32>(process, locator).ok() != Some(1)
                        || read_value::<u32>(process, locator + 20).ok().map(|value| value as usize)
                            != locator.checked_sub(image.start)
                    {
                        continue;
                    }
                    for slot in scan(process, image_regions, &locator.to_le_bytes(), 8) {
                        if let Some(table) = slot.checked_add(8)
                            && image.contains(&table)
                        {
                            tables.insert(table);
                        }
                    }

                }

            }
            tables.into_iter().collect()

        }

        fn scan(process: &dyn ProcessIo, regions: &[Range<usize>], needle: &[u8], stride: usize) -> Vec<usize> {

            if needle.is_empty() || stride == 0 {
                return Vec::new();
            }
            let mut found = std::collections::HashSet::new();
            for region in regions {

                let mut address = region.start;
                while address < region.end {

                    let step = (region.end - address).min(__scan_bytes);
                    let length = (region.end - address).min(step.saturating_add(needle.len() - 1));
                    let mut bytes = vec![0_u8; length];
                    if process.read_bytes(address, &mut bytes).is_ok() && length >= needle.len() {

                        let limit = if address + step < region.end {
                            step.min(length - needle.len() + 1)
                        } else {
                            length - needle.len() + 1
                        };
                        for index in (0..limit).step_by(stride) {
                            if bytes[index..].starts_with(needle) {
                                found.insert(address + index);
                            }
                        }

                    }
                    address = address.saturating_add(step);

                }

            }
            found.into_iter().collect()

        }

        fn ascii(process: &dyn ProcessIo, address: usize) -> Option<String> {

            let mut bytes = [0_u8; __rtti_bytes];
            process.read_bytes(address, &mut bytes).ok()?;
            let end = bytes.iter().position(|byte| *byte == 0)?;
            std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned)

        }

        fn entry_current(process: &dyn ProcessIo, root: Root, entry: &Entry, image: &Range<usize>) -> bool {

            current(process, root, image)
                && header(process, root.cache) == Some(entry.header)
                && ptr(process, entry.node, 0) == Some(entry.links[0])
                && ptr(process, entry.node, 8) == Some(entry.links[1])
                && ptr(process, entry.links[0], 8) == Some(entry.node)
                && ptr(process, entry.links[1], 0) == Some(entry.node)
                && entry
                    .node
                    .checked_add(fields::__asset_id)
                    .and_then(|address| read_string(process, address).ok())
                    .as_ref()
                    == Some(&entry.key)
                && pointers(process, entry.node, image) == Some(entry.pointers)

        }

        fn pointers(process: &dyn ProcessIo, node: usize, image: &Range<usize>) -> Option<[usize; 4]> {

            let item = ptr(process, node, fields::__cached_item)?;
            let item_ref = ptr(process, node, fields::__cached_item_ref)?;
            if !heap_address(item_ref)
                || item != item_ref.checked_add(0x18)?
                || !rtti(process, item_ref, image)?.contains("CachedItem@CacheableContentProvider@")
            {
                return None;
            }
            let mesh = ptr(process, item_ref, fields::__mesh_data)?;
            let mesh_ref = ptr(process, item_ref, fields::__mesh_data_ref)?;
            if !heap_address(mesh_ref)
                || mesh != mesh_ref.checked_add(0x18)?
                || !rtti(process, mesh_ref, image)?.contains("FileMeshData@RBX@@")
            {
                return None;
            }
            Some([item, item_ref, mesh, mesh_ref])

        }

        fn ptr(process: &dyn ProcessIo, address: usize, offset: usize) -> Option<usize> {

            read_value(process, address.checked_add(offset)?).ok()

        }

        fn rtti(process: &dyn ProcessIo, object: usize, image: &Range<usize>) -> Option<String> {

            let table = ptr(process, object, 0)?;
            if !image.contains(&table) || table % 8 != 0 {
                return None;
            }
            let locator = ptr(process, table.checked_sub(8)?, 0)?;
            if !image.contains(&locator) || locator.checked_add(24)? > image.end {
                return None;
            }
            if read_value::<u32>(process, locator).ok()? != 1 {
                return None;
            }
            let type_rva = read_value::<u32>(process, locator + 12).ok()? as usize;
            let self_rva = read_value::<u32>(process, locator + 20).ok()? as usize;
            if locator.checked_sub(self_rva)? != image.start {
                return None;
            }
            let address = image.start.checked_add(type_rva)?.checked_add(16)?;
            if !image.contains(&address) || address.checked_add(__rtti_bytes)? > image.end {
                return None;
            }
            let mut bytes = [0_u8; __rtti_bytes];
            process.read_bytes(address, &mut bytes).ok()?;
            let end = bytes.iter().position(|byte| *byte == 0)?;
            std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned)

        }

        #[cfg(test)]
        #[path = "../../../../../tests/unit/games/universal/scene.services/assets/mesh_lru/inline_tests.rs"]
        mod tests;
    }
    mod asset_cache {
        use super::*;

        pub(super) fn mesh_cache_path(id: u64) -> Option<PathBuf> {

            std::env::var_os("LOCALAPPDATA")
                .map(|root| {
                    PathBuf::from(root)
                        .join("A7OMIC")
                        .join("mesh_assets")
                        .join(format!("{id}.mesh"))
                })

        }

        pub(super) fn asset_id(value: &str) -> Option<u64> {

            let digits = if let Some(digits) = value.strip_prefix("rbxassetid://") {
                digits
            } else {

                let (base, query) = value.split_once('?')?;
                if !base.starts_with("http://") && !base.starts_with("https://") {
                    return None;
                }
                let query = query.split('#').next()?;
                let mut ids = query
                    .split('&')
                    .filter_map(|field| field.split_once('='))
                    .filter_map(|(key, value)| (key == "id").then_some(value));
                let id = ids.next()?;
                if ids.next().is_some() {
                    return None;
                }
                id

            };
            if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            digits.parse().ok().filter(|id| *id != 0)

        }

        pub(in super::super) fn part_asset_id(
            process: &TargetProcess,
            character: usize,
            name: &str,
            address: usize,
        ) -> (Option<PartAsset>, &'static str) {

            let class = Instance::new(process, address).class().unwrap_or_default();
            if class == "MeshPart"
                && let Some(id) = read_asset_id(process, address + offsets::mesh_part::__mesh_id)
            {
                return (Some(PartAsset::Mesh { id, fit: MeshFit::Bounds }), "mesh_part");
            }
            if let Some(mesh) = Instance::new(process, address).find_class("SpecialMesh").ok().flatten() {
                return match read_asset_id(process, mesh.address + offsets::special_mesh::__mesh_id) {

                    Some(id) => (
                        Some(PartAsset::Mesh {
                            id,
                            fit: MeshFit::Authored(
                                process
                                    .read::<Vec3>(mesh.address + offsets::special_mesh::__scale)
                                    .ok()
                                    .filter(valid_scale)
                                    .unwrap_or(Vec3 { x: 1.0, y: 1.0, z: 1.0 }),
                            ),
                        }),
                        "special_mesh",
                    ),
                    None => (None, "special_mesh_empty"),

                };
            }
            if matches!(class.as_str(), "WedgePart" | "CornerWedgePart") {
                return (
                    read_native_shape(process, address, &class).ok().flatten().map(PartAsset::Native),
                    "native_wedge",
                );
            }
            let (asset, status) = character_asset_id(process, character, name);
            if asset.is_some() || class != "Part" {
                return (asset, status);
            }
            (read_native_shape(process, address, &class).ok().flatten().map(PartAsset::Native), "native_part")

        }

        pub(super) fn character_asset_id(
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
                    process.read::<u32>(child.address + offsets::character_mesh::__body_part).ok() == Some(body_part)
                });
            let Some(mesh) = mesh else {
                return (None, "character_mesh_missing");
            };
            match read_asset_id(process, mesh.address + offsets::character_mesh::__mesh_id) {

                Some(id) => (Some(PartAsset::Mesh { id, fit: character_fit(body_part) }), "character_mesh"),
                None => (None, "character_mesh_empty"),

            }

        }

        pub(in super::super) fn body_part(name: &str) -> bool {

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

        pub(super) fn valid_scale(scale: &Vec3) -> bool {

            scale.x.is_finite()
                && scale.y.is_finite()
                && scale.z.is_finite()
                && scale.x.abs() > 0.0001
                && scale.y.abs() > 0.0001
                && scale.z.abs() > 0.0001

        }

        pub(crate) fn read_asset_id(process: &dyn ProcessIo, address: usize) -> Option<u64> {

            read_string(process, address).ok().and_then(|value| asset_id(&value))

        }

        #[cfg(test)]
        #[path = "../../../../../tests/unit/games/universal/scene.services/assets/asset_cache/inline_tests.rs"]
        mod tests;
    }
    pub(crate) use asset_cache::read_asset_id;
    use asset_cache::*;
    pub(super) use asset_cache::{body_part, part_asset_id};

    #[cfg(test)]
    #[path = "../../../../tests/unit/games/universal/scene.services/assets/inline___model_pack_tests.rs"]
    mod model_pack_tests;
}
mod cache {
    use super::*;

    impl ExactSceneCache {
        #[allow(clippy::too_many_arguments)]
        pub(super) fn build_with_outline_colors(
            &mut self,
            players: &[PlayerData],
            local_preview: Option<&PlayerData>,
            view_projection: Mat4,
            geometry: &[VisibilityObb],
            geometry_generation: u64,
            settings: &UniversalEspSettings,
            outline_colors: Option<&[(crate::services::players::PlayerKey, [u8; 4], ExactMeshStyle)]>,
            custom_chams: &[ExactPlayerChams],
            target_key: Option<crate::services::players::PlayerKey>,
        ) -> ExactSceneBuild {

            self.frustum = Frustum::new(view_projection);
            preview::capture(self, local_preview, settings);
            if !exact_scene_enabled(settings) && custom_chams.is_empty() {
                return ExactSceneBuild {
                    scene: None,
                    players: HashSet::new(),
                    parts: 0,
                    mesh_parts: 0,
                    block_parts: 0,
                    pending: self.requested.len(),
                    assets: self.assets.len(),
                    failed: self.retry_at.len(),
                    mapped: self.part_assets.values().filter(|entry| entry.0.is_some()).count(),
                    scan_status: self.last_scan,
                    asset_error: self.last_error.clone(),
                };
            }
            self.refresh_depth(geometry, geometry_generation);

            let mut exact_players = HashSet::new();
            let mut avatars = Vec::new();
            let mut parts = 0;
            let mut eligible_players = 0;
            let mut mapped_parts = 0;
            let mut ready_parts = 0;
            let mut transformed_parts = 0;
            let mut mesh_parts = 0;
            let mut block_parts = 0;
            for player in players.iter().filter(|player| {
                (eligible(player, settings) || custom_chams.iter().any(|style| style.key == player.key))
                    && self.frustum.intersects_player(player)
            }) {

                eligible_players += 1;
                let live_pose = player
                    .part_addresses
                    .iter()
                    .filter_map(|(name, address)| {

                        let pose = player_pose(player, name, *address, &self.poses)?;
                        Some((name.clone(), (pose.position, pose.rotation)))

                    })
                    .collect::<HashMap<_, _>>();
                let expected_body_parts = player.part_addresses.keys().filter(|name| body_part(name)).count();
                let mut rendered_body_parts = 0;
                let mut rendered_parts = 0;
                let mut player_meshes = Vec::new();
                for (name, address) in &player.part_addresses {

                    let Some(part_asset) = self.part_assets.get(address).and_then(|entry| entry.0) else {
                        continue;
                    };
                    let Some(pose) = player_pose(player, name, *address, &self.poses) else {
                        continue;
                    };
                    let Some(size) = player.part_sizes.get(name).copied() else {
                        continue;
                    };
                    mapped_parts += 1;
                    transformed_parts += 1;
                    if !avatar_part(name) {
                        continue;
                    }
                    let mesh = match ready_part(part_asset, &self.assets) {

                        Some(ReadyPart::Mesh(asset, fit)) => {

                            ready_parts += 1;
                            skinned_part(asset, pose.position, pose.rotation, size, fit, &live_pose, settings)

                        }
                        Some(ReadyPart::Native(shape)) => {

                            ready_parts += 1;
                            block_parts += 1;
                            native_part(shape, pose.position, pose.rotation, size, settings)

                        }
                        None => continue,

                    };
                    let Some(mesh) = mesh else {
                        continue;
                    };
                    if body_part(name) {
                        rendered_body_parts += 1;
                    }
                    rendered_parts += 1;
                    mesh_parts += 1;
                    player_meshes.push(mesh);

                }
                let outline = outline_colors.and_then(|colors| {
                    colors.iter().find_map(|(key, color, style)| {
                        (*key == player.key).then_some((*color, *style))
                    })
                });
                let custom_chams = custom_chams.iter().find(|style| style.key == player.key);
                // a missing body asset must not erase the other known outline meshes.
                let partial_outline = rendered_body_parts > 0
                    && outline.is_some_and(|(_, style)| {
                        matches!(style, ExactMeshStyle::Silhouette | ExactMeshStyle::Outline)
                    });
                let partial_chams = rendered_body_parts > 0
                    && custom_chams
                        .map(|style| style.fill || style.outline)
                        .unwrap_or_else(|| chams_layers_enabled(settings));
                if partial_outline
                    || partial_chams
                    || avatar_ready(expected_body_parts, rendered_body_parts, rendered_parts)
                {

                    if let Some((color, style)) = outline {
                        for mesh in &mut player_meshes {

                            mesh.occluded_color = color;
                            mesh.style = style;

                        }
                    } else if let Some(style) = custom_chams {

                        let mut layers = Vec::with_capacity(
                            player_meshes.len() * (usize::from(style.fill) + usize::from(style.outline)),
                        );
                        if style.fill {
                            layers.extend(player_meshes.iter().cloned().map(|mut mesh| {

                                mesh.occluded_color = with_alpha(style.color, opacity_alpha(style.fill_opacity));
                                mesh.style = ExactMeshStyle::OccludedFill;
                                mesh

                            }));
                        }
                        if style.outline {
                            layers.extend(player_meshes.iter().cloned().map(|mut mesh| {

                                mesh.occluded_color = with_alpha(style.color, opacity_alpha(style.outline_opacity));
                                mesh.style = ExactMeshStyle::Outline;
                                mesh

                            }));
                        }
                        player_meshes = layers;

                    } else if chams_layers_enabled(settings) {

                        let color = chams_color(player, settings, target_key);
                        let mut layers = Vec::with_capacity(
                            player_meshes.len()
                                * (usize::from(settings.chams_fill) + usize::from(settings.chams_outline)),
                        );
                        if settings.chams_fill {
                            layers.extend(player_meshes.iter().cloned().map(|mut mesh| {

                                mesh.occluded_color =
                                    with_alpha(color, scaled_alpha(settings.chams_fill_opacity, player, settings));
                                mesh.style = ExactMeshStyle::OccludedFill;
                                mesh

                            }));
                        }
                        if settings.chams_outline {
                            layers.extend(player_meshes.iter().cloned().map(|mut mesh| {

                                mesh.occluded_color =
                                    with_alpha(color, scaled_alpha(settings.chams_outline_opacity, player, settings));
                                mesh.style = ExactMeshStyle::Outline;
                                mesh

                            }));
                        }
                        player_meshes = layers;

                    }
                    parts += rendered_parts;
                    avatars.extend(player_meshes);
                    exact_players.insert(player.key);

                }

            }
            self.last_scan = match () {

                _ if eligible_players == 0 => "build_no_eligible_players",
                _ if mapped_parts == 0 => "build_no_mapped_parts",
                _ if ready_parts == 0 => "build_assets_not_ready",
                _ if transformed_parts == 0 => "build_transform_missing",
                _ if avatars.is_empty() => "build_avatar_empty",
                _ => "build_exact_ready",

            };
            let scene = (!avatars.is_empty()).then(|| ExactScene {
                view_projection,
                depth_meshes: self.depth.clone(),
                avatars: Arc::from(avatars),
            });
            ExactSceneBuild {
                scene,
                players: exact_players,
                parts,
                mesh_parts,
                block_parts,
                pending: self.requested.len(),
                assets: self.assets.len(),
                failed: self.retry_at.len(),
                mapped: self.part_assets.values().filter(|entry| entry.0.is_some()).count(),
                scan_status: self.last_scan,
                asset_error: self.last_error.clone(),
            }

        }

        pub(super) fn poll_assets(&mut self) {

            let mut completed = false;
            while let Ok(result) = self.result.try_recv() {

                if !self.requested.remove(&result.id) {
                    continue;
                }
                completed = true;
                match result.mesh {

                    Ok(mesh) => {

                        self.retry_at.remove(&result.id);
                        self.depth_assets.insert(result.id, DepthAsset::new(&mesh));
                        if !self.depth_only {
                            self.assets.insert(result.id, mesh);
                        }
                        for chunk in self.world_depth_chunks.iter_mut().chain(self.world_extra.iter_mut()) {
                            if chunk.geometry.iter().any(|part| part.mesh_id() == Some(result.id)) {
                                chunk.dirty = true;
                            }
                        }
                        self.asset_generation = self.asset_generation.wrapping_add(1).max(1);

                    }
                    Err(error) => {

                        self.last_error = error;
                        self.retry_at.insert(result.id, Instant::now() + __retry_delay);

                    }

                }

            }
            if completed {
                self.retain_assets();
            }

        }

        pub(super) fn poll_pose(&mut self) {

            while let Ok(result) = self.pose_result.try_recv() {

                self.pose_pending = false;
                self.poses = result.poses;

            }

        }

        pub(super) fn request_pose(
            &mut self,
            players: &[PlayerData],
            local_preview: Option<&PlayerData>,
            settings: &UniversalEspSettings,
            custom_chams: &[ExactPlayerChams],
        ) {

            if !self.pose_bound || self.pose_pending {
                return;
            }
            let addresses = local_preview
                .into_iter()
                .flat_map(|player| player.part_addresses.values().copied())
                .chain(
                    tracked_players(players, None, settings, custom_chams)
                        .filter(|player| self.frustum.intersects_player(player))
                        .flat_map(|player| {
                            player.part_addresses.iter().filter_map(move |(name, address)| {
                                snapshot_pose(player, name).is_none().then_some(*address)
                            })
                        }),
                )
                .collect::<HashSet<_>>();
            if addresses.is_empty() {

                self.poses.clear();
                return;

            }
            if self
                .pose_request
                .try_send(PoseRequest::Scan(Arc::from(addresses.into_iter().collect::<Vec<_>>())))
                .is_ok()
            {
                self.pose_pending = true;
            }

        }

        pub(super) fn refresh_one_part(
            &mut self,
            process: &TargetProcess,
            players: &[PlayerData],
            local_preview: Option<&PlayerData>,
            settings: &UniversalEspSettings,
            custom_chams: &[ExactPlayerChams],
        ) {

            let now = Instant::now();
            let active = tracked_players(players, local_preview, settings, custom_chams)
                .flat_map(|player| player.part_addresses.values().copied())
                .collect::<HashSet<_>>();
            let previous_parts = self.part_assets.len();
            self.part_assets.retain(|address, _| active.contains(address));
            if previous_parts != self.part_assets.len() {
                self.retain_assets();
            }
            let due = local_preview
                .into_iter()
                .chain(
                    tracked_players(players, None, settings, custom_chams)
                        .filter(|player| self.frustum.intersects_player(player)),
                )
                .find_map(|player| {
                    player.part_addresses.iter().find_map(|(name, address)| {
                        self.part_assets
                            .get(address)
                            .is_none_or(|(_, checked)| {
                                now.duration_since(*checked) >= __rescan_delay
                            })
                            .then(|| (player.character_address, name.clone(), *address))
                    })
                });
            let Some((character, name, address)) = due else {
                return;
            };
            let (asset, status) = part_asset_id(process, character, &name, address);
            self.last_scan = status;
            let previous = self.part_assets.insert(address, (asset, now));
            if previous.and_then(|(asset, _)| asset.and_then(PartAsset::id)) != asset.and_then(PartAsset::id) {
                self.retain_assets();
            }
            let Some(asset) = asset else {
                return;
            };
            let Some(id) = asset.id() else {
                return;
            };
            if self.assets.contains_key(&id)
                || self.requested.contains(&id)
                || self.retry_at.get(&id).is_some_and(|retry| now < *retry)
            {
                return;
            }
            if self.request.send(AssetRequest::Load { id, character }).is_ok() {
                self.requested.insert(id);
            }

        }

        pub(super) fn refresh_depth(&mut self, geometry: &[VisibilityObb], generation: u64) {

            if self.depth_generation == generation {
                return;
            }
            self.depth_generation = generation;
            self.depth = depth_mesh(geometry).map(|mesh| Arc::from([mesh])).unwrap_or_else(|| Arc::from([]));

        }
    }

    fn player_pose(
        player: &PlayerData,
        name: &str,
        address: usize,
        poses: &HashMap<usize, PartPose>,
    ) -> Option<PartPose> {

        // the shared motion snapshot covers the first frame after camera re-entry.
        snapshot_pose(player, name).or_else(|| poses.get(&address).copied())

    }

    fn snapshot_pose(player: &PlayerData, name: &str) -> Option<PartPose> {

        let position = *player.parts.get(name)?;
        let rotation = *player.part_rotations.get(name)?;
        (rotation.data.iter().any(|value| value.abs() > 0.1)
            && rotation.data.into_iter().chain([position.x, position.y, position.z]).all(f32::is_finite))
        .then_some(PartPose { position, rotation })

    }

    fn avatar_ready(expected_body_parts: usize, rendered_body_parts: usize, rendered_parts: usize) -> bool {

        expected_body_parts > 0 && rendered_body_parts == expected_body_parts && rendered_parts >= rendered_body_parts

    }

    #[cfg(test)]
    #[path = "../../../../tests/unit/games/universal/scene.services/cache/inline_tests.rs"]
    mod tests;
}
mod asset_cache {
    use super::*;

    pub(super) struct DepthAsset {
        pub(super) vertices: Arc<[Vec3]>,
        pub(super) indices: Arc<[u32]>,
        pub(super) center: [f32; 3],
        pub(super) extent: [f32; 3],
    }

    impl DepthAsset {
        pub(super) fn new(mesh: &MeshAsset) -> Self {

            Self {
                vertices: mesh
                    .vertices
                    .iter()
                    .map(|vertex| Vec3 {
                        x: vertex.position[0],
                        y: vertex.position[1],
                        z: vertex.position[2],
                    })
                    .collect::<Vec<_>>()
                    .into(),
                indices: Arc::clone(&mesh.indices),
                center: mesh.center,
                extent: mesh.extent,
            }

        }
    }

    impl ExactSceneCache {
        pub(super) fn retain_assets(&mut self) {

            let active = self
                .part_assets
                .values()
                .filter_map(|(asset, _)| asset.and_then(PartAsset::id))
                .chain(self.world_depth_geometry.iter().filter_map(|part| part.mesh_id()))
                .chain(
                    self.world_extra.iter().flat_map(|extra| extra.geometry.iter().filter_map(|part| part.mesh_id())),
                )
                .collect::<HashSet<_>>();
            self.assets.retain(|id, _| active.contains(id));
            self.depth_assets.retain(|id, _| active.contains(id));
            self.retry_at.retain(|id, _| active.contains(id));

        }
    }
}
use asset_cache::DepthAsset;

use assets::mesh::MeshAsset;
use assets::{AssetRequest, AssetResult, MeshFit, NativeShape, PartAsset, asset_worker, body_part, part_asset_id};

mod geometry {
    use std::collections::HashMap;
    use std::sync::{Arc, OnceLock};

    use super::super::{PlayerData, VisibilityObb};
    use super::asset_cache::DepthAsset;
    use super::assets::mesh::MeshAsset;
    use super::assets::{MeshFit, NativeShape};
    use crate::settings::UniversalEspSettings;
    use crate::shared::frame::{DepthMesh, ExactMeshStyle, MeshVertex, SkinnedMesh};
    use crate::shared::render::{parse_color, with_alpha};
    use crate::shared::shared_math::{Mat3, Mat4, Vec3};

    pub(super) fn eligible(player: &&PlayerData, settings: &UniversalEspSettings) -> bool {

        player.health > 0.0
            && player.control.in_lobby != Some(true)
            && !player.control.ignored
            && !(player.control.friend && settings.ignore_friends)
            && (if player.filtered_teammate() {
                settings.team_esp
            } else {
                settings.enemy_esp
            })
            && (settings.render_bots || !player.filtered_bot())
            && player.distance <= settings.max_distance

    }

    pub(super) fn skinned_part(
        asset: &MeshAsset,
        position: Vec3,
        rotation: Mat3,
        size: Vec3,
        fit: MeshFit,
        live_pose: &HashMap<String, (Vec3, Mat3)>,
        settings: &UniversalEspSettings,
    ) -> Option<SkinnedMesh> {

        if !valid_transform(position, rotation, size) {
            return None;
        }
        let model = mesh_model(position, rotation, size, fit, asset.center, asset.extent);
        if model.data.iter().any(|value| !value.is_finite()) {
            return None;
        }
        Some(SkinnedMesh {
            vertices: asset.vertices.clone(),
            indices: asset.indices.clone(),
            bones: skin_pose(asset, model, live_pose)?,
            model,
            occluded_color: with_alpha(parse_color(&settings.not_visible_color), 210),
            style: ExactMeshStyle::OccludedFill,
        })

    }

    pub(super) fn native_part(
        shape: NativeShape,
        position: Vec3,
        rotation: Mat3,
        size: Vec3,
        settings: &UniversalEspSettings,
    ) -> Option<SkinnedMesh> {

        if !valid_transform(position, rotation, size) {
            return None;
        }
        let (vertices, indices) = native_mesh(shape);
        let model = Mat4 {
            data: [
                rotation.data[0] * size.x,
                rotation.data[1] * size.y,
                rotation.data[2] * size.z,
                position.x,
                rotation.data[3] * size.x,
                rotation.data[4] * size.y,
                rotation.data[5] * size.z,
                position.y,
                rotation.data[6] * size.x,
                rotation.data[7] * size.y,
                rotation.data[8] * size.z,
                position.z,
                0.0,
                0.0,
                0.0,
                1.0,
            ],
        };

        Some(SkinnedMesh {
            vertices: Arc::clone(vertices),
            indices: Arc::clone(indices),
            bones: Arc::from([identity()]),
            model,
            occluded_color: with_alpha(parse_color(&settings.not_visible_color), 210),
            style: ExactMeshStyle::OccludedFill,
        })

    }

    pub(crate) fn native_asset(shape: NativeShape) -> MeshAsset {

        let (vertices, indices) = native_mesh(shape);
        MeshAsset {
            vertices: Arc::clone(vertices),
            indices: Arc::clone(indices),
            bones: Arc::from([]),
            center: [0.0; 3],
            extent: [1.0; 3],
        }

    }

    #[cfg(test)]
    #[path = "../../../../tests/unit/games/universal/scene.services/geometry/inline___native_geometry_tests.rs"]
    mod native_geometry_tests;

    mod native_mesh {
        use super::*;

        pub(super) fn native_mesh(shape: NativeShape) -> &'static (Arc<[MeshVertex]>, Arc<[u32]>) {

            match shape {

                NativeShape::Block => block_mesh(),
                NativeShape::Ball => ball_mesh(),
                NativeShape::Cylinder => cylinder_mesh(),
                NativeShape::Wedge => wedge_mesh(),
                NativeShape::CornerWedge => corner_wedge_mesh(),

            }

        }

        fn block_mesh() -> &'static (Arc<[MeshVertex]>, Arc<[u32]>) {

            static __block: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

            __block.get_or_init(|| {

                let faces = [
                    ([[-0.5, -0.5, -0.5], [-0.5, 0.5, -0.5], [0.5, 0.5, -0.5], [0.5, -0.5, -0.5]], [0.0, 0.0, -1.0]),
                    ([[-0.5, -0.5, 0.5], [0.5, -0.5, 0.5], [0.5, 0.5, 0.5], [-0.5, 0.5, 0.5]], [0.0, 0.0, 1.0]),
                    ([[-0.5, -0.5, -0.5], [-0.5, -0.5, 0.5], [-0.5, 0.5, 0.5], [-0.5, 0.5, -0.5]], [-1.0, 0.0, 0.0]),
                    ([[0.5, -0.5, -0.5], [0.5, 0.5, -0.5], [0.5, 0.5, 0.5], [0.5, -0.5, 0.5]], [1.0, 0.0, 0.0]),
                    ([[-0.5, -0.5, -0.5], [0.5, -0.5, -0.5], [0.5, -0.5, 0.5], [-0.5, -0.5, 0.5]], [0.0, -1.0, 0.0]),
                    ([[-0.5, 0.5, -0.5], [-0.5, 0.5, 0.5], [0.5, 0.5, 0.5], [0.5, 0.5, -0.5]], [0.0, 1.0, 0.0]),
                ];
                let mut vertices = Vec::with_capacity(24);
                let mut indices = Vec::with_capacity(36);

                for (points, normal) in faces {

                    let base = vertices.len() as u32;

                    vertices.extend(points.map(|position| MeshVertex {
                        position,
                        normal,
                        joints: [0; 4],
                        weights: [1.0, 0.0, 0.0, 0.0],
                    }));
                    indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);

                }
                (Arc::from(vertices), Arc::from(indices))

            })

        }

        fn ball_mesh() -> &'static (Arc<[MeshVertex]>, Arc<[u32]>) {

            static __ball: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

            __ball.get_or_init(|| {

                const __segments: usize = 24;
                const __rings: usize = 12;
                let mut positions = vec![[0.0, 0.5, 0.0], [0.0, -0.5, 0.0]];
                let mut faces = Vec::new();

                for ring in 1..__rings {

                    let angle = std::f32::consts::PI * ring as f32 / __rings as f32;

                    for segment in 0..__segments {

                        let around = std::f32::consts::TAU * segment as f32 / __segments as f32;

                        positions.push([
                            0.5 * angle.sin() * around.cos(),
                            0.5 * angle.cos(),
                            0.5 * angle.sin() * around.sin(),
                        ]);

                    }

                }
                for segment in 0..__segments {

                    let next = (segment + 1) % __segments;

                    faces.push([0, 2 + segment, 2 + next]);
                    for ring in 0..(__rings - 2) {

                        let current = 2 + ring * __segments + segment;
                        let current_next = 2 + ring * __segments + next;
                        let below = current + __segments;
                        let below_next = current_next + __segments;

                        faces.extend([[current, below, below_next], [current, below_next, current_next]]);

                    }
                    let last = 2 + (__rings - 2) * __segments;

                    faces.push([1, last + next, last + segment]);

                }
                indexed_mesh(positions, faces)

            })

        }

        fn cylinder_mesh() -> &'static (Arc<[MeshVertex]>, Arc<[u32]>) {

            static __cylinder: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

            __cylinder.get_or_init(|| {

                const __segments: usize = 24;
                let mut positions = vec![[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0]];
                let mut faces = Vec::new();

                for segment in 0..__segments {

                    let angle = std::f32::consts::TAU * segment as f32 / __segments as f32;

                    positions.extend([
                        [-0.5, 0.5 * angle.cos(), 0.5 * angle.sin()],
                        [0.5, 0.5 * angle.cos(), 0.5 * angle.sin()],
                    ]);

                }
                for segment in 0..__segments {

                    let next = (segment + 1) % __segments;
                    let left = 2 + segment * 2;
                    let right = left + 1;
                    let left_next = 2 + next * 2;
                    let right_next = left_next + 1;

                    faces.extend([
                        [0, left_next, left],
                        [1, right, right_next],
                        [left, left_next, right_next],
                        [left, right_next, right],
                    ]);

                }
                indexed_mesh(positions, faces)

            })

        }

        fn wedge_mesh() -> &'static (Arc<[MeshVertex]>, Arc<[u32]>) {

            static __wedge: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

            __wedge.get_or_init(|| {
                indexed_mesh(
                    vec![
                        [-0.5, -0.5, -0.5],
                        [0.5, -0.5, -0.5],
                        [0.5, -0.5, 0.5],
                        [-0.5, -0.5, 0.5],
                        [-0.5, 0.5, 0.5],
                        [0.5, 0.5, 0.5],
                    ],
                    vec![
                        [0, 2, 1],
                        [0, 3, 2],
                        [3, 5, 2],
                        [3, 4, 5],
                        [0, 4, 3],
                        [1, 2, 5],
                        [0, 1, 5],
                        [0, 5, 4],
                    ],
                )
            })

        }

        fn corner_wedge_mesh() -> &'static (Arc<[MeshVertex]>, Arc<[u32]>) {

            static __corner_wedge: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

            __corner_wedge.get_or_init(|| {
                indexed_mesh(
                    vec![
                        [-0.5, -0.5, -0.5],
                        [0.5, -0.5, -0.5],
                        [0.5, -0.5, 0.5],
                        [-0.5, -0.5, 0.5],
                        [-0.5, 0.5, 0.5],
                    ],
                    vec![
                        [0, 2, 1],
                        [0, 3, 2],
                        [0, 1, 4],
                        [1, 2, 4],
                        [2, 3, 4],
                        [3, 0, 4],
                    ],
                )
            })

        }

        fn indexed_mesh(positions: Vec<[f32; 3]>, faces: Vec<[usize; 3]>) -> (Arc<[MeshVertex]>, Arc<[u32]>) {

            let mut vertices = Vec::with_capacity(faces.len() * 3);
            let mut indices = Vec::with_capacity(faces.len() * 3);

            for face in faces {

                let points = face.map(|index| positions[index]);
                let edge_a = subtract(points[1], points[0]);
                let edge_b = subtract(points[2], points[0]);
                let normal = normalize(cross(edge_a, edge_b));
                let start = vertices.len() as u32;

                vertices.extend(points.map(|position| MeshVertex {
                    position,
                    normal,
                    joints: [0; 4],
                    weights: [1.0, 0.0, 0.0, 0.0],
                }));
                indices.extend([start, start + 1, start + 2]);

            }
            (Arc::from(vertices), Arc::from(indices))

        }
    }
    use native_mesh::native_mesh;

    mod mesh_transform {
        use super::*;

        pub(super) fn subtract(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {

            [left[0] - right[0], left[1] - right[1], left[2] - right[2]]

        }

        pub(super) fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {

            [
                left[1] * right[2] - left[2] * right[1],
                left[2] * right[0] - left[0] * right[2],
                left[0] * right[1] - left[1] * right[0],
            ]

        }

        pub(super) fn normalize(value: [f32; 3]) -> [f32; 3] {

            let length = (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt();

            if length <= 0.0001 {
                [0.0, 1.0, 0.0]
            } else {
                [value[0] / length, value[1] / length, value[2] / length]
            }

        }

        pub(super) fn midpoint(left: Vec3, right: Vec3) -> Vec3 {

            Vec3 {
                x: (left.x + right.x) * 0.5,
                y: (left.y + right.y) * 0.5,
                z: (left.z + right.z) * 0.5,
            }

        }

        pub(super) fn transform(position: Vec3, rotation: Mat3) -> Mat4 {

            Mat4 {
                data: [
                    rotation.data[0],
                    rotation.data[1],
                    rotation.data[2],
                    position.x,
                    rotation.data[3],
                    rotation.data[4],
                    rotation.data[5],
                    position.y,
                    rotation.data[6],
                    rotation.data[7],
                    rotation.data[8],
                    position.z,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ],
            }

        }

        pub(super) fn multiply(left: Mat4, right: Mat4) -> Mat4 {

            let mut data = [0.0; 16];
            for row in 0..4 {
                for column in 0..4 {
                    data[row * 4 + column] =
                        (0..4).map(|index| left.data[row * 4 + index] * right.data[index * 4 + column]).sum();
                }
            }
            Mat4 { data }

        }

        pub(super) fn inverse_affine(matrix: Mat4) -> Option<Mat4> {

            let a = matrix.data;
            let determinant = a[0] * (a[5] * a[10] - a[6] * a[9]) - a[1] * (a[4] * a[10] - a[6] * a[8])
                + a[2] * (a[4] * a[9] - a[5] * a[8]);
            if !determinant.is_finite() || determinant.abs() < 0.000001 {
                return None;
            }
            let inverse = 1.0 / determinant;
            let linear = [
                (a[5] * a[10] - a[6] * a[9]) * inverse,
                (a[2] * a[9] - a[1] * a[10]) * inverse,
                (a[1] * a[6] - a[2] * a[5]) * inverse,
                (a[6] * a[8] - a[4] * a[10]) * inverse,
                (a[0] * a[10] - a[2] * a[8]) * inverse,
                (a[2] * a[4] - a[0] * a[6]) * inverse,
                (a[4] * a[9] - a[5] * a[8]) * inverse,
                (a[1] * a[8] - a[0] * a[9]) * inverse,
                (a[0] * a[5] - a[1] * a[4]) * inverse,
            ];
            let translation = [a[3], a[7], a[11]];
            Some(Mat4 {
                data: [
                    linear[0],
                    linear[1],
                    linear[2],
                    -linear[0] * translation[0] - linear[1] * translation[1] - linear[2] * translation[2],
                    linear[3],
                    linear[4],
                    linear[5],
                    -linear[3] * translation[0] - linear[4] * translation[1] - linear[5] * translation[2],
                    linear[6],
                    linear[7],
                    linear[8],
                    -linear[6] * translation[0] - linear[7] * translation[1] - linear[8] * translation[2],
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ],
            })

        }

        pub(super) fn valid_transform(position: Vec3, rotation: Mat3, size: Vec3) -> bool {

            if [position.x, position.y, position.z, size.x, size.y, size.z]
                .into_iter()
                .any(|value| !value.is_finite())
                || rotation.data.iter().any(|value| !value.is_finite())
                || [size.x, size.y, size.z].into_iter().any(|value| !(0.0001..=10_000.0).contains(&value.abs()))
            {
                return false;
            }
            let axes = [
                [rotation.data[0], rotation.data[3], rotation.data[6]],
                [rotation.data[1], rotation.data[4], rotation.data[7]],
                [rotation.data[2], rotation.data[5], rotation.data[8]],
            ];
            let length = |axis: [f32; 3]| (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
            let dot = |left: [f32; 3], right: [f32; 3]| {
                left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
            };
            let cross = [
                axes[1][1] * axes[2][2] - axes[1][2] * axes[2][1],
                axes[1][2] * axes[2][0] - axes[1][0] * axes[2][2],
                axes[1][0] * axes[2][1] - axes[1][1] * axes[2][0],
            ];
            axes.iter().all(|axis| (0.85..=1.15).contains(&length(*axis)))
                && dot(axes[0], axes[1]).abs() < 0.15
                && dot(axes[0], axes[2]).abs() < 0.15
                && dot(axes[1], axes[2]).abs() < 0.15
                && (0.75..=1.25).contains(&dot(axes[0], cross).abs())

        }

        pub(super) fn mesh_model(
            position: Vec3,
            rotation: Mat3,
            size: Vec3,
            fit: MeshFit,
            center: [f32; 3],
            extent: [f32; 3],
        ) -> Mat4 {

            let scale = match fit {

                MeshFit::Bounds => [size.x.abs() / extent[0], size.y.abs() / extent[1], size.z.abs() / extent[2]],
                MeshFit::Authored(scale) => [scale.x, scale.y, scale.z],
                // character meshes keep their authored proportions and limb offsets.
                MeshFit::Body(reference) => [
                    size.x.abs() / reference.x,
                    size.y.abs() / reference.y,
                    size.z.abs() / reference.z,
                ],

            };
            let center = match fit {

                MeshFit::Bounds => center,
                MeshFit::Authored(_) | MeshFit::Body(_) => [0.0; 3],

            };
            let translation = [
                position.x
                    - rotation.data[0] * scale[0] * center[0]
                    - rotation.data[1] * scale[1] * center[1]
                    - rotation.data[2] * scale[2] * center[2],
                position.y
                    - rotation.data[3] * scale[0] * center[0]
                    - rotation.data[4] * scale[1] * center[1]
                    - rotation.data[5] * scale[2] * center[2],
                position.z
                    - rotation.data[6] * scale[0] * center[0]
                    - rotation.data[7] * scale[1] * center[1]
                    - rotation.data[8] * scale[2] * center[2],
            ];
            Mat4 {
                data: [
                    rotation.data[0] * scale[0],
                    rotation.data[1] * scale[1],
                    rotation.data[2] * scale[2],
                    translation[0],
                    rotation.data[3] * scale[0],
                    rotation.data[4] * scale[1],
                    rotation.data[5] * scale[2],
                    translation[1],
                    rotation.data[6] * scale[0],
                    rotation.data[7] * scale[1],
                    rotation.data[8] * scale[2],
                    translation[2],
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ],
            }

        }

        pub(super) fn identity() -> Mat4 {

            Mat4 {
                data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            }

        }
    }
    use mesh_transform::*;

    fn skin_pose(asset: &MeshAsset, model: Mat4, live_pose: &HashMap<String, (Vec3, Mat3)>) -> Option<Arc<[Mat4]>> {

        if asset.bones.is_empty() {
            return Some(Arc::from([identity()]));
        }
        let inverse_model = inverse_affine(model)?;
        let mut mapped = vec![None; asset.bones.len()];
        let mut mapped_count = 0;
        for (index, bone) in asset.bones.iter().enumerate() {

            let Some((position, rotation)) = pose_for_bone(&bone.name, live_pose) else {
                continue;
            };
            let joint_position = bone
                .parent
                .and_then(|parent| asset.bones.get(parent as usize))
                .and_then(|parent| pose_for_bone(&parent.name, live_pose))
                .map(|(parent, _)| midpoint(position, parent))
                .unwrap_or(position);
            let current_world = transform(joint_position, rotation);
            mapped[index] = Some(multiply(multiply(inverse_model, current_world), inverse_affine(bone.bind)?));
            mapped_count += 1;

        }
        if mapped_count == 0 {
            return None;
        }
        let mut bones = vec![identity(); asset.bones.len()];
        for _ in 0..asset.bones.len() {

            let mut changed = false;
            for (index, bone) in asset.bones.iter().enumerate() {

                let next = mapped[index]
                    .or_else(|| {
                        bone.parent
                            .and_then(|parent| mapped.get(parent as usize).copied().flatten())
                    });
                if mapped[index].is_none() && next.is_some() {

                    mapped[index] = next;
                    changed = true;

                }

            }
            if !changed {
                break;
            }

        }
        for (index, target) in bones.iter_mut().enumerate() {
            *target = mapped[index].unwrap_or_else(identity);
        }
        bones.iter().all(|bone| bone.data.iter().all(|value| value.is_finite())).then(|| Arc::from(bones))

    }

    fn pose_for_bone(bone: &str, live_pose: &HashMap<String, (Vec3, Mat3)>) -> Option<(Vec3, Mat3)> {

        let bone = bone
            .chars()
            .filter(|character| character.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>();
        let names = [
            ("humanoidrootpart", "HumanoidRootPart"),
            ("root", "HumanoidRootPart"),
            ("lowertorso", "LowerTorso"),
            ("uppertorso", "UpperTorso"),
            ("torso", "Torso"),
            ("head", "Head"),
            ("leftupperarm", "LeftUpperArm"),
            ("leftshoulder", "LeftUpperArm"),
            ("leftlowerarm", "LeftLowerArm"),
            ("leftelbow", "LeftLowerArm"),
            ("lefthand", "LeftHand"),
            ("leftwrist", "LeftHand"),
            ("rightupperarm", "RightUpperArm"),
            ("rightshoulder", "RightUpperArm"),
            ("rightlowerarm", "RightLowerArm"),
            ("rightelbow", "RightLowerArm"),
            ("righthand", "RightHand"),
            ("rightwrist", "RightHand"),
            ("leftupperleg", "LeftUpperLeg"),
            ("lefthip", "LeftUpperLeg"),
            ("leftlowerleg", "LeftLowerLeg"),
            ("leftknee", "LeftLowerLeg"),
            ("leftfoot", "LeftFoot"),
            ("leftankle", "LeftFoot"),
            ("rightupperleg", "RightUpperLeg"),
            ("righthip", "RightUpperLeg"),
            ("rightlowerleg", "RightLowerLeg"),
            ("rightknee", "RightLowerLeg"),
            ("rightfoot", "RightFoot"),
            ("rightankle", "RightFoot"),
            ("leftarm", "Left Arm"),
            ("rightarm", "Right Arm"),
            ("leftleg", "Left Leg"),
            ("rightleg", "Right Leg"),
        ];
        names
            .iter()
            .find(|(needle, _)| bone == *needle || bone.contains(needle))
            .and_then(|(_, name)| live_pose.get(*name).copied())

    }

    mod depth_mesh {
        use super::*;

        pub(in crate::games::universal::engine::scene) fn depth_mesh(geometry: &[VisibilityObb]) -> Option<DepthMesh> {

            let mut vertices = Vec::with_capacity(geometry.len().saturating_mul(8));
            let mut indices = Vec::with_capacity(geometry.len().saturating_mul(36));
            for obb in geometry {

                let base = vertices.len() as u32;
                for local in __cube_vertices {
                    vertices.push(world_vertex(*obb, local));
                }
                indices.extend(__cube_indices.map(|index| base + index));

            }
            (!vertices.is_empty()).then(|| DepthMesh {
                vertices: Arc::from(vertices),
                indices: Arc::from(indices),
                model: identity(),
            })

        }

        pub(in crate::games::universal::engine::scene) fn world_depth_meshes(
            geometry: &[VisibilityObb],
            assets: &HashMap<u64, DepthAsset>,
        ) -> Arc<[DepthMesh]> {

            let boxes = geometry.iter().copied().filter(|part| part.box_depth_proxy()).collect::<Vec<_>>();
            let mut combined_vertices = Vec::new();
            let mut combined_indices = Vec::new();

            if let Some(mesh) = depth_mesh(&boxes) {

                combined_vertices.extend_from_slice(&mesh.vertices);
                combined_indices.extend_from_slice(&mesh.indices);

            }

            for part in geometry {

                if part.box_depth_proxy() {
                    continue;
                }
                if let Some(shape) = part.native_shape() {

                    let (vertices, indices) = native_mesh(shape);
                    let model =
                        mesh_model(part.position, part.rotation, part.size, MeshFit::Bounds, [0.0; 3], [1.0; 3]);
                    append_depth(
                        &mut combined_vertices,
                        &mut combined_indices,
                        vertices.iter().map(|vertex| Vec3 {
                            x: vertex.position[0],
                            y: vertex.position[1],
                            z: vertex.position[2],
                        }),
                        indices,
                        model,
                    );
                    continue;

                }
                let Some(id) = part.mesh_id() else {
                    continue;
                };
                let Some(asset) = assets.get(&id) else {
                    // unknown mesh bounds are not solid walls.
                    continue;
                };
                let model =
                    mesh_model(part.position, part.rotation, part.size, MeshFit::Bounds, asset.center, asset.extent);
                append_depth(
                    &mut combined_vertices,
                    &mut combined_indices,
                    asset.vertices.iter().copied(),
                    &asset.indices,
                    model,
                );

            }

            if combined_vertices.is_empty() || combined_indices.is_empty() {
                return Arc::from([]);
            }

            Arc::from([DepthMesh {
                vertices: Arc::from(combined_vertices),
                indices: Arc::from(combined_indices),
                model: identity(),
            }])

        }

        fn append_depth(
            vertices: &mut Vec<Vec3>,
            indices: &mut Vec<u32>,
            points: impl ExactSizeIterator<Item = Vec3>,
            faces: &[u32],
            model: Mat4,
        ) {

            let count = points.len();
            if count < 3
                || faces.len() < 3
                || faces.len() % 3 != 0
                || !model.data.iter().all(|value| value.is_finite())
                || faces.iter().any(|index| *index as usize >= count)
                || vertices.len().checked_add(count).is_none_or(|total| total > u32::MAX as usize)
            {
                return;
            }
            let start = vertices.len();
            let base = start as u32;
            vertices.reserve(count);
            for point in points {

                let point = model_point(model, point);
                if !point.x.is_finite() || !point.y.is_finite() || !point.z.is_finite() {

                    vertices.truncate(start);
                    return;

                }
                vertices.push(point);

            }
            indices.extend(faces.iter().map(|index| base + index));

        }

        fn model_point(model: Mat4, point: Vec3) -> Vec3 {

            Vec3 {
                x: model.data[0] * point.x + model.data[1] * point.y + model.data[2] * point.z + model.data[3],
                y: model.data[4] * point.x + model.data[5] * point.y + model.data[6] * point.z + model.data[7],
                z: model.data[8] * point.x + model.data[9] * point.y + model.data[10] * point.z + model.data[11],
            }

        }

        fn world_vertex(obb: VisibilityObb, local: [f32; 3]) -> Vec3 {

            let scaled = [local[0] * obb.size.x, local[1] * obb.size.y, local[2] * obb.size.z];
            Vec3 {
                x: obb.position.x
                    + obb.rotation.data[0] * scaled[0]
                    + obb.rotation.data[1] * scaled[1]
                    + obb.rotation.data[2] * scaled[2],
                y: obb.position.y
                    + obb.rotation.data[3] * scaled[0]
                    + obb.rotation.data[4] * scaled[1]
                    + obb.rotation.data[5] * scaled[2],
                z: obb.position.z
                    + obb.rotation.data[6] * scaled[0]
                    + obb.rotation.data[7] * scaled[1]
                    + obb.rotation.data[8] * scaled[2],
            }

        }

        const __cube_vertices: [[f32; 3]; 8] = [
            [-0.5, -0.5, -0.5],
            [0.5, -0.5, -0.5],
            [0.5, 0.5, -0.5],
            [-0.5, 0.5, -0.5],
            [-0.5, -0.5, 0.5],
            [0.5, -0.5, 0.5],
            [0.5, 0.5, 0.5],
            [-0.5, 0.5, 0.5],
        ];
        const __cube_indices: [u32; 36] = [
            0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6, 5, 3, 0, 4, 3, 4, 7,
        ];
    }
    pub(super) use depth_mesh::{depth_mesh, world_depth_meshes};

    #[cfg(test)]
    #[path = "../../../../tests/unit/games/universal/scene.services/geometry/inline_geometry_tests.rs"]
    mod geometry_tests;
}
pub(crate) use geometry::native_asset;
use geometry::{depth_mesh, eligible, native_part, skinned_part, world_depth_meshes};

enum ReadyPart<'a> {
    Mesh(&'a MeshAsset, MeshFit),
    Native(NativeShape),
}

mod preview {
    use std::collections::HashMap;
    use std::sync::Arc;

    use super::scene_worker::preview_forward;
    use super::*;
    use crate::shared::esp_preview_scene::EspPreviewAvatarCapture;

    pub(super) fn capture(cache: &ExactSceneCache, player: Option<&PlayerData>, settings: &UniversalEspSettings) {

        if crate::shared::esp_preview_scene::ready() {
            return;
        }
        let Some(player) = player else {
            return;
        };
        if player.part_addresses.is_empty()
            || player.part_addresses.values().any(|address| !cache.part_assets.contains_key(address))
        {
            return;
        }
        let live_pose = player
            .part_addresses
            .iter()
            .filter_map(|(name, address)| {

                let pose = cache.poses.get(address).copied()?;
                Some((name.clone(), (pose.position, pose.rotation)))

            })
            .collect::<HashMap<_, _>>();
        let expected_body_parts = player.part_addresses.keys().filter(|name| body_part(name)).count();
        let expected_parts = player.part_addresses.keys().filter(|name| avatar_part(name)).count();
        let mut rendered_body_parts = 0;
        let mut rendered_parts = 0;
        let mut model_assets = Vec::new();
        let mut meshes = Vec::new();

        for (name, address) in &player.part_addresses {

            if !avatar_part(name) {
                continue;
            }
            let Some(part_asset) = cache.part_assets.get(address).and_then(|entry| entry.0) else {
                return;
            };
            let Some(pose) = cache.poses.get(address).copied() else {
                return;
            };
            let Some(size) = player.part_sizes.get(name).copied() else {
                return;
            };
            let mesh = match part_asset {

                PartAsset::Mesh { id, fit } => {

                    let Some(asset) = cache.assets.get(&id) else {
                        return;
                    };

                    model_assets.push(id);

                    skinned_part(asset, pose.position, pose.rotation, size, fit, &live_pose, settings)

                }
                PartAsset::Native(shape) => {
                    native_part(shape, pose.position, pose.rotation, size, settings)
                }

            };
            let Some(mesh) = mesh else {
                return;
            };
            if body_part(name) {
                rendered_body_parts += 1;
            }
            rendered_parts += 1;
            meshes.push(mesh);

        }
        if expected_body_parts == 0
            || rendered_body_parts != expected_body_parts
            || rendered_parts != expected_parts
            || meshes.is_empty()
        {
            return;
        }
        crate::shared::esp_preview_scene::capture(vec![EspPreviewAvatarCapture {
            user_id: player.user_id,
            model_key: crate::shared::esp_preview_scene::model_key(model_assets),
            username: player.name.clone(),
            display_name: player.display_name.clone(),
            health: player.health,
            max_health: player.max_health,
            distance: player.distance,
            weapon: player.equipped_tool.clone(),
            forward: preview_forward(&live_pose),
            meshes: Arc::from(meshes),
        }]);

    }
}

pub(super) struct ExactSceneBuild {
    pub(super) scene: Option<ExactScene>,
    pub(super) players: HashSet<crate::services::players::PlayerKey>,
    pub(super) parts: usize,
    pub(super) mesh_parts: usize,
    pub(super) block_parts: usize,
    pub(super) pending: usize,
    pub(super) assets: usize,
    pub(super) failed: usize,
    pub(super) mapped: usize,
    pub(super) scan_status: &'static str,
    pub(super) asset_error: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ExactPlayerChams {
    pub(super) key: crate::services::players::PlayerKey,
    pub(super) color: [u8; 4],
    pub(super) fill: bool,
    pub(super) fill_opacity: f32,
    pub(super) outline: bool,
    pub(super) outline_opacity: f32,
}

struct DepthChunk {
    geometry: Vec<VisibilityObb>,
    dirty: bool,
    meshes: Arc<[DepthMesh]>,
}

pub(crate) struct ExactSceneCache {
    request: Sender<AssetRequest>,
    result: Receiver<AssetResult>,
    pose_request: SyncSender<PoseRequest>,
    pose_result: Receiver<PoseResult>,
    requested: HashSet<u64>,
    retry_at: HashMap<u64, Instant>,
    assets: HashMap<u64, Arc<MeshAsset>>,
    depth_assets: HashMap<u64, DepthAsset>,
    depth_only: bool,
    asset_generation: u64,
    part_assets: HashMap<usize, (Option<PartAsset>, Instant)>,
    poses: HashMap<usize, PartPose>,
    pose_pending: bool,
    frustum: Frustum,
    depth_generation: u64,
    depth: Arc<[DepthMesh]>,
    world_depth_generation: Option<u64>,
    world_depth_asset_generation: u64,
    world_depth_ignored: Arc<[usize]>,
    world_depth_geometry: Vec<VisibilityObb>,
    world_depth_chunks: Vec<DepthChunk>,
    world_asset_candidates: Vec<(u64, usize)>,
    world_asset_cursor: usize,
    world_extra: Option<DepthChunk>,
    world_full: Arc<[DepthMesh]>,
    world_full_base: Arc<[DepthMesh]>,
    world_full_extra: Arc<[DepthMesh]>,
    world_depth: Arc<[DepthMesh]>,
    last_scan: &'static str,
    last_error: String,
    asset_bound: bool,
    pose_bound: bool,
}

#[derive(Clone)]
pub(super) struct ExactSceneStats {
    pub(super) pending: usize,
    pub(super) assets: usize,
    pub(super) failed: usize,
    pub(super) mapped: usize,
    pub(super) scan_status: &'static str,
    pub(super) asset_error: String,
}

mod defaults {
    use super::*;

    impl Default for ExactSceneCache {
        fn default() -> Self {

            Self::create(true)

        }
    }

    impl ExactSceneCache {
        pub(in crate::games::universal::engine) fn world_cache() -> Self {

            Self::create(false)

        }

        fn create(with_pose: bool) -> Self {

            let (request, requests) = mpsc::channel();
            let (results, result) = mpsc::channel();
            let (pose_request, pose_requests) = mpsc::sync_channel(1);
            let (pose_results, pose_result) = mpsc::channel();
            let _ = thread::Builder::new()
                .name("a7omic-mesh-assets".to_string())
                .spawn(move || asset_worker(requests, results));
            if with_pose {
                let _ = thread::Builder::new()
                    .name("a7omic-avatar-pose".to_string())
                    .spawn(move || pose_worker(pose_requests, pose_results));
            }
            Self {
                request,
                result,
                pose_request,
                pose_result,
                requested: HashSet::new(),
                retry_at: HashMap::new(),
                assets: HashMap::new(),
                depth_assets: HashMap::new(),
                depth_only: !with_pose,
                asset_generation: 0,
                part_assets: HashMap::new(),
                poses: HashMap::new(),
                pose_pending: false,
                frustum: Frustum::default(),
                depth_generation: 0,
                depth: Arc::from([]),
                world_depth_generation: None,
                world_depth_asset_generation: 0,
                world_depth_ignored: Arc::from([]),
                world_depth_geometry: Vec::new(),
                world_depth_chunks: Vec::new(),
                world_asset_candidates: Vec::new(),
                world_asset_cursor: 0,
                world_extra: None,
                world_full: Arc::from([]),
                world_full_base: Arc::from([]),
                world_full_extra: Arc::from([]),
                world_depth: Arc::from([]),
                last_scan: "idle",
                last_error: String::new(),
                asset_bound: false,
                pose_bound: false,
            }

        }
    }
}

impl ExactSceneCache {
    pub(super) fn clear_world_depth(&mut self) {

        self.assets.clear();
        self.depth_assets.clear();
        self.requested.clear();
        self.retry_at.clear();
        self.world_depth_generation = None;
        self.world_depth_asset_generation = 0;
        self.world_depth_ignored = Arc::from([]);
        self.world_depth_geometry.clear();
        self.world_depth_chunks.clear();
        self.world_asset_candidates.clear();
        self.world_asset_cursor = 0;
        self.world_extra = None;
        self.world_full = Arc::from([]);
        self.world_full_base = Arc::from([]);
        self.world_full_extra = Arc::from([]);
        self.world_depth = Arc::from([]);

    }

    pub(super) fn world_depth(
        &mut self,
        geometry: &[VisibilityObb],
        generation: u64,
        ignored_parts: Arc<[usize]>,
    ) -> Arc<[DepthMesh]> {

        self.poll_assets();
        let source_changed = self.world_depth_generation != Some(generation)
            || !(Arc::ptr_eq(&self.world_depth_ignored, &ignored_parts)
                || self.world_depth_ignored.as_ref() == ignored_parts.as_ref());
        if source_changed {

            let extra = geometry
                .iter()
                .copied()
                .filter(|part| !world_depth_candidate(*part, &ignored_parts))
                .collect::<Vec<_>>();
            if self.world_extra.as_ref().is_none_or(|cached| cached.geometry != extra) {
                self.world_extra = Some(DepthChunk { geometry: extra, dirty: true, meshes: Arc::from([]) });
            }

        }
        let geometry_changed = if source_changed {

            let next = geometry
                .iter()
                .copied()
                .filter(|part| world_depth_candidate(*part, &ignored_parts))
                .collect::<Vec<_>>();
            if next == self.world_depth_geometry {
                false
            } else {

                self.world_depth_geometry = next;
                true

            }

        } else {
            false
        };
        self.world_depth_generation = Some(generation);
        self.world_depth_ignored = ignored_parts;
        if source_changed {

            let mut seen = HashSet::new();
            self.world_asset_candidates.clear();
            self.world_asset_candidates.extend(
                geometry
                    .iter()
                    .filter_map(|part| part.mesh_id().map(|id| (id, part.address())))
                    .filter(|(id, _)| seen.insert(*id)),
            );
            self.world_asset_cursor = 0;
            self.retain_assets();

        }
        self.request_world_assets();
        if !geometry_changed && self.world_depth_asset_generation == self.asset_generation {
            return Arc::clone(&self.world_depth);
        }

        self.world_depth_asset_generation = self.asset_generation;
        let mut changed = geometry_changed;
        let mut count = 0;
        // moving one part must not invalidate the entire map upload.
        for (index, parts) in self.world_depth_geometry.chunks(64).enumerate() {

            if self.world_depth_chunks.get(index).is_none_or(|chunk| chunk.geometry != parts || chunk.dirty) {

                let chunk = DepthChunk {
                    geometry: parts.to_vec(),
                    dirty: false,
                    meshes: world_depth_meshes(parts, &self.depth_assets),
                };
                if index < self.world_depth_chunks.len() {
                    self.world_depth_chunks[index] = chunk;
                } else {
                    self.world_depth_chunks.push(chunk);
                }
                changed = true;

            }
            count += 1;

        }
        self.world_depth_chunks.truncate(count);
        if changed {
            self.world_depth = self
                .world_depth_chunks
                .iter()
                .flat_map(|chunk| chunk.meshes.iter().cloned())
                .collect::<Vec<_>>()
                .into();
        }
        Arc::clone(&self.world_depth)

    }

    pub(super) fn full_world_depth(&mut self) -> Arc<[DepthMesh]> {

        if let Some(extra) = self.world_extra.as_mut()
            && extra.dirty
        {

            extra.meshes = world_depth_meshes(&extra.geometry, &self.depth_assets);
            extra.dirty = false;

        }
        let extra = self.world_extra.as_ref().map(|extra| &extra.meshes);
        if !Arc::ptr_eq(&self.world_full_base, &self.world_depth)
            || extra.is_some_and(|extra| !Arc::ptr_eq(&self.world_full_extra, extra))
        {

            self.world_full_base = Arc::clone(&self.world_depth);
            self.world_full_extra = extra.cloned().unwrap_or_else(|| Arc::from([]));
            self.world_full = if self.world_full_extra.is_empty() {
                Arc::clone(&self.world_depth)
            } else {
                self.world_depth.iter().chain(self.world_full_extra.iter()).cloned().collect::<Vec<_>>().into()
            };

        }
        Arc::clone(&self.world_full)

    }

    fn request_world_assets(&mut self) {

        let now = Instant::now();

        if self.world_asset_cursor >= self.world_asset_candidates.len()
            && self.retry_at.values().any(|retry| now >= *retry)
        {
            self.world_asset_cursor = 0;
        }
        while self.requested.len() < __max_world_asset_requests
            && self.world_asset_cursor < self.world_asset_candidates.len()
        {

            let (id, address) = self.world_asset_candidates[self.world_asset_cursor];
            self.world_asset_cursor += 1;
            if self.depth_assets.contains_key(&id)
                || self.requested.contains(&id)
                || self.retry_at.get(&id).is_some_and(|retry| now < *retry)
            {
                continue;
            }
            if self.request.send(AssetRequest::Load { id, character: address }).is_err() {
                break;
            }
            self.requested.insert(id);

        }

    }

    pub(super) fn bind_assets(&mut self, process: &TargetProcess) {

        if !self.asset_bound
            && let Ok(reader) = process.try_clone_reader()
            && self.request.send(AssetRequest::Bind(reader)).is_ok()
        {
            self.asset_bound = true;
        }

    }

    pub(crate) fn prepare(
        &mut self,
        process: &TargetProcess,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        settings: &UniversalEspSettings,
        custom_chams: &[ExactPlayerChams],
    ) {

        self.bind_assets(process);
        if !self.pose_bound
            && let Ok(reader) = process.try_clone_reader()
            && self.pose_request.try_send(PoseRequest::Bind(reader)).is_ok()
        {
            self.pose_bound = true;
        }
        self.poll_assets();
        self.poll_pose();
        let local_preview = local_preview
            .filter(|_| {
                crate::shared::esp_preview_scene::requested()
                    && !crate::shared::esp_preview_scene::ready()
            });

        if local_preview.is_some() || exact_scene_enabled(settings) || !custom_chams.is_empty() {

            self.refresh_one_part(process, players, local_preview, settings, custom_chams);
            self.request_pose(players, local_preview, settings, custom_chams);

        }

    }

    pub(super) fn stats(&self) -> ExactSceneStats {

        ExactSceneStats {
            pending: self.requested.len(),
            assets: if self.depth_only {
                self.depth_assets.len()
            } else {
                self.assets.len()
            },
            failed: self.retry_at.len(),
            mapped: self.part_assets.values().filter(|entry| entry.0.is_some()).count(),
            scan_status: self.last_scan,
            asset_error: self.last_error.clone(),
        }

    }

    pub(crate) fn build_outlines(
        &mut self,
        players: &[PlayerData],
        view_projection: Mat4,
        settings: &UniversalEspSettings,
        colors: &[(crate::services::players::PlayerKey, [u8; 4], ExactMeshStyle)],
    ) -> Option<ExactScene> {

        self.build_with_outline_colors(players, None, view_projection, &[], 0, settings, Some(colors), &[], None)
            .scene

    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build(
        &mut self,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        view_projection: Mat4,
        geometry: &[VisibilityObb],
        geometry_generation: u64,
        settings: &UniversalEspSettings,
        custom_chams: &[ExactPlayerChams],
        target_key: Option<crate::services::players::PlayerKey>,
    ) -> ExactSceneBuild {

        self.build_with_outline_colors(
            players,
            local_preview,
            view_projection,
            geometry,
            geometry_generation,
            settings,
            None,
            custom_chams,
            target_key,
        )

    }
}

mod scene_worker {
    use super::*;

    pub(super) fn preview_forward(live_pose: &HashMap<String, (Vec3, Mat3)>) -> [f32; 2] {

        let rotation = ["HumanoidRootPart", "LowerTorso", "Torso", "UpperTorso"]
            .iter()
            .find_map(|name| live_pose.get(*name).map(|(_, rotation)| *rotation));
        let Some(rotation) = rotation else {
            return [0.0, 1.0];
        };
        let forward = [-rotation.data[2], -rotation.data[8]];
        let length = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();

        if length.is_finite() && length > 0.00001 {
            [forward[0] / length, forward[1] / length]
        } else {
            [0.0, 1.0]
        }

    }

    pub(super) fn pose_worker(requests: Receiver<PoseRequest>, results: Sender<PoseResult>) {

        let mut process = None;
        while let Ok(request) = requests.recv() {
            match request {

                PoseRequest::Bind(reader) => process = Some(reader),
                PoseRequest::Scan(addresses) => {

                    let mut poses = HashMap::with_capacity(addresses.len());
                    if let Some(process) = process.as_ref() {
                        for address in addresses.iter().copied() {
                            if let Some(pose) = read_part_pose(process, address) {
                                poses.insert(address, pose);
                            }
                        }
                    }
                    if results.send(PoseResult { poses }).is_err() {
                        break;
                    }

                }

            }
        }

    }

    fn read_part_pose(process: &TargetProcess, address: usize) -> Option<PartPose> {

        let primitive = Instance::new(process, address).primitive().ok().flatten()?;
        let position = process.read::<Vec3>(part_offset(primitive, offsets::primitive::__position)?).ok()?;
        let rotation = process.read::<Mat3>(part_offset(primitive, offsets::primitive::__rotation)?).ok()?;
        Some(PartPose { position, rotation })

    }

    fn part_offset(address: usize, offset: usize) -> Option<usize> {

        address.checked_add(offset)

    }

    #[cfg(test)]
    #[path = "../../../../tests/unit/games/universal/scene.services/scene_worker/inline_tests.rs"]
    mod tests;
}
use scene_worker::pose_worker;

fn exact_scene_enabled(settings: &UniversalEspSettings) -> bool {

    settings.enabled && settings.wallcheck || chams_layers_enabled(settings)

}

pub(super) fn chams_layers_enabled(settings: &UniversalEspSettings) -> bool {

    settings.chams_enabled && settings.chams_through_walls && (settings.chams_fill || settings.chams_outline)

}

#[cfg(test)]
#[path = "../../../tests/unit/games/universal/scene.services/inline_chams_activation_tests.rs"]
mod chams_activation_tests;

fn chams_color(
    player: &PlayerData,
    settings: &UniversalEspSettings,
    target_key: Option<crate::services::players::PlayerKey>,
) -> [u8; 4] {

    if target_key == Some(player.key) {
        parse_color(&settings.chams_target_fill_color)
    } else if player.filtered_teammate() {
        parse_color(&settings.chams_team_fill_color)
    } else {
        parse_color(&settings.chams_hidden_fill_color)
    }

}

fn scaled_alpha(opacity: f32, player: &PlayerData, settings: &UniversalEspSettings) -> u8 {

    let fade = if player.distance <= settings.fade_distance || settings.fade_distance >= settings.max_distance {
        1.0
    } else {
        ((settings.max_distance - player.distance) / (settings.max_distance - settings.fade_distance)).clamp(0.0, 1.0)
    };
    (opacity.clamp(0.0, 1.0) * fade * 255.0).round() as u8

}

fn opacity_alpha(opacity: f32) -> u8 {

    (opacity.clamp(0.0, 1.0) * 255.0).round() as u8

}

fn tracked_players<'a>(
    players: &'a [PlayerData],
    local_preview: Option<&'a PlayerData>,
    settings: &'a UniversalEspSettings,
    custom_chams: &'a [ExactPlayerChams],
) -> impl Iterator<Item = &'a PlayerData> {

    let __remote_enabled = exact_scene_enabled(settings);

    local_preview.into_iter().chain(players.iter().filter(move |player| {
        __remote_enabled && eligible(player, settings) || custom_chams.iter().any(|style| style.key == player.key)
    }))

}

fn avatar_part(name: &str) -> bool {

    name != "HumanoidRootPart"

}

fn ready_part<'a>(part: PartAsset, assets: &'a HashMap<u64, Arc<MeshAsset>>) -> Option<ReadyPart<'a>> {

    match part {

        PartAsset::Mesh { id, fit } => assets.get(&id).map(|asset| ReadyPart::Mesh(asset.as_ref(), fit)),
        PartAsset::Native(shape) => Some(ReadyPart::Native(shape)),

    }

}

fn world_depth_candidate(part: VisibilityObb, ignored_parts: &[usize]) -> bool {

    ignored_parts.binary_search(&part.address()).is_err()

}

#[cfg(test)]
#[path = "../../../tests/unit/games/universal/scene.services/inline_world_depth_tests.rs"]
mod world_depth_tests;

#[cfg(test)]
#[path = "../../../tests/unit/games/universal/scene.services/inline_exact_part_tests.rs"]
mod exact_part_tests;

#[cfg(test)]
#[path = "../../../tests/unit/games/universal/scene.services/inline___world_depth_cache_tests.rs"]
mod world_depth_cache_tests;

#[cfg(test)]
#[path = "../../../tests/unit/games/universal/scene.services/inline___frustum_tests.rs"]
mod frustum_tests;
