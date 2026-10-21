use crate::shared::frame::WorldScene;
use crate::shared::shared_math::{Mat4, Vec3};

use super::WorldRenderer;

impl WorldRenderer {
    pub(in crate::platform) fn depth_clip(
        &self,
        scene: &WorldScene,
        width: u32,
        height: u32,
    ) -> [u32; 4] {

        let full = [0, 0, width, height];
        #[cfg(test)]
        if self.depth_clip_disabled {
            return full;
        }
        let mut min = [width as f32, height as f32];
        let mut max = [0.0_f32; 2];
        for batch in scene.batches.iter() {
            let Some(upload) = self.geometry.get(&batch.key) else {
                continue;
            };
            for instance in batch.instances.iter() {
                let Some([left, bottom, right, top]) =
                    projected_bounds(upload.bounds, instance.model, scene.view_projection)
                else {
                    return full;
                };
                min[0] = min[0].min((left + 1.0) * width as f32 * 0.5);
                min[1] = min[1].min((1.0 - top) * height as f32 * 0.5);
                max[0] = max[0].max((right + 1.0) * width as f32 * 0.5);
                max[1] = max[1].max((1.0 - bottom) * height as f32 * 0.5);
            }
        }
        // the widest world outline is 1.55 pixels; include rasterization rounding.
        let left = (min[0] - 3.0).floor().clamp(0.0, width as f32) as u32;
        let top = (min[1] - 3.0).floor().clamp(0.0, height as f32) as u32;
        let right = (max[0] + 3.0).ceil().clamp(0.0, width as f32) as u32;
        let bottom = (max[1] + 3.0).ceil().clamp(0.0, height as f32) as u32;
        [
            left,
            top,
            right.saturating_sub(left),
            bottom.saturating_sub(top),
        ]

    }
}

pub(super) fn contains(outer: [u32; 4], inner: [u32; 4]) -> bool {
    inner[0] >= outer[0]
        && inner[1] >= outer[1]
        && inner[0] + inner[2] <= outer[0] + outer[2]
        && inner[1] + inner[3] <= outer[1] + outer[3]
}

pub(super) fn bounds(vertices: &[crate::shared::frame::MeshVertex]) -> [Vec3; 2] {

    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for vertex in vertices {
        if !vertex.position.into_iter().all(f32::is_finite) {
            return [Vec3 {
                x: f32::NAN,
                ..Default::default()
            }; 2];
        }
        for axis in 0..3 {
            min[axis] = min[axis].min(vertex.position[axis]);
            max[axis] = max[axis].max(vertex.position[axis]);
        }
    }
    [min, max].map(|[x, y, z]| Vec3 { x, y, z })

}

fn projected_bounds(bounds: [Vec3; 2], model: Mat4, camera: Mat4) -> Option<[f32; 4]> {

    let min = [bounds[0].x, bounds[0].y, bounds[0].z];
    let max = [bounds[1].x, bounds[1].y, bounds[1].z];
    let center: [f32; 3] = std::array::from_fn(|axis| min[axis] * 0.5 + max[axis] * 0.5);
    let extent: [f32; 3] = std::array::from_fn(|axis| max[axis] * 0.5 - min[axis] * 0.5);
    let ranges = [0, 1, 3].map(|row| {
        let coefficients: [f32; 4] = std::array::from_fn(|column| {
            (0..4)
                .map(|index| camera.data[row * 4 + index] * model.data[index * 4 + column])
                .sum()
        });
        let center = coefficients[3]
            + (0..3)
                .map(|axis| coefficients[axis] * center[axis])
                .sum::<f32>();
        let radius = (0..3)
            .map(|axis| coefficients[axis].abs() * extent[axis])
            .sum::<f32>();
        [center - radius, center + radius]
    });
    // a near-plane crossing needs clipping, so keep the full viewport.
    if ranges[2][0] <= 0.0001 || !ranges.into_iter().flatten().all(f32::is_finite) {
        return None;
    }
    let axes = [ranges[0], ranges[1]].map(|[min, max]| {
        [
            min / ranges[2][usize::from(min >= 0.0)],
            max / ranges[2][usize::from(max <= 0.0)],
        ]
    });
    Some([axes[0][0], axes[1][0], axes[0][1], axes[1][1]])

}

#[cfg(test)]
#[path = "tests/clip/__inline_tests.rs"]
mod tests;
