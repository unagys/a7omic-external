use super::*;

pub(in super::super) fn smooth_scalar(
    error: f32,
    elapsed: Duration,
    method: UniversalSmoothingMethod,
    response_ms: f32,
    max_rate_degrees_per_second: f32,
) -> f32 {
    if !error.is_finite() || !response_ms.is_finite() || !max_rate_degrees_per_second.is_finite() {
        return 0.0;
    }
    let seconds = elapsed.as_secs_f32().clamp(0.0, 0.05);
    match method {
        UniversalSmoothingMethod::Snap => error,
        UniversalSmoothingMethod::Exponential => {
            let tau = (response_ms / 1_000.0).max(0.001);
            error * (1.0 - (-seconds / tau).exp())
        }
        UniversalSmoothingMethod::ConstantRate => {
            error.signum()
                * error
                    .abs()
                    .min(max_rate_degrees_per_second.max(0.0) * seconds)
        }
        UniversalSmoothingMethod::CriticalSpring => {
            let omega = 2.0 / (response_ms / 1_000.0).max(0.001);
            error * (1.0 - (1.0 + omega * seconds) * (-omega * seconds).exp())
        }
    }
}

pub(in super::super) fn critical_spring_step(
    error: f32,
    velocity: &mut f32,
    interval: Duration,
    response_ms: f32,
) -> f32 {
    if !error.is_finite() || !velocity.is_finite() || !response_ms.is_finite() {
        *velocity = 0.0;
        return 0.0;
    }
    let seconds = interval.as_secs_f32().clamp(0.0, 0.05);
    if seconds <= f32::EPSILON || error.abs() <= f32::EPSILON {
        return 0.0;
    }
    let omega = 2.0 / (response_ms / 1_000.0).max(0.001);
    let decay = (-omega * seconds).exp();
    let coefficient = *velocity + omega * error;
    let mut next_error = (error + coefficient * seconds) * decay;
    let mut next_velocity = (*velocity - omega * coefficient * seconds) * decay;
    if !next_error.is_finite()
        || !next_velocity.is_finite()
        || next_error.signum() != error.signum()
    {
        next_error = 0.0;
        next_velocity = 0.0;
    }
    *velocity = next_velocity;
    error - next_error
}

pub(in super::super) fn root_position(player: &PlayerData) -> Option<Vec3> {
    player
        .parts
        .get("HumanoidRootPart")
        .copied()
        .or(player.position)
}

pub(in super::super) fn recent_vertical_displacement(history: &MotionHistory) -> f32 {
    let Some(last) = history.samples.back() else {
        return 0.0;
    };
    let cutoff = last.timestamp.saturating_sub(Duration::from_millis(100));
    let (minimum, maximum) = history
        .samples
        .iter()
        .filter(|sample| sample.timestamp >= cutoff)
        .map(|sample| sample.position.y)
        .filter(|value| value.is_finite())
        .fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(minimum, maximum), value| (minimum.min(value), maximum.max(value)),
        );
    if minimum.is_finite() && maximum.is_finite() {
        maximum - minimum
    } else {
        0.0
    }
}

pub(in super::super) fn finite_vec2(value: Vec2) -> bool {
    value.x.is_finite() && value.y.is_finite()
}

pub(in super::super) fn finite_vec3(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

pub(crate) fn has_precise_parts(players: &[PlayerData]) -> bool {
    players.iter().any(|player| {
        player.parts.keys().any(|name| {
            player.part_sizes.get(name).is_some_and(|size| {
                finite_vec3(*size) && size.x > 0.0 && size.y > 0.0 && size.z > 0.0
            }) && player
                .part_rotations
                .get(name)
                .is_some_and(|rotation| valid_rotation(*rotation))
        })
    })
}

pub(in super::super) fn valid_rotation(rotation: Mat3) -> bool {
    if !rotation.data.iter().all(|value| value.is_finite()) {
        return false;
    }
    let axes = [
        Vec3 {
            x: rotation.data[0],
            y: rotation.data[3],
            z: rotation.data[6],
        },
        Vec3 {
            x: rotation.data[1],
            y: rotation.data[4],
            z: rotation.data[7],
        },
        Vec3 {
            x: rotation.data[2],
            y: rotation.data[5],
            z: rotation.data[8],
        },
    ];
    axes.iter()
        .all(|axis| (0.85..=1.15).contains(&vec3_length(*axis)))
        && dot_vec3(axes[0], axes[1]).abs() <= 0.15
        && dot_vec3(axes[0], axes[2]).abs() <= 0.15
        && dot_vec3(axes[1], axes[2]).abs() <= 0.15
}

pub(in super::super) fn rotate_offset(rotation: Option<Mat3>, offset: Vec3) -> Vec3 {
    let Some(rotation) = rotation else {
        return offset;
    };
    Vec3 {
        x: rotation.data[0] * offset.x + rotation.data[1] * offset.y + rotation.data[2] * offset.z,
        y: rotation.data[3] * offset.x + rotation.data[4] * offset.y + rotation.data[5] * offset.z,
        z: rotation.data[6] * offset.x + rotation.data[7] * offset.y + rotation.data[8] * offset.z,
    }
}

pub(in super::super) fn add_vec3(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }
}

pub(in super::super) fn sub_vec3(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

pub(in super::super) fn scale_vec3(value: Vec3, scale: f32) -> Vec3 {
    Vec3 {
        x: value.x * scale,
        y: value.y * scale,
        z: value.z * scale,
    }
}

pub(in super::super) fn dot_vec3(left: Vec3, right: Vec3) -> f32 {
    left.x * right.x + left.y * right.y + left.z * right.z
}

pub(in super::super) fn vec3_length(value: Vec3) -> f32 {
    dot_vec3(value, value).sqrt()
}

pub(in super::super) fn normalize_vec3(value: Vec3) -> Option<Vec3> {
    let length = vec3_length(value);
    (length.is_finite() && length > f32::EPSILON).then(|| scale_vec3(value, length.recip()))
}

pub(in super::super) fn duration_ms(value: Duration) -> f32 {
    value.as_secs_f32() * 1_000.0
}

pub(in super::super) fn duration_abs_diff(left: Duration, right: Duration) -> Duration {
    left.abs_diff(right)
}
