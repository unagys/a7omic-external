use super::*;

const __model_scan_timeout: Duration = Duration::from_secs(2);
const __model_node_limit: usize = 16_384;
const __model_part_limit: usize = 8_192;
const __model_depth_limit: u16 = 128;

#[derive(Clone, Copy)]
struct ModelPart {
    address: usize,
    position: Vec3,
    rotation: Mat3,
    size: Vec3,
}

pub(super) fn model_extents(model: &LuaInstance) -> mlua::Result<LuaVector3> {
    model.host.check()?;
    let process = model.host.target.process.as_ref();
    let sdk = Instance::new(process, model.address);
    if sdk.class().map_err(lua_error)? != "Model" {
        return Err(lua_error("GetExtentsSize is only available on Model"));
    }
    let primary_address = sdk
        .primary_part()
        .map_err(lua_error)?
        .map(|part| part.address);
    let deadline = Instant::now() + model.host.guard.bound(__model_scan_timeout)?;
    let mut queue = VecDeque::from([(model.address, 0_u16)]);
    let mut seen = HashSet::new();
    let mut parts = Vec::new();

    while let Some((address, depth)) = queue.pop_front() {
        check_scan(model, deadline, seen.len())?;
        if !seen.insert(address) {
            return Err(lua_error(
                "external Model hierarchy contains a cycle or duplicate",
            ));
        }
        if seen.len() > __model_node_limit {
            return Err(lua_error("external Model node limit exceeded"));
        }

        let instance = Instance::new(process, address);
        let class = instance.class().map_err(lua_error)?;
        if address != model.address && class_is_a(&class, "BasePart") {
            if parts.len() >= __model_part_limit {
                return Err(lua_error("external Model BasePart limit exceeded"));
            }
            parts.push(read_part(model, address, &class)?);
        }

        let available = __model_node_limit.saturating_sub(seen.len() + queue.len());
        let children = instance.children_complete(available).map_err(lua_error)?;
        if depth >= __model_depth_limit && !children.is_empty() {
            return Err(lua_error("external Model depth limit exceeded"));
        }
        for child in children {
            queue.push_back((child.address, depth + 1));
        }
    }

    model.host.check()?;
    let observed_primary = sdk
        .primary_part()
        .map_err(lua_error)?
        .map(|part| part.address);
    if observed_primary != primary_address {
        return Err(lua_error(
            "external Model PrimaryPart changed during the scan",
        ));
    }
    if parts.is_empty() {
        return Ok(LuaVector3::default());
    }

    let alignment = match primary_address {
        Some(address) => parts
            .iter()
            .copied()
            .find(|part| part.address == address)
            .ok_or_else(|| lua_error("Model PrimaryPart is not a readable descendant"))?,
        None => ModelPart {
            rotation: identity(),
            ..parts[0]
        },
    };

    Ok(extents(&parts, alignment).into())
}

fn check_scan(model: &LuaInstance, deadline: Instant, scanned: usize) -> mlua::Result<()> {
    model.host.guard.check()?;
    if Instant::now() >= deadline {
        return Err(lua_error("external Model bounds scan timed out"));
    }
    if scanned % 64 == 0 {
        model.host.target.require_current().map_err(lua_error)?;
    }

    Ok(())
}

fn read_part(model: &LuaInstance, address: usize, class: &str) -> mlua::Result<ModelPart> {
    let process = model.host.target.process.as_ref();
    let instance = Instance::new(process, address);
    let primitive = instance
        .primitive()
        .map_err(lua_error)?
        .ok_or_else(|| lua_error("external Model contains a BasePart without geometry"))?;
    let field = |offset: usize| {
        primitive
            .checked_add(offset)
            .ok_or_else(|| lua_error("external address overflow"))
    };
    let position =
        crate::process::read_value::<Vec3>(process, field(offsets::primitive::__position)?)
            .map_err(lua_error)?;
    let rotation =
        crate::process::read_value::<Mat3>(process, field(offsets::primitive::__rotation)?)
            .map_err(lua_error)?;
    let size = crate::process::read_value::<Vec3>(process, field(offsets::primitive::__size)?)
        .map_err(lua_error)?;
    if !valid_geometry(position, rotation, size) {
        return Err(lua_error(
            "external Model contains invalid BasePart geometry",
        ));
    }
    if instance.primitive().map_err(lua_error)? != Some(primitive)
        || instance.class().map_err(lua_error)? != class
    {
        return Err(lua_error("external Model BasePart changed during the read"));
    }

    Ok(ModelPart {
        address,
        position,
        rotation,
        size,
    })
}

