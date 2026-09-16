pub(crate) fn fallback_geometry(
    player_radius: f32,
    ball_radius: f32,
    margin: f32,
) -> CollisionGeometry {
    CollisionGeometry::sphere((player_radius + ball_radius + margin).clamp(5.0, 12.0))
}

pub(crate) fn source_velocity(
    reported_velocity: Vec3,
    command_velocity: Option<Vec3>,
    external2_mode: bool,
) -> Vec3 {
    if external2_mode {
        reported_velocity
    } else {
        command_velocity.unwrap_or(reported_velocity)
    }
}

pub(crate) fn source_relative(
    observed_relative: Vec3,
    command_relative: Vec3,
    command_projected: bool,
    external2_mode: bool,
) -> Vec3 {
    if external2_mode || !command_projected {
        observed_relative
    } else {
        command_relative
    }
}

pub(crate) fn humanizer_offset(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

pub(crate) fn humanized_trigger_distance(source_distance: f32, offset: f32) -> f32 {
    let source_distance = if source_distance.is_finite() {
        source_distance.max(0.0)
    } else {
        0.0
    };
    source_distance + humanizer_offset(offset)
}

pub(crate) fn effective_target_state(local_target: bool, pass_phase: PassPhase) -> String {
    if !local_target {
        return "other".to_string();
    }
    if pass_phase == PassPhase::OutboundProof {
        return "outbound".to_string();
    }
    "local".to_string()
}

pub(crate) fn dispatch_context_matches(
    expected_ball_id: Option<&str>,
    expected_player_model: Option<usize>,
    player: &PlayerState,
    ball: &BallState,
) -> bool {
    expected_ball_id.is_some_and(|expected| expected == format!("{:016x}", ball.address))
        && expected_player_model == Some(player.model)
        && player.alive
        && player.position.is_some()
        && ball.snapshot_consistent
        && !ball.target.is_empty()
        && ball.target == player.name
}

pub(crate) fn targeted_time_to_impact(
    estimate: MotionEstimate,
    command_velocity: Option<Vec3>,
    geometry: CollisionGeometry,
) -> Option<f32> {
    let observed_inbound = estimate.distinct_segments >= 1 && estimate.closing_high > 5.0;
    let command_inbound = command_velocity
        .filter(|velocity| valid_vec(*velocity))
        .is_some_and(|velocity| closing(estimate.relative, velocity) > 5.0);
    if !observed_inbound && !command_inbound {
        return None;
    }
    let target_speed = target_speed_evidence(estimate, command_velocity)?;
    Some(geometry.distance_outside(estimate.relative) / target_speed)
        .filter(|time| time.is_finite() && *time >= 0.0)
}

pub(crate) fn target_speed_evidence(
    estimate: MotionEstimate,
    command_velocity: Option<Vec3>,
) -> Option<f32> {
    if estimate.distinct_segments == 0 {
        return None;
    }
    let bounded_latest =
        physics::bounded_recent_velocity(estimate.paced_velocity, estimate.latest_velocity);
    let bounded_fast =
        physics::bounded_recent_velocity(estimate.paced_velocity, estimate.fast_velocity);
    let physical_reference = estimate
        .relative_speed
        .max(length(bounded_latest))
        .max(length(bounded_fast))
        .max(estimate.derived_speed);
    if !physical_reference.is_finite() || physical_reference < 5.0 {
        return None;
    }
    let command_speed = command_velocity
        .filter(|velocity| valid_vec(*velocity))
        .map(|velocity| length(velocity).min(physical_reference * 1.55 + 25.0))
        .unwrap_or_default();
    Some(physical_reference.max(command_speed))
}

pub(crate) fn command_time_to_impact(
    relative: Vec3,
    velocity: Option<Vec3>,
    geometry: CollisionGeometry,
) -> Option<f32> {
    let velocity = velocity.filter(|value| {
        valid_vec(*value) && length(*value) >= 5.0 && closing(relative, *value) > 5.0
    })?;
    geometry.ray_toi(relative, velocity, 1.0)
}

pub(crate) fn earliest_time(left: Option<f32>, right: Option<f32>) -> Option<f32> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.min(right)),
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}

