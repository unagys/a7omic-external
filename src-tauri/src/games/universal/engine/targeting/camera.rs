use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::games::universal::engine) struct Quaternion {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

pub(in crate::games::universal::engine) fn aim_camera(
    camera: CameraAccess<'_>,
    target: Vec3,
    smoothness: f32,
    elapsed: Duration,
) -> Result<(), String> {
    if camera.address == 0 {
        return Err("current camera is unavailable".to_string());
    }
    let position: Vec3 = camera
        .process
        .read(camera.address + offsets::camera::POSITION)
        .map_err(string_error)?;
    let current: Mat3 = camera
        .process
        .read(camera.address + offsets::camera::ROTATION)
        .map_err(string_error)?;
    let desired = look_at_rotation(position, target)
        .ok_or_else(|| "camera target direction is invalid".to_string())?;
    let current = quaternion_from_matrix(current)
        .ok_or_else(|| "current camera rotation is invalid".to_string())?;
    let desired = quaternion_from_matrix(desired)
        .ok_or_else(|| "target camera rotation is invalid".to_string())?;
    let smoothness = smoothness.clamp(0.0, 0.99);
    let raw_blend = (1.0 - smoothness).powi(4);
    let nominal_blend = if smoothness > 0.0 {
        raw_blend.max(0.01)
    } else {
        raw_blend
    };
    let blend = time_normalized_factor(nominal_blend, elapsed);
    let rotation = matrix_from_quaternion(slerp(current, desired, blend));
    camera
        .process
        .write(camera.address + offsets::camera::ROTATION, &rotation)
        .map_err(string_error)
}

pub(in crate::games::universal::engine) fn time_normalized_factor(
    nominal_factor: f32,
    elapsed: Duration,
) -> f32 {
    let nominal_factor = nominal_factor.clamp(0.0, 1.0);
    if nominal_factor <= f32::EPSILON || nominal_factor >= 1.0 {
        return nominal_factor;
    }
    let frames = (elapsed.as_secs_f32() / 0.004).clamp(0.0625, 12.5);
    1.0 - (1.0 - nominal_factor).powf(frames)
}

pub(in crate::games::universal::engine) fn look_at_rotation(
    position: Vec3,
    target: Vec3,
) -> Option<Mat3> {
    let forward = normalize(Vec3 {
        x: target.x - position.x,
        y: target.y - position.y,
        z: target.z - position.z,
    })?;
    let right = normalize(Vec3 {
        x: -forward.z,
        y: 0.0,
        z: forward.x,
    })?;
    let up = Vec3 {
        x: right.y * forward.z - right.z * forward.y,
        y: right.z * forward.x - right.x * forward.z,
        z: right.x * forward.y - right.y * forward.x,
    };
    Some(Mat3 {
        data: [
            right.x, up.x, -forward.x, right.y, up.y, -forward.y, right.z, up.z, -forward.z,
        ],
    })
}

pub(in crate::games::universal::engine) fn normalize(value: Vec3) -> Option<Vec3> {
    let length = (value.x * value.x + value.y * value.y + value.z * value.z).sqrt();
    if !length.is_finite() || length <= f32::EPSILON {
        return None;
    }
    Some(Vec3 {
        x: value.x / length,
        y: value.y / length,
        z: value.z / length,
    })
}

pub(in crate::games::universal::engine) fn quaternion_from_matrix(
    matrix: Mat3,
) -> Option<Quaternion> {
    if !matrix.data.iter().all(|value| value.is_finite()) {
        return None;
    }
    let trace = matrix.data[0] + matrix.data[4] + matrix.data[8];
    let quaternion = if trace > 0.0 {
        let scale = (trace + 1.0).sqrt() * 2.0;
        Quaternion {
            w: scale * 0.25,
            x: (matrix.data[7] - matrix.data[5]) / scale,
            y: (matrix.data[2] - matrix.data[6]) / scale,
            z: (matrix.data[3] - matrix.data[1]) / scale,
        }
    } else if matrix.data[0] > matrix.data[4] && matrix.data[0] > matrix.data[8] {
        let scale = (1.0 + matrix.data[0] - matrix.data[4] - matrix.data[8]).sqrt() * 2.0;
        Quaternion {
            w: (matrix.data[7] - matrix.data[5]) / scale,
            x: scale * 0.25,
            y: (matrix.data[1] + matrix.data[3]) / scale,
            z: (matrix.data[2] + matrix.data[6]) / scale,
        }
    } else if matrix.data[4] > matrix.data[8] {
        let scale = (1.0 + matrix.data[4] - matrix.data[0] - matrix.data[8]).sqrt() * 2.0;
        Quaternion {
            w: (matrix.data[2] - matrix.data[6]) / scale,
            x: (matrix.data[1] + matrix.data[3]) / scale,
            y: scale * 0.25,
            z: (matrix.data[5] + matrix.data[7]) / scale,
        }
    } else {
        let scale = (1.0 + matrix.data[8] - matrix.data[0] - matrix.data[4]).sqrt() * 2.0;
        Quaternion {
            w: (matrix.data[3] - matrix.data[1]) / scale,
            x: (matrix.data[2] + matrix.data[6]) / scale,
            y: (matrix.data[5] + matrix.data[7]) / scale,
            z: scale * 0.25,
        }
    };
    normalize_quaternion(quaternion)
}

pub(in crate::games::universal::engine) fn matrix_from_quaternion(quaternion: Quaternion) -> Mat3 {
    let x2 = quaternion.x + quaternion.x;
    let y2 = quaternion.y + quaternion.y;
    let z2 = quaternion.z + quaternion.z;
    let xx = quaternion.x * x2;
    let xy = quaternion.x * y2;
    let xz = quaternion.x * z2;
    let yy = quaternion.y * y2;
    let yz = quaternion.y * z2;
    let zz = quaternion.z * z2;
    let wx = quaternion.w * x2;
    let wy = quaternion.w * y2;
    let wz = quaternion.w * z2;
    Mat3 {
        data: [
            1.0 - (yy + zz),
            xy - wz,
            xz + wy,
            xy + wz,
            1.0 - (xx + zz),
            yz - wx,
            xz - wy,
            yz + wx,
            1.0 - (xx + yy),
        ],
    }
}

pub(in crate::games::universal::engine) fn normalize_quaternion(
    value: Quaternion,
) -> Option<Quaternion> {
    let length =
        (value.x * value.x + value.y * value.y + value.z * value.z + value.w * value.w).sqrt();
    if !length.is_finite() || length <= f32::EPSILON {
        return None;
    }
    Some(Quaternion {
        x: value.x / length,
        y: value.y / length,
        z: value.z / length,
        w: value.w / length,
    })
}

pub(in crate::games::universal::engine) fn slerp(
    left: Quaternion,
    mut right: Quaternion,
    amount: f32,
) -> Quaternion {
    let mut dot = left.x * right.x + left.y * right.y + left.z * right.z + left.w * right.w;
    if dot < 0.0 {
        dot = -dot;
        right = Quaternion {
            x: -right.x,
            y: -right.y,
            z: -right.z,
            w: -right.w,
        };
    }
    if dot > 0.9995 {
        return normalize_quaternion(Quaternion {
            x: left.x + (right.x - left.x) * amount,
            y: left.y + (right.y - left.y) * amount,
            z: left.z + (right.z - left.z) * amount,
            w: left.w + (right.w - left.w) * amount,
        })
        .unwrap_or(left);
    }
    let theta = dot.clamp(-1.0, 1.0).acos();
    let sine = theta.sin();
    let left_weight = ((1.0 - amount) * theta).sin() / sine;
    let right_weight = (amount * theta).sin() / sine;
    Quaternion {
        x: left.x * left_weight + right.x * right_weight,
        y: left.y * left_weight + right.y * right_weight,
        z: left.z * left_weight + right.z * right_weight,
        w: left.w * left_weight + right.w * right_weight,
    }
}

pub(in crate::games::universal::engine) fn hitchance_roll(sequence: u64, target: usize) -> u8 {
    let mixed = sequence
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(target as u64)
        ^ (sequence >> 7);
    (mixed % 100 + 1) as u8
}

pub(in crate::games::universal::engine) fn screen_center(bounds: WindowBounds) -> Vec2 {
    Vec2 {
        x: bounds.width as f32 * 0.5,
        y: bounds.height as f32 * 0.5,
    }
}

pub(in crate::games::universal::engine) fn screen_distance(left: Vec2, right: Vec2) -> f32 {
    let x = left.x - right.x;
    let y = left.y - right.y;
    (x * x + y * y).sqrt()
}

pub(in crate::games::universal::engine) fn count_esp_players(
    players: &[PlayerData],
    settings: &UniversalEspSettings,
) -> usize {
    if !settings.enabled {
        return 0;
    }
    players
        .iter()
        .filter(|player| {
            player.health > 0.0
                && (!settings.team_check || !player.teammate)
                && (settings.render_bots || !player.bot)
                && player.distance <= settings.max_distance
        })
        .count()
}
