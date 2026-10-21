#![allow(non_upper_case_globals)]

use super::*;

const anchored_flag: u32 = 2;
const can_query_flag: u32 = 32;

#[derive(Clone, Copy, Debug)]
pub(super) struct VisibilityObb {
    pub(super) address: usize,
    pub(super) primitive: usize,
    pub(super) anchored: bool,
    pub(super) position: Vec3,
    pub(super) rotation: Mat3,
    pub(super) size: Vec3,
}

#[derive(Clone, Copy, Default)]
struct RayOrigin {
    local_start: Vec3,
    half: Vec3,
    epoch: u64,
}

#[derive(Default)]
pub(super) struct VisibilityRays {
    geometry: Option<(u64, usize, usize)>,
    camera: [u32; 3],
    epoch: u64,
    origins: Vec<RayOrigin>,
    #[cfg(test)]
    preparations: usize,
}

pub(super) struct VisibilityRayFrame<'a> {
    geometry: &'a [VisibilityObb],
    cache: &'a mut VisibilityRays,
    start: Vec3,
}

impl VisibilityRays {
    pub(super) fn frame<'a>(
        &'a mut self,
        geometry: &'a [VisibilityObb],
        start: Vec3,
        generation: u64,
    ) -> VisibilityRayFrame<'a> {

        let identity = (generation, geometry.as_ptr() as usize, geometry.len());
        let camera = [start.x.to_bits(), start.y.to_bits(), start.z.to_bits()];
        let changed = self.geometry != Some(identity);
        if changed {

            self.origins.clear();
            self.geometry = Some(identity);

        }
        if changed || self.camera != camera {

            self.epoch = self.epoch.wrapping_add(1);
            if self.epoch == 0 {

                self.origins.clear();
                self.epoch = 1;

            }
            self.camera = camera;

        }
        VisibilityRayFrame { geometry, cache: self, start }

    }

    pub(super) fn clear(&mut self) {

        *self = Self::default();

    }
}

impl VisibilityRayFrame<'_> {
    pub(super) fn occluded(&mut self, end: Vec3, ignored: &HashSet<usize>) -> bool {

        for index in 0..self.geometry.len() {
            if !ignored.contains(&self.geometry[index].address()) && self.intersects(index, end) {
                return true;
            }
        }
        false

    }

    fn intersects(&mut self, index: usize, end: Vec3) -> bool {

        let obb = self.geometry[index];
        if self.cache.origins.len() <= index {
            self.cache.origins.resize(index + 1, RayOrigin::default());
        }
        let origin = &mut self.cache.origins[index];
        if origin.epoch != self.cache.epoch {

            *origin = prepare_origin(self.start, obb, self.cache.epoch);
            #[cfg(test)]
            {
                self.cache.preparations += 1;
            }

        }
        segment_from_origin(end, obb, *origin)

    }
}

impl VisibilityObb {
    pub(super) fn address(self) -> usize {

        self.address

    }

    pub(super) fn primitive(self) -> usize {

        self.primitive

    }

    pub(super) fn anchored(self) -> bool {

        self.anchored

    }
}

pub(super) fn instance_primitive(process: &TargetProcess, address: usize) -> Option<usize> {

    let address = address.checked_add(offsets::base_part::primitive())?;
    process.read::<usize>(address).ok().filter(|address| *address != 0)

}

pub(super) fn read_obb(process: &TargetProcess, address: usize, primitive: usize) -> Option<VisibilityObb> {

    let flags = process.read::<u32>(field_address(primitive, offsets::primitive::flags())?).ok()?;
    if flags & can_query_flag == 0 {
        return None;
    }
    Some(VisibilityObb {
        address,
        primitive,
        anchored: flags & anchored_flag != 0,
        position: process.read(field_address(primitive, offsets::primitive::position())?).ok()?,
        rotation: process.read(field_address(primitive, offsets::primitive::rotation())?).ok()?,
        size: process.read(field_address(primitive, offsets::primitive::size())?).ok()?,
    })

}

pub(super) fn segment_intersects_obb(start: Vec3, end: Vec3, obb: VisibilityObb) -> bool {

    segment_from_origin(end, obb, prepare_origin(start, obb, 0))

}

fn prepare_origin(start: Vec3, obb: VisibilityObb, epoch: u64) -> RayOrigin {

    RayOrigin {
        local_start: to_local(start, obb),
        half: Vec3 {
            x: obb.size.x.abs() * 0.5,
            y: obb.size.y.abs() * 0.5,
            z: obb.size.z.abs() * 0.5,
        },
        epoch,
    }

}

fn segment_from_origin(end: Vec3, obb: VisibilityObb, origin: RayOrigin) -> bool {

    let local_start = origin.local_start;
    let local_end = to_local(end, obb);
    let direction = Vec3 {
        x: local_end.x - local_start.x,
        y: local_end.y - local_start.y,
        z: local_end.z - local_start.z,
    };
    let half = origin.half;
    let mut minimum = 0.0_f32;
    let mut maximum = 1.0_f32;
    for (origin, delta, extent) in [
        (local_start.x, direction.x, half.x),
        (local_start.y, direction.y, half.y),
        (local_start.z, direction.z, half.z),
    ] {

        if delta.abs() <= f32::EPSILON {

            if origin < -extent || origin > extent {
                return false;
            }
            continue;

        }
        let mut near = (-extent - origin) / delta;
        let mut far = (extent - origin) / delta;
        if near > far {
            std::mem::swap(&mut near, &mut far);
        }
        minimum = minimum.max(near);
        maximum = maximum.min(far);
        if minimum > maximum {
            return false;
        }

    }
    true

}

fn field_address(primitive: usize, offset: usize) -> Option<usize> {

    primitive.checked_add(offset)

}

fn to_local(point: Vec3, obb: VisibilityObb) -> Vec3 {

    let offset = Vec3 {
        x: point.x - obb.position.x,
        y: point.y - obb.position.y,
        z: point.z - obb.position.z,
    };
    Vec3 {
        x: offset.x * obb.rotation.data[0] + offset.y * obb.rotation.data[3] + offset.z * obb.rotation.data[6],
        y: offset.x * obb.rotation.data[1] + offset.y * obb.rotation.data[4] + offset.z * obb.rotation.data[7],
        z: offset.x * obb.rotation.data[2] + offset.y * obb.rotation.data[5] + offset.z * obb.rotation.data[8],
    }

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/visibility_geometry/inline_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/visibility_geometry/test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "../../../../tests/unit/games/universal/engine/visibility_geometry/ray_cache.rs"]
mod ray_tests;
