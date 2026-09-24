use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, RwLock};
use std::{path::PathBuf, thread};

use base64::Engine;
use serde::Serialize;

use super::frame::{MeshVertex, SkinnedMesh};
use super::math::Mat4;

static __READY: AtomicBool = AtomicBool::new(false);
static __SCENE: LazyLock<RwLock<Option<Arc<[EspPreviewAvatarCapture]>>>> =
    LazyLock::new(|| RwLock::new(None));

#[derive(Clone, Debug)]
pub(crate) struct EspPreviewAvatarCapture {
    pub(crate) user_id: Option<u64>,
    pub(crate) username: String,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) distance: f32,
    pub(crate) weapon: Option<String>,
    pub(crate) forward: [f32; 2],
    pub(crate) meshes: Arc<[SkinnedMesh]>,
}

#[derive(Debug, Serialize)]
pub(crate) struct EspPreviewSceneDto {
    pub(crate) avatars: Vec<EspPreviewAvatarDto>,
}

#[derive(Debug, Serialize)]
pub(crate) struct EspPreviewAvatarDto {
    pub(crate) user_id: Option<u64>,
    pub(crate) username: String,
    pub(crate) health: f32,
    pub(crate) max_health: f32,
    pub(crate) distance: f32,
    pub(crate) weapon: Option<String>,
    pub(crate) meshes: Vec<EspPreviewMeshDto>,
}

#[derive(Debug, Serialize)]
pub(crate) struct EspPreviewMeshDto {
    pub(crate) vertex_count: usize,
    pub(crate) index_count: usize,
    pub(crate) positions: String,
    pub(crate) normals: String,
    pub(crate) indices: String,
}

pub(crate) fn capture(avatars: Vec<EspPreviewAvatarCapture>) {
    if avatars.is_empty() || __READY.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut scene) = __SCENE.write() else {
        return;
    };
    if scene.is_some() {
        return;
    }
    let avatars: Arc<[EspPreviewAvatarCapture]> = Arc::from(avatars);

    *scene = Some(avatars.clone());
    __READY.store(true, Ordering::Release);
    let _ = thread::Builder::new()
        .name("fatomic-esp-preview-cache".to_string())
        .spawn(move || cache(avatars));
}

pub(crate) fn preview() -> Option<EspPreviewSceneDto> {
    let scene = __SCENE.read().ok()?.clone()?;
    bake_scene(scene.as_ref())
}

fn bake_scene(scene: &[EspPreviewAvatarCapture]) -> Option<EspPreviewSceneDto> {
    let avatars = scene.iter().filter_map(bake_avatar).collect::<Vec<_>>();

    (!avatars.is_empty()).then_some(EspPreviewSceneDto { avatars })
}

fn cache(scene: Arc<[EspPreviewAvatarCapture]>) {
    let Some(preview) = bake_scene(scene.as_ref()) else {
        return;
    };
    let Ok(bytes) = serde_json::to_vec(&preview) else {
        return;
    };
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return;
    };
    let path = PathBuf::from(root)
        .join("Fatomic")
        .join("esp_preview_scene.json");

    let _ = super::atomic_file::write_atomic(&path, &bytes);
}

fn bake_avatar(avatar: &EspPreviewAvatarCapture) -> Option<EspPreviewAvatarDto> {
    let mut meshes = avatar
        .meshes
        .iter()
        .filter_map(bake_mesh)
        .collect::<Vec<_>>();
    if meshes.is_empty() {
        return None;
    }
    align_meshes(&mut meshes, avatar.forward)?;
    center_meshes(&mut meshes)?;
    Some(EspPreviewAvatarDto {
        user_id: avatar.user_id,
        username: avatar.username.clone(),
        health: avatar.health,
        max_health: avatar.max_health,
        distance: avatar.distance,
        weapon: avatar.weapon.clone(),
        meshes,
    })
}

