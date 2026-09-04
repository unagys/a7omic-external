use super::*;

pub(super) fn window_frame_mesh() -> &'static (Arc<[crate::shared::frame::MeshVertex]>, Arc<[u32]>)
{
    static __MESH: OnceLock<(Arc<[crate::shared::frame::MeshVertex]>, Arc<[u32]>)> =
        OnceLock::new();

    __MESH.get_or_init(|| {
        let outer = 0.5;
        let inner = 0.47;
        let depth = 0.5;
        let mut vertices = Vec::with_capacity(64);
        let mut indices = Vec::with_capacity(96);

        for (z, normal) in [(-depth, [0.0, 0.0, -1.0]), (depth, [0.0, 0.0, 1.0])] {
            push_window_quad(
                &mut vertices,
                &mut indices,
                [
                    [-outer, inner, z],
                    [outer, inner, z],
                    [outer, outer, z],
                    [-outer, outer, z],
                ],
                normal,
            );
            push_window_quad(
                &mut vertices,
                &mut indices,
                [
                    [-outer, -outer, z],
                    [outer, -outer, z],
                    [outer, -inner, z],
                    [-outer, -inner, z],
                ],
                normal,
            );
            push_window_quad(
                &mut vertices,
                &mut indices,
                [
                    [-outer, -inner, z],
                    [-inner, -inner, z],
                    [-inner, inner, z],
                    [-outer, inner, z],
                ],
                normal,
            );
            push_window_quad(
                &mut vertices,
                &mut indices,
                [
                    [inner, -inner, z],
                    [outer, -inner, z],
                    [outer, inner, z],
                    [inner, inner, z],
                ],
                normal,
            );
        }

        for (points, normal) in [
            (
                [
                    [-outer, outer, -depth],
                    [outer, outer, -depth],
                    [outer, outer, depth],
                    [-outer, outer, depth],
                ],
                [0.0, 1.0, 0.0],
            ),
            (
                [
                    [-outer, -outer, -depth],
                    [outer, -outer, -depth],
                    [outer, -outer, depth],
                    [-outer, -outer, depth],
                ],
                [0.0, -1.0, 0.0],
            ),
            (
                [
                    [-outer, -outer, -depth],
                    [-outer, outer, -depth],
                    [-outer, outer, depth],
                    [-outer, -outer, depth],
                ],
                [-1.0, 0.0, 0.0],
            ),
            (
                [
                    [outer, -outer, -depth],
                    [outer, outer, -depth],
                    [outer, outer, depth],
                    [outer, -outer, depth],
                ],
                [1.0, 0.0, 0.0],
            ),
            (
                [
                    [-inner, inner, -depth],
                    [inner, inner, -depth],
                    [inner, inner, depth],
                    [-inner, inner, depth],
                ],
                [0.0, -1.0, 0.0],
            ),
            (
                [
                    [-inner, -inner, -depth],
                    [inner, -inner, -depth],
                    [inner, -inner, depth],
                    [-inner, -inner, depth],
                ],
                [0.0, 1.0, 0.0],
            ),
            (
                [
                    [-inner, -inner, -depth],
                    [-inner, inner, -depth],
                    [-inner, inner, depth],
                    [-inner, -inner, depth],
                ],
                [1.0, 0.0, 0.0],
            ),
            (
                [
                    [inner, -inner, -depth],
                    [inner, inner, -depth],
                    [inner, inner, depth],
                    [inner, -inner, depth],
                ],
                [-1.0, 0.0, 0.0],
            ),
        ] {
            push_window_quad(&mut vertices, &mut indices, points, normal);
        }

        (Arc::from(vertices), Arc::from(indices))
    })
}

fn push_window_quad(
    vertices: &mut Vec<crate::shared::frame::MeshVertex>,
    indices: &mut Vec<u32>,
    mut points: [[f32; 3]; 4],
    normal: [f32; 3],
) {
    let edge_a = [
        points[1][0] - points[0][0],
        points[1][1] - points[0][1],
        points[1][2] - points[0][2],
    ];
    let edge_b = [
        points[2][0] - points[0][0],
        points[2][1] - points[0][1],
        points[2][2] - points[0][2],
    ];
    let winding = [
        edge_a[1] * edge_b[2] - edge_a[2] * edge_b[1],
        edge_a[2] * edge_b[0] - edge_a[0] * edge_b[2],
        edge_a[0] * edge_b[1] - edge_a[1] * edge_b[0],
    ];

    if winding[0] * normal[0] + winding[1] * normal[1] + winding[2] * normal[2] < 0.0 {
        points.swap(1, 3);
    }
    let start = vertices.len() as u32;

    vertices.extend(points.map(|position| crate::shared::frame::MeshVertex {
        position,
        normal,
        joints: [0; 4],
        weights: [0.0; 4],
    }));
    indices.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
}
