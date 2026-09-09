use crate::shared::__view::Frustum;
use crate::shared::shared_math::{Mat4, Vec3};

#[derive(Default)]
pub(super) struct DepthView {
    camera: Option<[f32; 16]>,
    visible: Vec<bool>,
    #[cfg(test)]
    disabled: bool,
}

impl DepthView {
    pub(super) fn invalidate(&mut self) {
        self.camera = None;
    }

    pub(super) fn clear(&mut self) {
        self.camera = None;
        self.visible = Vec::new();
    }

    pub(super) fn update(&mut self, matrix: Mat4, bounds: impl Iterator<Item = [Vec3; 2]>) -> bool {
        #[cfg(test)]
        if self.disabled {
            return false;
        }
        if self.camera == Some(matrix.data) {
            return false;
        }
        self.camera = Some(matrix.data);
        let view = Frustum::new(matrix);
        let mut changed = false;
        let mut count = 0;
        for (index, [min, max]) in bounds.enumerate() {
            let visible = view.intersects_bounds(min, max);
            if let Some(previous) = self.visible.get_mut(index) {
                changed |= *previous != visible;
                *previous = visible;
            } else {
                self.visible.push(visible);
                changed = true;
            }
            count += 1;
        }
        changed |= self.visible.len() != count;
        self.visible.truncate(count);
        changed
    }

    pub(super) fn visible(&self, index: usize) -> bool {
        self.visible.get(index).copied().unwrap_or(true)
    }

    #[cfg(test)]
    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.disabled = !enabled;
        self.camera = None;
        self.visible.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_camera_skips_bounds_work_and_replaced_geometry_invalidates_it() {
        let matrix = Mat4 {
            data: [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
        };
        let mut view = DepthView::default();
        let outside = [
            Vec3 {
                x: 10.0,
                y: -1.0,
                z: 0.5,
            },
            Vec3 {
                x: 12.0,
                y: 1.0,
                z: 0.5,
            },
        ];
        assert!(view.update(matrix, [outside].into_iter()));
        assert!(!view.visible(0));
        assert!(!view.update(
            matrix,
            std::iter::from_fn(|| panic!("stationary view rescanned bounds"))
        ));
        view.invalidate();
        assert!(view.update(matrix, [[Vec3::default(); 2]].into_iter()));
        assert!(view.visible(0));
        view.invalidate();
        assert!(view.update(matrix, std::iter::empty()));
        assert!(view.visible.is_empty());
    }
}
