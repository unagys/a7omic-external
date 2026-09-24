#[derive(Clone, Copy)]
pub(crate) struct CurveResult {
    pub(crate) time: Option<f32>,
    pub(crate) miss: f32,
}

pub(crate) fn curved_toi(estimate: MotionEstimate, geometry: CollisionGeometry) -> CurveResult {
    let mut previous = estimate.relative;
    let mut miss = geometry.distance_outside(previous);
    let mut time = __CURVE_STEP;
    while time <= __CURVE_HORIZON + f32::EPSILON {
        let next = add(
            add(estimate.relative, scale(estimate.paced_velocity, time)),
            scale(estimate.lateral_acceleration, 0.5 * time * time),
        );
        if let Some(within_step) = geometry.segment_toi(previous, next, __CURVE_STEP) {
            return CurveResult {
                time: Some((time - __CURVE_STEP + within_step).max(0.0)),
                miss: 0.0,
            };
        }
        miss = miss.min(geometry.distance_outside(next));
        previous = next;
        time += __CURVE_STEP;
    }
    CurveResult { time: None, miss }
}

pub(crate) fn sampled_miss(
    relative: Vec3,
    velocity: Vec3,
    acceleration: Vec3,
    geometry: CollisionGeometry,
) -> f32 {
    let mut miss = geometry.distance_outside(relative);
    let mut time = __CURVE_STEP;
    while time <= __CURVE_HORIZON + f32::EPSILON {
        let position = add(
            add(relative, scale(velocity, time)),
            scale(acceleration, 0.5 * time * time),
        );
        miss = miss.min(geometry.distance_outside(position));
        time += __CURVE_STEP;
    }
    miss
}

pub(crate) fn acceleration_adjusted_toi(toi: f32, speed: f32, acceleration: f32) -> f32 {
    if acceleration <= f32::EPSILON || speed <= f32::EPSILON {
        return toi;
    }
    let travel = speed * toi;
    let accelerated_distance = accelerated_travel(speed, acceleration, __ACCELERATION_FORECAST);
    if travel <= accelerated_distance {
        let discriminant = speed * speed + 2.0 * acceleration * travel;
        if discriminant <= 0.0 {
            toi
        } else {
            ((discriminant.sqrt() - speed) / acceleration).clamp(0.0, toi)
        }
    } else {
        let terminal_speed = speed + acceleration * __ACCELERATION_FORECAST;
        (__ACCELERATION_FORECAST + (travel - accelerated_distance) / terminal_speed.max(speed))
            .clamp(0.0, toi)
    }
}

pub(crate) fn accelerated_travel(speed: f32, acceleration: f32, duration: f32) -> f32 {
    let accelerated_time = duration.clamp(0.0, __ACCELERATION_FORECAST);
    let accelerated_distance = speed * accelerated_time
        + 0.5 * acceleration.max(0.0) * accelerated_time * accelerated_time;
    let remaining_time = (duration - accelerated_time).max(0.0);
    accelerated_distance + (speed + acceleration.max(0.0) * accelerated_time) * remaining_time
}

pub(crate) fn sphere_toi(relative: Vec3, velocity: Vec3, radius: f32, horizon: f32) -> Option<f32> {
    let c = dot(relative, relative) - radius * radius;
    if c <= 0.0 {
        return Some(0.0);
    }
    let a = dot(velocity, velocity);
    if a <= 0.001 {
        return None;
    }
    let b = 2.0 * dot(relative, velocity);
    if b >= 0.0 {
        return None;
    }
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return None;
    }
    let time = (-b - discriminant.sqrt()) / (2.0 * a);
    (time >= 0.0 && time <= horizon).then_some(time)
}

pub(crate) fn slab_toi(relative: Vec3, velocity: Vec3, half: Vec3, horizon: f32) -> Option<f32> {
    let origins = [relative.x, relative.y, relative.z];
    let velocities = [velocity.x, velocity.y, velocity.z];
    let extents = [half.x, half.y, half.z];
    let mut enter: f32 = 0.0;
    let mut exit = horizon;
    for index in 0..3 {
        if velocities[index].abs() <= 0.0001 {
            if origins[index].abs() > extents[index] {
                return None;
            }
            continue;
        }
        let first = (-extents[index] - origins[index]) / velocities[index];
        let second = (extents[index] - origins[index]) / velocities[index];
        enter = enter.max(first.min(second));
        exit = exit.min(first.max(second));
        if exit < enter {
            return None;
        }
    }
    (exit >= 0.0 && enter <= horizon).then_some(enter.max(0.0))
}

pub(crate) fn to_local(value: Vec3, axes: [Vec3; 3]) -> Vec3 {
    Vec3 {
        x: dot(value, axes[0]),
        y: dot(value, axes[1]),
        z: dot(value, axes[2]),
    }
}

pub(crate) fn closing(relative: Vec3, velocity: Vec3) -> f32 {
    -dot(normalized(relative), velocity)
}

pub(crate) fn median(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[middle - 1] + values[middle]) * 0.5
    } else {
        values[middle]
    }
}

pub(crate) fn valid_size(value: Vec3) -> bool {
    valid_vec(value)
        && (0.25..=20.0).contains(&value.x)
        && (0.25..=20.0).contains(&value.y)
        && (0.25..=20.0).contains(&value.z)
}

pub(crate) fn valid_vec(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

pub(crate) fn add(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }
}

pub(crate) fn sub(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

pub(crate) fn scale(value: Vec3, amount: f32) -> Vec3 {
    Vec3 {
        x: value.x * amount,
        y: value.y * amount,
        z: value.z * amount,
    }
}

pub(crate) fn dot(left: Vec3, right: Vec3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

pub(crate) fn cross(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.y * right.z - left.z * right.y,
        y: left.z * right.x - left.x * right.z,
        z: left.x * right.y - left.y * right.x,
    }
}

pub(crate) fn length(value: Vec3) -> f32 {
    dot(value, value).sqrt()
}

pub(crate) fn normalized(value: Vec3) -> Vec3 {
    let magnitude = length(value);
    if magnitude <= f32::EPSILON {
        Vec3::default()
    } else {
        scale(value, 1.0 / magnitude)
    }
}
use super::*;
