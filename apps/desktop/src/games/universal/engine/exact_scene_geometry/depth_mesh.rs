use std::sync::Arc;

use super::{VisibilityObb, identity};
use crate::shared::frame::DepthMesh;
use crate::shared::math::Vec3;

pub(in crate::games::universal::engine::exact_scene) fn depth_mesh(geometry: &[VisibilityObb]) -> Option<DepthMesh> {

    let mut vertices = Vec::with_capacity(geometry.len().saturating_mul(8));
    let mut indices = Vec::with_capacity(geometry.len().saturating_mul(36));
    for obb in geometry {

        let base = vertices.len() as u32;
        for local in cube_vertices {
            vertices.push(world_vertex(*obb, local));
        }
        indices.extend(cube_indices.map(|index| base + index));

    }
    (!vertices.is_empty()).then(|| DepthMesh {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        model: identity(),
    })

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

#[allow(non_upper_case_globals)]
const cube_vertices: [[f32; 3]; 8] = [
    [-0.5, -0.5, -0.5],
    [0.5, -0.5, -0.5],
    [0.5, 0.5, -0.5],
    [-0.5, 0.5, -0.5],
    [-0.5, -0.5, 0.5],
    [0.5, -0.5, 0.5],
    [0.5, 0.5, 0.5],
    [-0.5, 0.5, 0.5],
];
#[allow(non_upper_case_globals)]
const cube_indices: [u32; 36] = [
    0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6, 5, 3, 0, 4, 3, 4, 7,
];
