use super::*;

const __ANCHORED: u32 = 2;
const __CAN_QUERY: u32 = 32;

#[derive(Clone, Copy, Debug)]
pub(super) struct VisibilityObb {
    pub(super) address: usize,
    pub(super) primitive: usize,
    pub(super) anchored: bool,
    pub(super) position: Vec3,
    pub(super) rotation: Mat3,
    pub(super) size: Vec3,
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

    #[cfg(test)]
    pub(super) fn fixture(
        address: usize,
        primitive: usize,
        anchored: bool,
        position: Vec3,
        rotation: Mat3,
        size: Vec3,
    ) -> Self {
        Self {
            address,
            primitive,
            anchored,
            position,
            rotation,
            size,
        }
    }
}

pub(super) fn instance_primitive(process: &TargetProcess, address: usize) -> Option<usize> {
    let address = address.checked_add(offsets::base_part::primitive())?;
    process
        .read::<usize>(address)
        .ok()
        .filter(|address| *address != 0)
}

pub(super) fn read_obb(
    process: &TargetProcess,
    address: usize,
    primitive: usize,
) -> Option<VisibilityObb> {
    let flags = process
        .read::<u32>(field_address(primitive, offsets::primitive::flags())?)
        .ok()?;
    if flags & __CAN_QUERY == 0 {
        return None;
    }
    Some(VisibilityObb {
        address,
        primitive,
        anchored: flags & __ANCHORED != 0,
        position: process
            .read(field_address(primitive, offsets::primitive::position())?)
            .ok()?,
        rotation: process
            .read(field_address(primitive, offsets::primitive::rotation())?)
            .ok()?,
        size: process
            .read(field_address(primitive, offsets::primitive::size())?)
            .ok()?,
    })
}

pub(super) fn segment_intersects_obb(start: Vec3, end: Vec3, obb: VisibilityObb) -> bool {
    let local_start = to_local(start, obb);
    let local_end = to_local(end, obb);
    let direction = Vec3 {
        x: local_end.x - local_start.x,
        y: local_end.y - local_start.y,
        z: local_end.z - local_start.z,
    };
    let half = Vec3 {
        x: obb.size.x.abs() * 0.5,
        y: obb.size.y.abs() * 0.5,
        z: obb.size.z.abs() * 0.5,
    };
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
        x: offset.x * obb.rotation.data[0]
            + offset.y * obb.rotation.data[3]
            + offset.z * obb.rotation.data[6],
        y: offset.x * obb.rotation.data[1]
            + offset.y * obb.rotation.data[4]
            + offset.z * obb.rotation.data[7],
        z: offset.x * obb.rotation.data[2]
            + offset.y * obb.rotation.data[5]
            + offset.z * obb.rotation.data[8],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_address_rejects_overflow() {
        assert_eq!(field_address(usize::MAX, 1), None);
    }
}
