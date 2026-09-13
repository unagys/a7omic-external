use crate::shared::math::Vec3;

#[allow(dead_code)]
pub(crate) fn segment_hits_box(start: Vec3, end: Vec3, center: Vec3, size: Vec3) -> bool {
    let direction = Vec3 {
        x: end.x - start.x,
        y: end.y - start.y,
        z: end.z - start.z,
    };
    let minimum = Vec3 {
        x: center.x - size.x * 0.5,
        y: center.y - size.y * 0.5,
        z: center.z - size.z * 0.5,
    };
    let maximum = Vec3 {
        x: center.x + size.x * 0.5,
        y: center.y + size.y * 0.5,
        z: center.z + size.z * 0.5,
    };
    let mut near = 0.0_f32;
    let mut far = 1.0_f32;
    for (origin, delta, low, high) in [
        (start.x, direction.x, minimum.x, maximum.x),
        (start.y, direction.y, minimum.y, maximum.y),
        (start.z, direction.z, minimum.z, maximum.z),
    ] {
        if delta.abs() < f32::EPSILON {
            if origin < low || origin > high {
                return false;
            }
            continue;
        }
        let inverse = 1.0 / delta;
        let mut left = (low - origin) * inverse;
        let mut right = (high - origin) * inverse;
        if left > right {
            std::mem::swap(&mut left, &mut right);
        }
        near = near.max(left);
        far = far.min(right);
        if near > far {
            return false;
        }
    }
    true
}
