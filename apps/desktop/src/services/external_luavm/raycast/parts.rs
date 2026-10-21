use super::{Instance, LuaInstance, LuaVector3, Mat3, Vec3, __can_collide, __can_query, lua_error, offsets};

#[derive(Clone, Copy, Debug)]
pub(super) struct RayPart {
    pub(super) position: Vec3,
    pub(super) rotation: Mat3,
    pub(super) size: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RayHit {
    pub(super) t: f32,
    pub(super) position: Vec3,
    pub(super) normal: Vec3,
}

pub(super) fn read_part(
    workspace: &LuaInstance,
    address: usize,
    class: &str,
    respect_can_collide: bool,
) -> mlua::Result<Option<RayPart>> {

    let process = workspace.host.target.process.as_ref();
    let instance = Instance::new(process, address);
    let Some(primitive) = instance.primitive().map_err(lua_error)? else {
        return Ok(None);
    };
    let field = |offset: usize| {
        primitive
            .checked_add(offset)
            .ok_or_else(|| lua_error("external address overflow"))
    };
    let flags = crate::process::read_value::<u32>(process, field(offsets::primitive::flags())?).map_err(lua_error)?;
    if flags & __can_query == 0 || (respect_can_collide && flags & __can_collide == 0) {
        return Ok(None);
    }
    let position =
        crate::process::read_value::<Vec3>(process, field(offsets::primitive::position())?).map_err(lua_error)?;
    let rotation =
        crate::process::read_value::<Mat3>(process, field(offsets::primitive::rotation())?).map_err(lua_error)?;
    let size = crate::process::read_value::<Vec3>(process, field(offsets::primitive::size())?).map_err(lua_error)?;
    if !valid_geometry(position, rotation, size) {
        return Err(lua_error("external Raycast found invalid BasePart geometry"));
    }
    if instance.primitive().map_err(lua_error)? != Some(primitive) || instance.class().map_err(lua_error)? != class {
        return Err(lua_error("external Raycast BasePart changed during the read"));
    }

    Ok(Some(RayPart { position, rotation, size }))

}

pub(super) fn valid_vector(value: LuaVector3, label: &str) -> mlua::Result<Vec3> {

    let value: Vec3 = value.into();
    if ![value.x, value.y, value.z]
        .into_iter()
        .all(|component| component.is_finite() && component.abs() <= 10_000_000.0)
    {
        return Err(lua_error(format!(
            "{label} components must be finite and within 10000000",
        )));
    }

    Ok(value)

}

fn valid_geometry(position: Vec3, rotation: Mat3, size: Vec3) -> bool {

    [position.x, position.y, position.z, size.x, size.y, size.z]
        .into_iter()
        .all(|value| value.is_finite())
        && rotation.data.into_iter().all(f32::is_finite)
        && [size.x, size.y, size.z].into_iter().all(|value| value > 0.0 && value <= 1_000_000.0)
        && rotation_is_orthonormal(rotation)

}

fn rotation_is_orthonormal(rotation: Mat3) -> bool {

    let columns = [
        [rotation.data[0], rotation.data[3], rotation.data[6]],
        [rotation.data[1], rotation.data[4], rotation.data[7]],
        [rotation.data[2], rotation.data[5], rotation.data[8]],
    ];
    columns.iter().all(|column| (dot(*column, *column) - 1.0).abs() <= 0.02)
        && dot(columns[0], columns[1]).abs() <= 0.02
        && dot(columns[0], columns[2]).abs() <= 0.02
        && dot(columns[1], columns[2]).abs() <= 0.02

}

pub(super) fn intersect_obb(origin: Vec3, direction: Vec3, part: RayPart) -> Option<RayHit> {

    let local_origin = to_local(origin, part);
    let local_direction = rotate_to_local(direction, part.rotation);
    let half = Vec3 {
        x: part.size.x * 0.5,
        y: part.size.y * 0.5,
        z: part.size.z * 0.5,
    };
    let mut near = f32::NEG_INFINITY;
    let mut far = f32::INFINITY;
    let mut near_normal = Vec3::default();
    let mut far_normal = Vec3::default();
    for (axis, start, delta, extent) in [
        (0_usize, local_origin.x, local_direction.x, half.x),
        (1_usize, local_origin.y, local_direction.y, half.y),
        (2_usize, local_origin.z, local_direction.z, half.z),
    ] {

        if delta.abs() <= f32::EPSILON {

            if start < -extent || start > extent {
                return None;
            }
            continue;

        }
        let mut entry = (-extent - start) / delta;
        let mut exit = (extent - start) / delta;
        let mut entry_normal = axis_vector(axis, -1.0);
        let mut exit_normal = axis_vector(axis, 1.0);
        if entry > exit {

            std::mem::swap(&mut entry, &mut exit);
            std::mem::swap(&mut entry_normal, &mut exit_normal);

        }
        if entry > near {

            near = entry;
            near_normal = entry_normal;

        }
        if exit < far {

            far = exit;
            far_normal = exit_normal;

        }
        if near > far {
            return None;
        }

    }
    if far < 0.0 || near > 1.0 {
        return None;
    }
    let (t, local_normal) = if near >= 0.0 {
        (near, near_normal)
    } else {
        (far, far_normal)
    };
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    let normal = normalize(rotate_to_world(local_normal, part.rotation))?;

    Some(RayHit { t, position: add(origin, scale(direction, t)), normal })

}

fn to_local(value: Vec3, part: RayPart) -> Vec3 {

    rotate_to_local(subtract(value, part.position), part.rotation)

}

fn rotate_to_local(value: Vec3, rotation: Mat3) -> Vec3 {

    Vec3 {
        x: value.x * rotation.data[0] + value.y * rotation.data[3] + value.z * rotation.data[6],
        y: value.x * rotation.data[1] + value.y * rotation.data[4] + value.z * rotation.data[7],
        z: value.x * rotation.data[2] + value.y * rotation.data[5] + value.z * rotation.data[8],
    }

}

fn rotate_to_world(value: Vec3, rotation: Mat3) -> Vec3 {

    Vec3 {
        x: value.x * rotation.data[0] + value.y * rotation.data[1] + value.z * rotation.data[2],
        y: value.x * rotation.data[3] + value.y * rotation.data[4] + value.z * rotation.data[5],
        z: value.x * rotation.data[6] + value.y * rotation.data[7] + value.z * rotation.data[8],
    }

}

fn axis_vector(axis: usize, sign: f32) -> Vec3 {

    match axis {

        0 => Vec3 { x: sign, ..Default::default() },
        1 => Vec3 { y: sign, ..Default::default() },
        _ => Vec3 { z: sign, ..Default::default() },

    }

}

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {

    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]

}

pub(super) fn magnitude(value: Vec3) -> f32 {

    (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()

}

fn normalize(value: Vec3) -> Option<Vec3> {

    let length = magnitude(value);
    (length > f32::EPSILON && length.is_finite()).then(|| scale(value, length.recip()))

}

fn add(left: Vec3, right: Vec3) -> Vec3 {

    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }

}

fn subtract(left: Vec3, right: Vec3) -> Vec3 {

    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }

}

fn scale(value: Vec3, amount: f32) -> Vec3 {

    Vec3 {
        x: value.x * amount,
        y: value.y * amount,
        z: value.z * amount,
    }

}
