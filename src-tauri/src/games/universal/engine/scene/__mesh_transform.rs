use super::*;

pub(super) fn subtract(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

pub(super) fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

pub(super) fn normalize(value: [f32; 3]) -> [f32; 3] {
    let length = (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt();

    if length <= 0.0001 {
        [0.0, 1.0, 0.0]
    } else {
        [value[0] / length, value[1] / length, value[2] / length]
    }
}

pub(super) fn midpoint(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: (left.x + right.x) * 0.5,
        y: (left.y + right.y) * 0.5,
        z: (left.z + right.z) * 0.5,
    }
}

pub(super) fn transform(position: Vec3, rotation: Mat3) -> Mat4 {
    Mat4 {
        data: [
            rotation.data[0],
            rotation.data[1],
            rotation.data[2],
            position.x,
            rotation.data[3],
            rotation.data[4],
            rotation.data[5],
            position.y,
            rotation.data[6],
            rotation.data[7],
            rotation.data[8],
            position.z,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    }
}

pub(super) fn multiply(left: Mat4, right: Mat4) -> Mat4 {
    let mut data = [0.0; 16];
    for row in 0..4 {
        for column in 0..4 {
            data[row * 4 + column] = (0..4)
                .map(|index| left.data[row * 4 + index] * right.data[index * 4 + column])
                .sum();
        }
    }
    Mat4 { data }
}

pub(super) fn inverse_affine(matrix: Mat4) -> Option<Mat4> {
    let a = matrix.data;
    let determinant = a[0] * (a[5] * a[10] - a[6] * a[9]) - a[1] * (a[4] * a[10] - a[6] * a[8])
        + a[2] * (a[4] * a[9] - a[5] * a[8]);
    if !determinant.is_finite() || determinant.abs() < 0.000001 {
        return None;
    }
    let inverse = 1.0 / determinant;
    let linear = [
        (a[5] * a[10] - a[6] * a[9]) * inverse,
        (a[2] * a[9] - a[1] * a[10]) * inverse,
        (a[1] * a[6] - a[2] * a[5]) * inverse,
        (a[6] * a[8] - a[4] * a[10]) * inverse,
        (a[0] * a[10] - a[2] * a[8]) * inverse,
        (a[2] * a[4] - a[0] * a[6]) * inverse,
        (a[4] * a[9] - a[5] * a[8]) * inverse,
        (a[1] * a[8] - a[0] * a[9]) * inverse,
        (a[0] * a[5] - a[1] * a[4]) * inverse,
    ];
    let translation = [a[3], a[7], a[11]];
    Some(Mat4 {
        data: [
            linear[0],
            linear[1],
            linear[2],
            -linear[0] * translation[0] - linear[1] * translation[1] - linear[2] * translation[2],
            linear[3],
            linear[4],
            linear[5],
            -linear[3] * translation[0] - linear[4] * translation[1] - linear[5] * translation[2],
            linear[6],
            linear[7],
            linear[8],
            -linear[6] * translation[0] - linear[7] * translation[1] - linear[8] * translation[2],
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    })
}

pub(super) fn valid_transform(position: Vec3, rotation: Mat3, size: Vec3) -> bool {
    if [position.x, position.y, position.z, size.x, size.y, size.z]
        .into_iter()
        .any(|value| !value.is_finite())
        || rotation.data.iter().any(|value| !value.is_finite())
        || [size.x, size.y, size.z]
            .into_iter()
            .any(|value| !(0.0001..=10_000.0).contains(&value.abs()))
    {
        return false;
    }
    let axes = [
        [rotation.data[0], rotation.data[3], rotation.data[6]],
        [rotation.data[1], rotation.data[4], rotation.data[7]],
        [rotation.data[2], rotation.data[5], rotation.data[8]],
    ];
    let length =
        |axis: [f32; 3]| (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let dot = |left: [f32; 3], right: [f32; 3]| {
        left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
    };
    let cross = [
        axes[1][1] * axes[2][2] - axes[1][2] * axes[2][1],
        axes[1][2] * axes[2][0] - axes[1][0] * axes[2][2],
        axes[1][0] * axes[2][1] - axes[1][1] * axes[2][0],
    ];
    axes.iter()
        .all(|axis| (0.85..=1.15).contains(&length(*axis)))
        && dot(axes[0], axes[1]).abs() < 0.15
        && dot(axes[0], axes[2]).abs() < 0.15
        && dot(axes[1], axes[2]).abs() < 0.15
        && (0.75..=1.25).contains(&dot(axes[0], cross).abs())
}

pub(super) fn mesh_model(
    position: Vec3,
    rotation: Mat3,
    size: Vec3,
    fit: MeshFit,
    center: [f32; 3],
    extent: [f32; 3],
) -> Mat4 {
    let scale = match fit {
        MeshFit::Bounds => [
            size.x.abs() / extent[0],
            size.y.abs() / extent[1],
            size.z.abs() / extent[2],
        ],
        MeshFit::Authored(scale) => [scale.x, scale.y, scale.z],
    };
    let center = match fit {
        MeshFit::Bounds => center,
        MeshFit::Authored(_) => [0.0; 3],
    };
    let translation = [
        position.x
            - rotation.data[0] * scale[0] * center[0]
            - rotation.data[1] * scale[1] * center[1]
            - rotation.data[2] * scale[2] * center[2],
        position.y
            - rotation.data[3] * scale[0] * center[0]
            - rotation.data[4] * scale[1] * center[1]
            - rotation.data[5] * scale[2] * center[2],
        position.z
            - rotation.data[6] * scale[0] * center[0]
            - rotation.data[7] * scale[1] * center[1]
            - rotation.data[8] * scale[2] * center[2],
    ];
    Mat4 {
        data: [
            rotation.data[0] * scale[0],
            rotation.data[1] * scale[1],
            rotation.data[2] * scale[2],
            translation[0],
            rotation.data[3] * scale[0],
            rotation.data[4] * scale[1],
            rotation.data[5] * scale[2],
            translation[1],
            rotation.data[6] * scale[0],
            rotation.data[7] * scale[1],
            rotation.data[8] * scale[2],
            translation[2],
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    }
}

pub(super) fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}
