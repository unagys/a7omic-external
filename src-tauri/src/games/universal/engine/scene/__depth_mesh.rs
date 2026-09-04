use super::*;

pub(in crate::games::universal::engine::scene) fn depth_mesh(geometry: &[VisibilityObb]) -> Option<DepthMesh> {
    let mut vertices = Vec::with_capacity(geometry.len().saturating_mul(8));
    let mut indices = Vec::with_capacity(geometry.len().saturating_mul(36));
    for obb in geometry {
        let base = vertices.len() as u32;
        for local in __CUBE_VERTICES {
            vertices.push(world_vertex(*obb, local));
        }
        indices.extend(__CUBE_INDICES.map(|index| base + index));
    }
    (!vertices.is_empty()).then(|| DepthMesh {
        vertices: Arc::from(vertices),
        indices: Arc::from(indices),
        model: identity(),
    })
}

pub(in crate::games::universal::engine::scene) fn world_depth_meshes(
    geometry: &[VisibilityObb],
    assets: &HashMap<u64, Arc<MeshAsset>>,
    depth_vertices: &HashMap<u64, Arc<[Vec3]>>,
) -> Arc<[DepthMesh]> {
    let boxes = geometry
        .iter()
        .copied()
        .filter(|part| part.box_depth_proxy())
        .collect::<Vec<_>>();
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
            let model = mesh_model(part.position, part.rotation, part.size,
                MeshFit::Bounds, [0.0; 3], [1.0; 3]);
            append_depth(&mut combined_vertices, &mut combined_indices,
                vertices.iter().map(|vertex| Vec3 {
                    x: vertex.position[0], y: vertex.position[1], z: vertex.position[2],
                }), indices, model);
            continue;
        }
        let Some(id) = part.mesh_id() else {
            continue;
        };
        let Some(asset) = assets.get(&id) else {
            continue;
        };
        let Some(vertices) = depth_vertices.get(&id) else {
            continue;
        };
        let model = mesh_model(
            part.position,
            part.rotation,
            part.size,
            MeshFit::Bounds,
            asset.center,
            asset.extent,
        );
        append_depth(&mut combined_vertices, &mut combined_indices,
            vertices.iter().copied(), &asset.indices, model);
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
    vertices: &mut Vec<Vec3>, indices: &mut Vec<u32>,
    points: impl ExactSizeIterator<Item = Vec3>, faces: &[u32], model: Mat4,
) {

    let count = points.len();
    if count < 3 || faces.len() < 3 || faces.len() % 3 != 0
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
        x: model.data[0] * point.x
            + model.data[1] * point.y
            + model.data[2] * point.z
            + model.data[3],
        y: model.data[4] * point.x
            + model.data[5] * point.y
            + model.data[6] * point.z
            + model.data[7],
        z: model.data[8] * point.x
            + model.data[9] * point.y
            + model.data[10] * point.z
            + model.data[11],
    }
}

fn world_vertex(obb: VisibilityObb, local: [f32; 3]) -> Vec3 {
    let scaled = [
        local[0] * obb.size.x,
        local[1] * obb.size.y,
        local[2] * obb.size.z,
    ];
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

const __CUBE_VERTICES: [[f32; 3]; 8] = [
    [-0.5, -0.5, -0.5],
    [0.5, -0.5, -0.5],
    [0.5, 0.5, -0.5],
    [-0.5, 0.5, -0.5],
    [-0.5, -0.5, 0.5],
    [0.5, -0.5, 0.5],
    [0.5, 0.5, 0.5],
    [-0.5, 0.5, 0.5],
];
const __CUBE_INDICES: [u32; 36] = [
    0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 1, 2, 6, 1, 6, 5, 3, 0,
    4, 3, 4, 7,
];
