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
    static __BLOCK: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

    __BLOCK.get_or_init(|| {
        let faces = [
            (
                [
                    [-0.5, -0.5, -0.5],
                    [-0.5, 0.5, -0.5],
                    [0.5, 0.5, -0.5],
                    [0.5, -0.5, -0.5],
                ],
                [0.0, 0.0, -1.0],
            ),
            (
                [
                    [-0.5, -0.5, 0.5],
                    [0.5, -0.5, 0.5],
                    [0.5, 0.5, 0.5],
                    [-0.5, 0.5, 0.5],
                ],
                [0.0, 0.0, 1.0],
            ),
            (
                [
                    [-0.5, -0.5, -0.5],
                    [-0.5, -0.5, 0.5],
                    [-0.5, 0.5, 0.5],
                    [-0.5, 0.5, -0.5],
                ],
                [-1.0, 0.0, 0.0],
            ),
            (
                [
                    [0.5, -0.5, -0.5],
                    [0.5, 0.5, -0.5],
                    [0.5, 0.5, 0.5],
                    [0.5, -0.5, 0.5],
                ],
                [1.0, 0.0, 0.0],
            ),
            (
                [
                    [-0.5, -0.5, -0.5],
                    [0.5, -0.5, -0.5],
                    [0.5, -0.5, 0.5],
                    [-0.5, -0.5, 0.5],
                ],
                [0.0, -1.0, 0.0],
            ),
            (
                [
                    [-0.5, 0.5, -0.5],
                    [-0.5, 0.5, 0.5],
                    [0.5, 0.5, 0.5],
                    [0.5, 0.5, -0.5],
                ],
                [0.0, 1.0, 0.0],
            ),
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
    static __BALL: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

    __BALL.get_or_init(|| {
        const __SEGMENTS: usize = 24;
        const __RINGS: usize = 12;
        let mut positions = vec![[0.0, 0.5, 0.0], [0.0, -0.5, 0.0]];
        let mut faces = Vec::new();

        for ring in 1..__RINGS {
            let angle = std::f32::consts::PI * ring as f32 / __RINGS as f32;

            for segment in 0..__SEGMENTS {
                let around = std::f32::consts::TAU * segment as f32 / __SEGMENTS as f32;

                positions.push([
                    0.5 * angle.sin() * around.cos(),
                    0.5 * angle.cos(),
                    0.5 * angle.sin() * around.sin(),
                ]);
            }
        }
        for segment in 0..__SEGMENTS {
            let next = (segment + 1) % __SEGMENTS;

            faces.push([0, 2 + segment, 2 + next]);
            for ring in 0..(__RINGS - 2) {
                let current = 2 + ring * __SEGMENTS + segment;
                let current_next = 2 + ring * __SEGMENTS + next;
                let below = current + __SEGMENTS;
                let below_next = current_next + __SEGMENTS;

                faces.extend([
                    [current, below, below_next],
                    [current, below_next, current_next],
                ]);
            }
            let last = 2 + (__RINGS - 2) * __SEGMENTS;

            faces.push([1, last + next, last + segment]);
        }
        indexed_mesh(positions, faces)
    })
}

fn cylinder_mesh() -> &'static (Arc<[MeshVertex]>, Arc<[u32]>) {
    static __CYLINDER: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

    __CYLINDER.get_or_init(|| {
        const __SEGMENTS: usize = 24;
        let mut positions = vec![[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0]];
        let mut faces = Vec::new();

        for segment in 0..__SEGMENTS {
            let angle = std::f32::consts::TAU * segment as f32 / __SEGMENTS as f32;

            positions.extend([
                [-0.5, 0.5 * angle.cos(), 0.5 * angle.sin()],
                [0.5, 0.5 * angle.cos(), 0.5 * angle.sin()],
            ]);
        }
        for segment in 0..__SEGMENTS {
            let next = (segment + 1) % __SEGMENTS;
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
    static __WEDGE: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

    __WEDGE.get_or_init(|| {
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
    static __CORNER_WEDGE: OnceLock<(Arc<[MeshVertex]>, Arc<[u32]>)> = OnceLock::new();

    __CORNER_WEDGE.get_or_init(|| {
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

fn indexed_mesh(
    positions: Vec<[f32; 3]>,
    faces: Vec<[usize; 3]>,
) -> (Arc<[MeshVertex]>, Arc<[u32]>) {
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
