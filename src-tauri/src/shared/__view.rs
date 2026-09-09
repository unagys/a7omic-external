use super::shared_math::{Mat4, Vec3};

#[derive(Clone, Copy, Default)]
pub(crate) struct Frustum {
    planes: [[f32; 4]; 5],
}

impl Frustum {
    pub(crate) fn new(matrix: Mat4) -> Self {
        let m = matrix.data;
        if !m.into_iter().all(f32::is_finite) {
            return Self::default();
        }
        let mut planes = [[0.0; 4]; 5];
        // leave room for the outline at the screen edge.
        for (index, (row, sign)) in [(0, 1.0), (0, -1.0), (4, 1.0), (4, -1.0)]
            .into_iter()
            .enumerate()
        {
            for column in 0..4 {
                planes[index][column] = m[12 + column] * 1.005 + m[row + column] * sign;
            }
        }
        // keep near-plane intersections; distance settings own the far limit.
        planes[4].copy_from_slice(&m[12..16]);
        Self { planes }
    }

    pub(crate) fn intersects_bounds(&self, min: Vec3, max: Vec3) -> bool {
        if ![min.x, min.y, min.z, max.x, max.y, max.z]
            .into_iter()
            .all(f32::is_finite)
        {
            return true;
        }
        self.planes.iter().all(|plane| {
            let point = [
                if plane[0] >= 0.0 { max.x } else { min.x },
                if plane[1] >= 0.0 { max.y } else { min.y },
                if plane[2] >= 0.0 { max.z } else { min.z },
            ];
            plane[0] * point[0] + plane[1] * point[1] + plane[2] * point[2] + plane[3] >= -0.0001
        })
    }
}

/**BEGIN vertex bounds */
pub(crate) fn vertex_bounds(vertices: &[Vec3]) -> [Vec3; 2] {
    let mut min = Vec3 {
        x: f32::INFINITY,
        y: f32::INFINITY,
        z: f32::INFINITY,
    };
    let mut max = Vec3 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
        z: f32::NEG_INFINITY,
    };
    for vertex in vertices {
        if ![vertex.x, vertex.y, vertex.z]
            .into_iter()
            .all(f32::is_finite)
        {
            return [Vec3 {
                x: f32::NAN,
                ..Default::default()
            }; 2];
        }
        min.x = min.x.min(vertex.x);
        min.y = min.y.min(vertex.y);
        min.z = min.z.min(vertex.z);
        max.x = max.x.max(vertex.x);
        max.y = max.y.max(vertex.y);
        max.z = max.z.max(vertex.z);
    }
    [min, max]
}
