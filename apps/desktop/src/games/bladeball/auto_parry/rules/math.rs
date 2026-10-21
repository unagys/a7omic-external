use super::*;

pub(crate) fn valid_ball_size(value: &Vec3) -> bool {

    valid_vec(*value)
        && (0.25..=20.0).contains(&value.x)
        && (0.25..=20.0).contains(&value.y)
        && (0.25..=20.0).contains(&value.z)

}

pub(crate) fn effective_ball_radius(size: Vec3) -> f32 {

    (max_component(size) * 0.5).clamp(0.5, max_ball_collision_radius)

}

pub(crate) fn valid_collider_size(value: &Vec3) -> bool {

    valid_vec(*value)
        && (0.25..=6.0).contains(&value.x)
        && (0.25..=6.0).contains(&value.y)
        && (0.25..=6.0).contains(&value.z)

}

pub(crate) fn half_diagonal(size: Vec3) -> f32 {

    length(scale(size, 0.5))

}

pub(crate) fn max_component(value: Vec3) -> f32 {

    value.x.max(value.y).max(value.z)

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

pub(crate) fn valid_vec(value: Vec3) -> bool {

    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()

}

pub(crate) fn lag_ball_motion(estimate: MotionEstimate, local_target: bool) -> bool {

    let recent_gap = estimate.span_ms >= lag_replication_min_ms
        && (lag_replication_min_ms..=lag_replication_max_ms).contains(&estimate.replication_interval_ms);
    let active_freeze = local_target
        && estimate.distinct_segments >= 2
        && estimate.incoming()
        && estimate.observation_age_ms >= lag_replication_min_ms;

    recent_gap || active_freeze

}

pub(crate) fn stale_observation_limit(estimate: MotionEstimate, local_target: bool) -> f32 {

    if local_target
        && estimate.distinct_segments >= 2
        && estimate.closing_high > 5.0
        && lag_ball_motion(estimate, local_target)
    {
        max_lag_stale_observation_ms
    } else {
        max_stale_observation_ms
    }

}

pub(crate) fn sub(left: Vec3, right: Vec3) -> Vec3 {

    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }

}

pub(crate) fn add(left: Vec3, right: Vec3) -> Vec3 {

    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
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

pub(crate) fn closing(relative: Vec3, velocity: Vec3) -> f32 {

    -dot(normalized(relative), velocity)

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