fn align_meshes(meshes: &mut [EspPreviewMeshDto], forward: [f32; 2]) -> Option<()> {
    let length = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();
    if !length.is_finite() || length <= 0.00001 {
        return None;
    }
    let sine = -forward[0] / length;
    let cosine = forward[1] / length;
    for mesh in meshes {
        let position_bytes = base64::engine::general_purpose::STANDARD
            .decode(&mesh.positions)
            .ok()?;
        let normal_bytes = base64::engine::general_purpose::STANDARD
            .decode(&mesh.normals)
            .ok()?;
        let mut positions = bytemuck::try_cast_slice::<u8, f32>(&position_bytes)
            .ok()?
            .to_vec();
        let mut normals = bytemuck::try_cast_slice::<u8, f32>(&normal_bytes)
            .ok()?
            .to_vec();
        for point in positions.chunks_exact_mut(3) {
            let x = point[0];
            let z = point[2];

            point[0] = cosine * x + sine * z;
            point[2] = -sine * x + cosine * z;
        }
        for normal in normals.chunks_exact_mut(3) {
            let x = normal[0];
            let z = normal[2];

            normal[0] = cosine * x + sine * z;
            normal[2] = -sine * x + cosine * z;
        }
        mesh.positions = encode_f32(&positions);
        mesh.normals = encode_f32(&normals);
    }
    Some(())
}

fn bake_mesh(mesh: &SkinnedMesh) -> Option<EspPreviewMeshDto> {
    if mesh.vertices.is_empty()
        || mesh.indices.is_empty()
        || mesh.bones.is_empty()
        || mesh
            .indices
            .iter()
            .any(|index| *index as usize >= mesh.vertices.len())
    {
        return None;
    }
    let mut positions = Vec::with_capacity(mesh.vertices.len() * 3);
    let mut normals = Vec::with_capacity(mesh.vertices.len() * 3);
    for vertex in mesh.vertices.iter() {
        let (position, normal) = bake_vertex(vertex, mesh.bones.as_ref(), mesh.model)?;
        positions.extend(position);
        normals.extend(normal);
    }
    Some(EspPreviewMeshDto {
        vertex_count: mesh.vertices.len(),
        index_count: mesh.indices.len(),
        positions: encode_f32(&positions),
        normals: encode_f32(&normals),
        indices: encode_u32(mesh.indices.as_ref()),
    })
}

fn bake_vertex(vertex: &MeshVertex, bones: &[Mat4], model: Mat4) -> Option<([f32; 3], [f32; 3])> {
    if vertex
        .joints
        .iter()
        .any(|joint| *joint as usize >= bones.len())
        || vertex
            .weights
            .iter()
            .chain(vertex.position.iter())
            .chain(vertex.normal.iter())
            .any(|value| !value.is_finite())
    {
        return None;
    }
    let total = vertex.weights.iter().sum::<f32>();
    let mut position = [
        vertex.position[0],
        vertex.position[1],
        vertex.position[2],
        1.0,
    ];
    let mut normal = [vertex.normal[0], vertex.normal[1], vertex.normal[2], 0.0];
    if total > 0.00001 {
        position = [0.0; 4];
        normal = [0.0; 4];
        for influence in 0..4 {
            let weight = vertex.weights[influence];
            let bone = bones[vertex.joints[influence] as usize];
            add_weighted(
                &mut position,
                transform(
                    bone,
                    [
                        vertex.position[0],
                        vertex.position[1],
                        vertex.position[2],
                        1.0,
                    ],
                ),
                weight,
            );
            add_weighted(
                &mut normal,
                transform(
                    bone,
                    [vertex.normal[0], vertex.normal[1], vertex.normal[2], 0.0],
                ),
                weight,
            );
        }
    }
    let world_position = transform(model, position);
    let world_normal = normalize(transform(model, normal))?;
    if world_position.iter().any(|value| !value.is_finite()) {
        return None;
    }
    Some((
        [world_position[0], world_position[1], world_position[2]],
        world_normal,
    ))
}