fn extents(parts: &[ModelPart], alignment: ModelPart) -> Vec3 {
    let mut minimum = Vec3 {
        x: f32::INFINITY,
        y: f32::INFINITY,
        z: f32::INFINITY,
    };
    let mut maximum = Vec3 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
        z: f32::NEG_INFINITY,
    };
    for part in parts {
        let half = scale(part.size, 0.5);
        for x in [-half.x, half.x] {
            for y in [-half.y, half.y] {
                for z in [-half.z, half.z] {
                    let corner = add(
                        part.position,
                        rotate_to_world(Vec3 { x, y, z }, part.rotation),
                    );
                    let local =
                        rotate_to_local(subtract(corner, alignment.position), alignment.rotation);
                    minimum.x = minimum.x.min(local.x);
                    minimum.y = minimum.y.min(local.y);
                    minimum.z = minimum.z.min(local.z);
                    maximum.x = maximum.x.max(local.x);
                    maximum.y = maximum.y.max(local.y);
                    maximum.z = maximum.z.max(local.z);
                }
            }
        }
    }

    Vec3 {
        x: (maximum.x - minimum.x).max(0.0),
        y: (maximum.y - minimum.y).max(0.0),
        z: (maximum.z - minimum.z).max(0.0),
    }
}

fn valid_geometry(position: Vec3, rotation: Mat3, size: Vec3) -> bool {
    [position.x, position.y, position.z, size.x, size.y, size.z]
        .into_iter()
        .all(|value| value.is_finite() && value.abs() <= 10_000_000.0)
        && [size.x, size.y, size.z]
            .into_iter()
            .all(|value| value > 0.0 && value <= 1_000_000.0)
        && rotation_is_orthonormal(rotation)
}

fn rotation_is_orthonormal(rotation: Mat3) -> bool {
    if !rotation.data.into_iter().all(f32::is_finite) {
        return false;
    }
    let columns = [
        [rotation.data[0], rotation.data[3], rotation.data[6]],
        [rotation.data[1], rotation.data[4], rotation.data[7]],
        [rotation.data[2], rotation.data[5], rotation.data[8]],
    ];

    columns
        .iter()
        .all(|column| (dot(*column, *column) - 1.0).abs() <= 0.02)
        && dot(columns[0], columns[1]).abs() <= 0.02
        && dot(columns[0], columns[2]).abs() <= 0.02
        && dot(columns[1], columns[2]).abs() <= 0.02
}

fn identity() -> Mat3 {
    Mat3 {
        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    }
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

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn part(position: Vec3, rotation: Mat3, size: Vec3) -> ModelPart {
        ModelPart {
            address: 1,
            position,
            rotation,
            size,
        }
    }

    fn assert_vec3(actual: Vec3, expected: Vec3) {
        assert!((actual.x - expected.x).abs() < 1e-5, "x: {actual:?}");
        assert!((actual.y - expected.y).abs() < 1e-5, "y: {actual:?}");
        assert!((actual.z - expected.z).abs() < 1e-5, "z: {actual:?}");
    }

    #[test]
    fn identity_part_keeps_its_size() {
        let value = part(
            Vec3::default(),
            identity(),
            Vec3 {
                x: 2.0,
                y: 4.0,
                z: 6.0,
            },
        );

        assert_vec3(extents(&[value], value), value.size);
    }

    #[test]
    fn primary_part_orientation_controls_the_axes() {
        let rotation = Mat3 {
            data: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0],
        };
        let value = part(
            Vec3::default(),
            rotation,
            Vec3 {
                x: 2.0,
                y: 4.0,
                z: 6.0,
            },
        );

        assert_vec3(extents(&[value], value), value.size);
        assert_vec3(
            extents(
                &[value],
                ModelPart {
                    rotation: identity(),
                    ..value
                },
            ),
            Vec3 {
                x: 6.0,
                y: 4.0,
                z: 2.0,
            },
        );
    }

    #[test]
    fn separated_parts_expand_the_bounds() {
        let left = part(
            Vec3 {
                x: -3.0,
                ..Default::default()
            },
            identity(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 2.0,
            },
        );
        let right = part(
            Vec3 {
                x: 4.0,
                ..Default::default()
            },
            identity(),
            Vec3 {
                x: 4.0,
                y: 2.0,
                z: 2.0,
            },
        );

        assert_vec3(
            extents(&[left, right], left),
            Vec3 {
                x: 10.0,
                y: 2.0,
                z: 2.0,
            },
        );
    }
}
