use super::{LuaCFrame, LuaVector3, Quaternion, lua_error};

fn rotation_x(angle: f32) -> [f32; 9] {

    let (sin, cos) = angle.sin_cos();

    [1.0, 0.0, 0.0, 0.0, cos, -sin, 0.0, sin, cos]

}

fn rotation_y(angle: f32) -> [f32; 9] {

    let (sin, cos) = angle.sin_cos();

    [cos, 0.0, sin, 0.0, 1.0, 0.0, -sin, 0.0, cos]

}

fn rotation_z(angle: f32) -> [f32; 9] {

    let (sin, cos) = angle.sin_cos();

    [cos, -sin, 0.0, sin, cos, 0.0, 0.0, 0.0, 1.0]

}

pub(super) fn angles_xyz(x: f32, y: f32, z: f32) -> LuaCFrame {

    LuaCFrame {
        rotation: multiply(multiply(rotation_x(x), rotation_y(y)), rotation_z(z)),
        ..LuaCFrame::default()
    }

}

pub(super) fn orientation_yxz(x: f32, y: f32, z: f32) -> LuaCFrame {

    LuaCFrame {
        rotation: multiply(multiply(rotation_y(y), rotation_x(x)), rotation_z(z)),
        ..LuaCFrame::default()
    }

}

pub(super) fn look_at(position: LuaVector3, target: LuaVector3) -> mlua::Result<LuaCFrame> {

    let direction = subtract(target, position);
    let Some(look) = unit(direction) else {
        return Err(lua_error("CFrame.lookAt points must be different"));
    };
    let mut up = LuaVector3 { x: 0.0, y: 1.0, z: 0.0 };
    if dot(look, up).abs() > 0.999 {
        up = LuaVector3 { x: 0.0, y: 0.0, z: 1.0 };
    }
    let right = unit(cross(look, up)).ok_or_else(|| lua_error("invalid CFrame.lookAt"))?;
    let up = cross(right, look);
    let back = scale(look, -1.0);

    Ok(LuaCFrame {
        position,
        rotation: [right.x, up.x, back.x, right.y, up.y, back.y, right.z, up.z, back.z],
    })

}

pub(super) fn transform(matrix: [f32; 9], value: LuaVector3) -> LuaVector3 {

    LuaVector3 {
        x: matrix[0] * value.x + matrix[1] * value.y + matrix[2] * value.z,
        y: matrix[3] * value.x + matrix[4] * value.y + matrix[5] * value.z,
        z: matrix[6] * value.x + matrix[7] * value.y + matrix[8] * value.z,
    }

}

pub(super) fn multiply(left: [f32; 9], right: [f32; 9]) -> [f32; 9] {

    let mut result = [0.0; 9];
    for row in 0..3 {
        for column in 0..3 {
            result[row * 3 + column] = left[row * 3] * right[column]
                + left[row * 3 + 1] * right[3 + column]
                + left[row * 3 + 2] * right[6 + column];
        }
    }

    result

}

pub(super) fn transpose(matrix: [f32; 9]) -> [f32; 9] {

    [
        matrix[0], matrix[3], matrix[6], matrix[1], matrix[4], matrix[7], matrix[2], matrix[5], matrix[8],
    ]

}

pub(super) fn add(left: LuaVector3, right: LuaVector3) -> LuaVector3 {

    LuaVector3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }

}

fn subtract(left: LuaVector3, right: LuaVector3) -> LuaVector3 {

    LuaVector3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }

}

pub(super) fn scale(value: LuaVector3, amount: f32) -> LuaVector3 {

    LuaVector3 {
        x: value.x * amount,
        y: value.y * amount,
        z: value.z * amount,
    }

}

fn dot(left: LuaVector3, right: LuaVector3) -> f32 {

    left.x * right.x + left.y * right.y + left.z * right.z

}

fn cross(left: LuaVector3, right: LuaVector3) -> LuaVector3 {

    LuaVector3 {
        x: left.y * right.z - left.z * right.y,
        y: left.z * right.x - left.x * right.z,
        z: left.x * right.y - left.y * right.x,
    }

}

fn unit(value: LuaVector3) -> Option<LuaVector3> {

    let magnitude = dot(value, value).sqrt();
    (magnitude > 0.0 && magnitude.is_finite()).then(|| scale(value, magnitude.recip()))

}

pub(super) fn lerp_vector(left: LuaVector3, right: LuaVector3, alpha: f32) -> LuaVector3 {

    add(left, scale(subtract(right, left), alpha))

}

