use super::*;

pub(super) struct PlayerAddresses {
    pub(super) character: usize,
    pub(super) humanoid: usize,
    pub(super) root_primitive: usize,
    pub(super) camera: usize,
}

pub(super) fn resolve(
    process: &TargetProcess,
    workspace: usize,
    local_player: usize,
) -> Result<PlayerAddresses, String> {
    let character = Instance::new(process, local_player)
        .model()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "local character is unavailable".to_string())?;
    let humanoid = character
        .find_class("Humanoid")
        .map_err(|error| error.to_string())?
        .or_else(|| character.find_child("Humanoid").ok().flatten())
        .ok_or_else(|| "local humanoid is unavailable".to_string())?;
    let root = character
        .find_child("HumanoidRootPart")
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "local root part is unavailable".to_string())?;
    let root_primitive = root
        .primitive()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "local root primitive is unavailable".to_string())?;
    let camera = process
        .read::<usize>(workspace + offsets::workspace::current_camera())
        .map_err(|error| error.to_string())?;
    if camera == 0 {
        return Err("current camera is unavailable".to_string());
    }
    Ok(PlayerAddresses {
        character: character.address,
        humanoid: humanoid.address,
        root_primitive,
        camera,
    })
}

pub fn calculate_fly_velocity(camera: Mat3, keys: MovementKeys, speed: f32) -> Vec3 {
    let right = Vec3 {
        x: camera.data[0],
        y: camera.data[3],
        z: camera.data[6],
    };
    let forward = Vec3 {
        x: -camera.data[2],
        y: -camera.data[5],
        z: -camera.data[8],
    };
    let mut direction = Vec3::default();
    if keys.forward {
        direction = add(direction, forward);
    }
    if keys.backward {
        direction = subtract(direction, forward);
    }
    if keys.left {
        direction = subtract(direction, right);
    }
    if keys.right {
        direction = add(direction, right);
    }
    if keys.up {
        direction.y += 1.0;
    }
    if keys.down {
        direction.y -= 1.0;
    }
    let length = magnitude(direction);
    if length == 0.0 {
        return Vec3 {
            x: 0.0,
            y: 2.6,
            z: 0.0,
        };
    }
    scale(direction, speed / length)
}

pub fn rotate_yaw(initial: Mat3, angle: f32) -> Mat3 {
    let cosine = angle.cos();
    let sine = angle.sin();
    let mut output = initial;
    for row in 0..3 {
        let base = row * 3;
        let x = initial.data[base];
        let z = initial.data[base + 2];
        output.data[base] = cosine * x - sine * z;
        output.data[base + 2] = sine * x + cosine * z;
    }
    output
}

pub(super) fn add(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x + right.x,
        y: left.y + right.y,
        z: left.z + right.z,
    }
}

pub(super) fn subtract(left: Vec3, right: Vec3) -> Vec3 {
    Vec3 {
        x: left.x - right.x,
        y: left.y - right.y,
        z: left.z - right.z,
    }
}

pub(super) fn scale(value: Vec3, amount: f32) -> Vec3 {
    Vec3 {
        x: value.x * amount,
        y: value.y * amount,
        z: value.z * amount,
    }
}

pub(super) fn magnitude(value: Vec3) -> f32 {
    (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
}

pub(super) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
