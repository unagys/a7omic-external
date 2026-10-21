use crate::shared::view::Frustum;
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
#[path = "../../../tests/unit/platform/overlay/depth_view/inline_tests.rs"]
mod tests;
