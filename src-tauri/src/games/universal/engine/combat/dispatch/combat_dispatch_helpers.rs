use super::*;

pub(super) fn limit_axis_step(
    requested_step: f32,
    previous_rate: f32,
    interval: Duration,
    method: UniversalSmoothingMethod,
    maximum_rate: f32,
    maximum_acceleration: f32,
) -> (f32, f32) {
    let seconds = interval.as_secs_f32().clamp(0.000_001, 0.05);
    if method == UniversalSmoothingMethod::Snap {
        return (requested_step, requested_step / seconds);
    }
    let requested_rate =
        (requested_step / seconds).clamp(-maximum_rate.max(0.0), maximum_rate.max(0.0));
    let acceleration_step = maximum_acceleration.max(0.0) * seconds;
    let rate = previous_rate
        + (requested_rate - previous_rate).clamp(-acceleration_step, acceleration_step);
    (rate * seconds, rate)
}

pub(super) fn dispatch_frame_matches(
    frame: &CombatFrame,
    backend: &impl CombatDispatchBackend,
) -> bool {
    if frame.process != backend.process_identity()
        || frame.settings_revision != backend.settings_revision()
    {
        return false;
    }
    let age_limit = frame
        .control_interval
        .saturating_mul(2)
        .max(Duration::from_millis(20))
        .min(Duration::from_millis(50));
    backend.now_qpc().saturating_sub(frame.timestamp_qpc) <= age_limit
}

pub(super) fn restore_frame_matches(
    frame: &CombatFrame,
    backend: &impl CombatDispatchBackend,
) -> bool {
    if frame.process != backend.process_identity() {
        return false;
    }
    let age_limit = frame
        .control_interval
        .saturating_mul(2)
        .max(Duration::from_millis(20))
        .min(Duration::from_millis(50));
    backend.now_qpc().saturating_sub(frame.timestamp_qpc) <= age_limit
}

pub(super) fn validate_aim(frame: &CombatFrame, aim: AimDecision) -> Result<(), String> {
    let player = frame
        .players
        .iter()
        .find(|player| player.key == aim.key)
        .ok_or_else(|| "aim target generation changed before dispatch".to_string())?;
    let parts =
        part_names(aim.part).ok_or_else(|| "aim target part is not dispatchable".to_string())?;
    if !parts.iter().any(|part| player.parts.contains_key(*part)) {
        return Err("aim target part changed before dispatch".to_string());
    }
    Ok(())
}

pub(super) fn validate_trigger(
    frame: &CombatFrame,
    trigger: TriggerDecision,
) -> Result<(), String> {
    if trigger.settings_revision != frame.settings_revision
        || trigger.character_generation != trigger.key.generation
    {
        return Err("trigger intent generation changed before dispatch".to_string());
    }
    let player = frame
        .players
        .iter()
        .find(|player| player.key == trigger.key)
        .ok_or_else(|| "trigger target generation changed before dispatch".to_string())?;
    let parts = part_names(trigger.part)
        .ok_or_else(|| "trigger target part is not dispatchable".to_string())?;
    if !parts.iter().any(|part| player.parts.contains_key(*part)) {
        return Err("trigger target part changed before dispatch".to_string());
    }
    Ok(())
}

pub(super) fn validate_silent(
    frame: &CombatFrame,
    backend: &impl CombatDispatchBackend,
    silent: SilentDecision,
) -> Result<(), String> {
    if !dispatch_frame_matches(frame, backend)
        || silent.settings_revision != frame.settings_revision
        || !frame.capabilities.primitive_read
        || !frame.capabilities.primitive_write
        || !frame.capabilities.camera_read
    {
        return Err("silent intent is stale or missing a capability".to_string());
    }
    if !player_identity_matches(
        frame,
        silent.key,
        silent.character_address,
        silent.part_address,
    ) {
        return Err("silent target generation changed before redirect".to_string());
    }
    Ok(())
}

pub(super) fn player_identity_matches(
    frame: &CombatFrame,
    key: PlayerKey,
    character_address: usize,
    part_address: usize,
) -> bool {
    frame.players.iter().any(|player| {
        player.key == key
            && player.character_address == character_address
            && player
                .part_addresses
                .values()
                .any(|address| *address == part_address)
    })
}