#[cfg(test)]
pub(crate) fn suppress_spawn_contact(
    contact_armed: bool,
    contact: bool,
    relative_speed: f32,
) -> bool {
    suppress_spawn_contact_with_tuning(
        contact_armed,
        contact,
        relative_speed,
        &AutoParryTuningSettings::default(),
    )
}

pub(crate) fn suppress_spawn_contact_with_tuning(
    contact_armed: bool,
    contact: bool,
    relative_speed: f32,
    tuning: &AutoParryTuningSettings,
) -> bool {
    contact && !contact_armed && relative_speed < tuning.contact_override_speed
}

pub(crate) fn target_contact_radius(
    player_radius: f32,
    ball_radius: f32,
    ping_ms: Option<f32>,
    observation_age_ms: f32,
) -> f32 {
    timing::stationary_contact_radius(
        player_radius.max(0.0) + ball_radius.max(0.0),
        ping_ms,
        observation_age_ms,
    )
}

pub(crate) fn target_contact_ready(local_target: bool, distance: f32, radius: f32) -> bool {
    local_target && distance.is_finite() && radius.is_finite() && distance <= radius
}

pub(crate) fn apply_timing(telemetry: &mut BallTelemetryDto, timing: TimingEnvelope) {
    telemetry.required_lead_ms = Some(timing.hard_lead * 1_000.0);
    telemetry.preferred_lead_ms = Some(timing.preferred_lead * 1_000.0);
    telemetry.context_cushion_ms = Some(timing.context_cushion * 1_000.0);
    telemetry.timing_pressure = Some(timing.pressure);
    telemetry.preferred_extra_distance = Some(timing.preferred_extra_distance);
    telemetry.timing_reason = timing.reason.as_str().to_string();
}

#[cfg(test)]
pub(crate) fn clash_radius(speed: f32, ping_ms: Option<f32>) -> f32 {
    clash_radius_with_tuning(speed, ping_ms, &AutoParryTuningSettings::default())
}

pub(crate) fn clash_radius_with_tuning(
    speed: f32,
    ping_ms: Option<f32>,
    tuning: &AutoParryTuningSettings,
) -> f32 {
    let speed = if speed.is_finite() {
        speed.max(0.0)
    } else {
        0.0
    };
    let ping = ping_ms.filter(|value| value.is_finite()).unwrap_or(50.0);
    (12.0 + speed * 0.035 + ping.clamp(0.0, 250.0) * 0.02)
        .clamp(tuning.clash_minimum_radius, tuning.clash_maximum_radius)
}

pub(crate) fn read_primitive_vec(
    process: &dyn ProcessIo,
    primitive: usize,
    offset: usize,
) -> Option<Vec3> {
    (primitive != 0)
        .then(|| read_value::<Vec3>(process, primitive + offset).ok())
        .flatten()
        .filter(|value| valid_vec(*value))
}

pub(crate) fn valid_ball_size(value: &Vec3) -> bool {
    valid_vec(*value)
        && (0.25..=20.0).contains(&value.x)
        && (0.25..=20.0).contains(&value.y)
        && (0.25..=20.0).contains(&value.z)
}

pub(crate) fn effective_ball_radius(size: Vec3) -> f32 {
    (max_component(size) * 0.5).clamp(0.5, __MAX_BALL_COLLISION_RADIUS)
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
    let recent_gap = estimate.span_ms >= __LAG_REPLICATION_MIN_MS
        && (__LAG_REPLICATION_MIN_MS..=__LAG_REPLICATION_MAX_MS)
            .contains(&estimate.replication_interval_ms);
    let active_freeze = local_target
        && estimate.distinct_segments >= 2
        && estimate.incoming()
        && estimate.observation_age_ms >= __LAG_REPLICATION_MIN_MS;
    recent_gap || active_freeze
}

pub(crate) fn stale_observation_limit(estimate: MotionEstimate, local_target: bool) -> f32 {
    if local_target
        && estimate.distinct_segments >= 2
        && estimate.closing_high > 5.0
        && lag_ball_motion(estimate, local_target)
    {
        __MAX_LAG_STALE_OBSERVATION_MS
    } else {
        __MAX_STALE_OBSERVATION_MS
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

pub(crate) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
use super::*;