pub(super) fn normalize_quaternion(value: Quaternion) -> Quaternion {

    let magnitude = (value.x * value.x + value.y * value.y + value.z * value.z + value.w * value.w).sqrt();
    if magnitude == 0.0 || !magnitude.is_finite() {
        return Quaternion { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
    }
    let inverse = magnitude.recip();

    Quaternion {
        x: value.x * inverse,
        y: value.y * inverse,
        z: value.z * inverse,
        w: value.w * inverse,
    }

}

pub(super) fn matrix_from_quaternion(value: Quaternion) -> [f32; 9] {

    let value = normalize_quaternion(value);
    let xx = value.x * value.x;
    let yy = value.y * value.y;
    let zz = value.z * value.z;
    let xy = value.x * value.y;
    let xz = value.x * value.z;
    let yz = value.y * value.z;
    let wx = value.w * value.x;
    let wy = value.w * value.y;
    let wz = value.w * value.z;

    [
        1.0 - 2.0 * (yy + zz),
        2.0 * (xy - wz),
        2.0 * (xz + wy),
        2.0 * (xy + wz),
        1.0 - 2.0 * (xx + zz),
        2.0 * (yz - wx),
        2.0 * (xz - wy),
        2.0 * (yz + wx),
        1.0 - 2.0 * (xx + yy),
    ]

}

pub(super) fn quaternion_from_matrix(matrix: [f32; 9]) -> Quaternion {

    let trace = matrix[0] + matrix[4] + matrix[8];
    let value = if trace > 0.0 {

        let scale = (trace + 1.0).sqrt() * 2.0;
        Quaternion {
            x: (matrix[7] - matrix[5]) / scale,
            y: (matrix[2] - matrix[6]) / scale,
            z: (matrix[3] - matrix[1]) / scale,
            w: scale * 0.25,
        }

    } else if matrix[0] > matrix[4] && matrix[0] > matrix[8] {

        let scale = (1.0 + matrix[0] - matrix[4] - matrix[8]).sqrt() * 2.0;
        Quaternion {
            x: scale * 0.25,
            y: (matrix[1] + matrix[3]) / scale,
            z: (matrix[2] + matrix[6]) / scale,
            w: (matrix[7] - matrix[5]) / scale,
        }

    } else if matrix[4] > matrix[8] {

        let scale = (1.0 + matrix[4] - matrix[0] - matrix[8]).sqrt() * 2.0;
        Quaternion {
            x: (matrix[1] + matrix[3]) / scale,
            y: scale * 0.25,
            z: (matrix[5] + matrix[7]) / scale,
            w: (matrix[2] - matrix[6]) / scale,
        }

    } else {

        let scale = (1.0 + matrix[8] - matrix[0] - matrix[4]).sqrt() * 2.0;
        Quaternion {
            x: (matrix[2] + matrix[6]) / scale,
            y: (matrix[5] + matrix[7]) / scale,
            z: scale * 0.25,
            w: (matrix[3] - matrix[1]) / scale,
        }

    };

    normalize_quaternion(value)

}

pub(super) fn slerp(left: Quaternion, mut right: Quaternion, alpha: f32) -> Quaternion {

    let left = normalize_quaternion(left);
    right = normalize_quaternion(right);
    let mut cosine = left.x * right.x + left.y * right.y + left.z * right.z + left.w * right.w;
    if cosine < 0.0 {

        cosine = -cosine;
        right = Quaternion { x: -right.x, y: -right.y, z: -right.z, w: -right.w };

    }
    if cosine > 0.9995 {
        return normalize_quaternion(Quaternion {
            x: left.x + (right.x - left.x) * alpha,
            y: left.y + (right.y - left.y) * alpha,
            z: left.z + (right.z - left.z) * alpha,
            w: left.w + (right.w - left.w) * alpha,
        });
    }
    let angle = cosine.clamp(-1.0, 1.0).acos();
    let sine = angle.sin();
    if sine.abs() <= f32::EPSILON {
        return left;
    }
    let left_weight = ((1.0 - alpha) * angle).sin() / sine;
    let right_weight = (alpha * angle).sin() / sine;

    normalize_quaternion(Quaternion {
        x: left.x * left_weight + right.x * right_weight,
        y: left.y * left_weight + right.y * right_weight,
        z: left.z * left_weight + right.z * right_weight,
        w: left.w * left_weight + right.w * right_weight,
    })

}

pub(super) fn euler_xyz(matrix: [f32; 9]) -> (f32, f32, f32) {

    let sine_y = matrix[2].clamp(-1.0, 1.0);
    let y = sine_y.asin();
    let cosine_y = y.cos();
    if cosine_y.abs() > 1.0e-6 {
        return ((-matrix[5]).atan2(matrix[8]), y, (-matrix[1]).atan2(matrix[0]));
    }
    let combined = matrix[3].atan2(matrix[4]);
    let x = if sine_y >= 0.0 { combined } else { -combined };

    (x, y, 0.0)

}

pub(super) fn euler_yxz(matrix: [f32; 9]) -> (f32, f32, f32) {

    let sine_x = (-matrix[5]).clamp(-1.0, 1.0);
    let x = sine_x.asin();
    let cosine_x = x.cos();
    if cosine_x.abs() > 1.0e-6 {
        return (x, matrix[2].atan2(matrix[8]), matrix[3].atan2(matrix[4]));
    }
    let y = if sine_x >= 0.0 {
        matrix[1].atan2(matrix[0])
    } else {
        (-matrix[1]).atan2(matrix[0])
    };

    (x, y, 0.0)

}