pub(super) fn player_slice_identity_matches(
    players: &[PlayerData],
    key: PlayerKey,
    character_address: usize,
    part_address: usize,
) -> bool {
    players.iter().any(|player| {
        player.key == key
            && player.character_address == character_address
            && player
                .part_addresses
                .values()
                .any(|address| *address == part_address)
    })
}

pub(super) fn camera_angles(rotation: Mat3) -> Option<(f32, f32)> {
    let forward = normalize(Vec3 {
        x: -rotation.data[2],
        y: -rotation.data[5],
        z: -rotation.data[8],
    })?;
    Some((
        forward.x.atan2(forward.z).to_degrees(),
        forward.y.clamp(-1.0, 1.0).asin().to_degrees(),
    ))
}

pub(super) fn angular_error(frame: &CombatFrame, target: Vec3) -> Option<(f32, f32)> {
    let desired = normalize(Vec3 {
        x: target.x - frame.camera_position.x,
        y: target.y - frame.camera_position.y,
        z: target.z - frame.camera_position.z,
    })?;
    let current = normalize(frame.camera_forward)?;
    let desired_yaw = desired.x.atan2(desired.z).to_degrees();
    let current_yaw = current.x.atan2(current.z).to_degrees();
    let desired_pitch = desired.y.clamp(-1.0, 1.0).asin().to_degrees();
    let current_pitch = current.y.clamp(-1.0, 1.0).asin().to_degrees();
    Some((
        wrap_degrees(desired_yaw - current_yaw),
        desired_pitch - current_pitch,
    ))
}

pub(super) fn angular_error_for_rotation(
    camera_position: Vec3,
    camera_rotation: Mat3,
    target: Vec3,
) -> Option<(f32, f32)> {
    let desired = normalize(Vec3 {
        x: target.x - camera_position.x,
        y: target.y - camera_position.y,
        z: target.z - camera_position.z,
    })?;
    let current = normalize(Vec3 {
        x: -camera_rotation.data[2],
        y: -camera_rotation.data[5],
        z: -camera_rotation.data[8],
    })?;
    let desired_yaw = desired.x.atan2(desired.z).to_degrees();
    let current_yaw = current.x.atan2(current.z).to_degrees();
    let desired_pitch = desired.y.clamp(-1.0, 1.0).asin().to_degrees();
    let current_pitch = current.y.clamp(-1.0, 1.0).asin().to_degrees();
    Some((
        wrap_degrees(desired_yaw - current_yaw),
        desired_pitch - current_pitch,
    ))
}

pub(super) fn camera_response_ms(
    yaw_error: f32,
    pitch_error: f32,
    response_x_ms: f32,
    response_y_ms: f32,
) -> f32 {
    let yaw_weight = yaw_error.abs();
    let pitch_weight = pitch_error.abs();
    let total = yaw_weight + pitch_weight;
    if total <= f32::EPSILON {
        return response_x_ms.max(response_y_ms);
    }
    (response_x_ms * yaw_weight + response_y_ms * pitch_weight) / total
}

pub(super) fn wrap_degrees(value: f32) -> f32 {
    (value + 180.0).rem_euclid(360.0) - 180.0
}

pub(super) fn rotation_error_degrees(left: Mat3, right: Mat3) -> Option<f32> {
    let left = normalize(Vec3 {
        x: -left.data[2],
        y: -left.data[5],
        z: -left.data[8],
    })?;
    let right = normalize(Vec3 {
        x: -right.data[2],
        y: -right.data[5],
        z: -right.data[8],
    })?;
    Some(
        (left.x * right.x + left.y * right.y + left.z * right.z)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees(),
    )
}

pub(super) fn matrix_distance(left: Mat3, right: Mat3) -> f32 {
    left.data
        .iter()
        .zip(right.data)
        .map(|(left, right)| (left - right).abs())
        .fold(0.0, f32::max)
}

pub(super) fn redirect_target(position: Vec3, rotation: Mat3, target: Vec3) -> Option<Vec3> {
    let forward = normalize(Vec3 {
        x: -rotation.data[2],
        y: -rotation.data[5],
        z: -rotation.data[8],
    })?;
    let depth = position.distance(target);
    if !depth.is_finite() || depth <= f32::EPSILON {
        return None;
    }
    Some(Vec3 {
        x: position.x + forward.x * depth,
        y: position.y + forward.y * depth,
        z: position.z + forward.z * depth,
    })
}