fn center_meshes(meshes: &mut [EspPreviewMeshDto]) -> Option<()> {
    let mut minimum = [f32::INFINITY; 3];
    let mut maximum = [f32::NEG_INFINITY; 3];
    let mut decoded = Vec::with_capacity(meshes.len());
    for mesh in meshes.iter() {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&mesh.positions)
            .ok()?;
        let positions = bytemuck::try_cast_slice::<u8, f32>(&bytes).ok()?.to_vec();
        for point in positions.chunks_exact(3) {
            for axis in 0..3 {
                minimum[axis] = minimum[axis].min(point[axis]);
                maximum[axis] = maximum[axis].max(point[axis]);
            }
        }
        decoded.push(positions);
    }
    if minimum
        .iter()
        .chain(maximum.iter())
        .any(|value| !value.is_finite())
    {
        return None;
    }
    let offset = [
        (minimum[0] + maximum[0]) * 0.5,
        minimum[1],
        (minimum[2] + maximum[2]) * 0.5,
    ];
    for (mesh, mut positions) in meshes.iter_mut().zip(decoded) {
        for point in positions.chunks_exact_mut(3) {
            for axis in 0..3 {
                point[axis] -= offset[axis];
            }
        }
        mesh.positions = encode_f32(&positions);
    }
    Some(())
}

fn transform(matrix: Mat4, vector: [f32; 4]) -> [f32; 4] {
    let mut result = [0.0; 4];
    for (row, target) in result.iter_mut().enumerate() {
        *target = (0..4)
            .map(|column| matrix.data[row * 4 + column] * vector[column])
            .sum();
    }
    result
}

fn add_weighted(target: &mut [f32; 4], source: [f32; 4], weight: f32) {
    for index in 0..4 {
        target[index] += source[index] * weight;
    }
}

fn normalize(vector: [f32; 4]) -> Option<[f32; 3]> {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    (length.is_finite() && length > 0.00001)
        .then(|| [vector[0] / length, vector[1] / length, vector[2] / length])
}

fn encode_f32(values: &[f32]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytemuck::cast_slice(values))
}

fn encode_u32(values: &[u32]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytemuck::cast_slice(values))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> Mat4 {
        Mat4 {
            data: [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    #[test]
    fn baked_vertex_matches_the_overlay_skinning_order() {
        let vertex = MeshVertex {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, 1.0, 0.0],
            joints: [0, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let mut bone = identity();
        bone.data[3] = 4.0;
        let mut model = identity();
        model.data[7] = 5.0;

        let (position, normal) = bake_vertex(&vertex, &[bone], model).unwrap();

        assert_eq!(position, [5.0, 7.0, 3.0]);
        assert_eq!(normal, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn preview_bake_canonicalizes_world_yaw() {
        let vertices = Arc::from([
            MeshVertex {
                position: [0.0, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                joints: [0; 4],
                weights: [1.0, 0.0, 0.0, 0.0],
            },
            MeshVertex {
                position: [1.0, 0.0, 0.0],
                normal: [1.0, 0.0, 0.0],
                joints: [0; 4],
                weights: [1.0, 0.0, 0.0, 0.0],
            },
            MeshVertex {
                position: [0.0, 1.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                joints: [0; 4],
                weights: [1.0, 0.0, 0.0, 0.0],
            },
        ]);
        let avatar = EspPreviewAvatarCapture {
            user_id: None,
            username: "fixture".to_string(),
            health: 100.0,
            max_health: 100.0,
            distance: 10.0,
            weapon: None,
            forward: [1.0, 0.0],
            meshes: Arc::from([SkinnedMesh {
                vertices,
                indices: Arc::from([0, 1, 2]),
                bones: Arc::from([identity()]),
                model: identity(),
                occluded_color: [255; 4],
            }]),
        };
        let baked = bake_avatar(&avatar).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&baked.meshes[0].positions)
            .unwrap();
        let positions = bytemuck::try_cast_slice::<u8, f32>(&bytes).unwrap();

        assert!(positions[3].abs() < 0.001, "forward x was not aligned");
        assert!(positions[5] > 0.49, "forward z was not aligned");
    }
}
