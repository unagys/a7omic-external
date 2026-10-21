use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct TargetShape {
    pub(crate) model: usize,
    pub(crate) position: Vec3,
    pub(crate) size: Vec3,
    pub(crate) rotation: Mat3,
    pub(crate) observed: Instant,
}

#[derive(Default)]
pub(super) struct TargetCollider {
    scope: Option<(usize, u64)>,
    parts: Option<(usize, usize, usize)>,
    retry_at: Option<Instant>,
}

impl TargetCollider {
    pub(super) fn read(&mut self, process: &dyn ProcessIo, model: usize, generation: u64) -> Option<TargetShape> {

        if self.scope != Some((model, generation)) {

            self.scope = Some((model, generation));
            self.parts = None;
            self.retry_at = None;

        }

        if model == 0 {
            return None;
        }

        let now = Instant::now();
        if self.parts.is_none() && self.retry_at.is_none_or(|retry| now >= retry) {

            self.retry_at = Some(now + missing_retry);
            self.parts = (|| {

                let colliders = Instance::new(process, model).find_child("Colliders").ok()??;
                let parry = colliders.find_child("Parry").ok()??;
                Some((colliders.address, parry.address, parry.primitive().ok()??))

            })();

        }

        let (colliders, parry, primitive) = self.parts?;
        let attached = Instance::new(process, colliders)
            .parent()
            .ok()
            .flatten()
            .is_some_and(|parent| parent.address == model)
            && Instance::new(process, parry)
                .parent()
                .ok()
                .flatten()
                .is_some_and(|parent| parent.address == colliders)
            && Instance::new(process, parry).primitive().ok().flatten() == Some(primitive);
        if !attached {

            self.parts = None;
            self.retry_at = None;
            return None;

        }

        let position = read_primitive_vec(process, primitive, offsets::primitive::position())?;
        let size = read_primitive_vec(process, primitive, offsets::primitive::size())?;
        let rotation = read_value::<Mat3>(process, primitive + offsets::primitive::rotation()).ok()?;
        if CollisionGeometry::obb(rotation, size, 0.0, 0.0).is_none() {
            return None;
        }

        Some(TargetShape { model, position, size, rotation, observed: Instant::now() })

    }
}
