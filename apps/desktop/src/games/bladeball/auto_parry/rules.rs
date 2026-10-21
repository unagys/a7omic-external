mod impact;
mod math;
pub(crate) use impact::*;
pub(crate) use math::*;

pub(crate) fn fallback_geometry(player_radius: f32, ball_radius: f32, margin: f32) -> CollisionGeometry {

    CollisionGeometry::sphere((player_radius + ball_radius + margin).clamp(5.0, 12.0))

}

pub(crate) fn source_velocity(reported_velocity: Vec3, command_velocity: Option<Vec3>, external2_mode: bool) -> Vec3 {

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

    if value.is_finite() { value.max(0.0) } else { 0.0 }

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
    predictive_return: bool,
) -> bool {

    dispatch_context_matches_with_observed(
        expected_ball_id,
        expected_player_model,
        player,
        ball,
        predictive_return,
        None,
    )

}

pub(crate) fn dispatch_context_matches_with_observed(
    expected_ball_id: Option<&str>,
    expected_player_model: Option<usize>,
    player: &PlayerState,
    ball: &BallState,
    predictive_return: bool,
    motion: Option<MotionEstimate>,
) -> bool {

    let target_matches = ball.target == player.name
        || (predictive_return
            && (predictive_dispatch_context_matches(player, ball)
                || motion.is_some_and(|motion| {
                    predictive_observed_dispatch_context_matches(player, ball, motion)
                })));

    expected_ball_id.is_some_and(|expected| expected == format!("{:016x}", ball.address))
        && expected_player_model == Some(player.model)
        && player.alive
        && player.position.is_some()
        && ball.snapshot_consistent
        && !ball.target.is_empty()
        && target_matches

}

fn predictive_observed_dispatch_context_matches(
    player: &PlayerState,
    ball: &BallState,
    motion: MotionEstimate,
) -> bool {

    let Some(player_position) = player.position else {
        return false;
    };

    if ball.target.is_empty()
        || ball.target == player.name
        || ball.from.as_deref() != Some(player.name.as_str())
        || !ball.reported_velocity_valid
        || !motion.observation_age_ms.is_finite()
        || motion.observation_age_ms > 80.0
        || motion.distinct_segments < 2
    {
        return false;
    }

    let relative = sub(ball.position, player_position);
    if length(sub(relative, motion.relative)) > 1.0 {
        return false;
    }

    let physical = sub(motion.observed_ball_velocity, motion.player_velocity);
    let speed = length(physical);
    if !valid_vec(physical) || speed < 5.0 || closing(relative, physical) / speed < 0.7 {
        return false;
    }

    fallback_geometry(player.fallback_radius, ball.radius, 1.0)
        .ray_toi(relative, physical, 0.120)
        .is_some()

}

pub(crate) fn preclick_time_ms(
    ball_position: Vec3,
    opponent_position: Vec3,
    velocity: Vec3,
    opponent_distance: f32,
) -> Option<f32> {

    if !valid_vec(ball_position)
        || !valid_vec(opponent_position)
        || !valid_vec(velocity)
        || !opponent_distance.is_finite()
        || opponent_distance < 0.0
    {
        return None;
    }

    let relative = sub(ball_position, opponent_position);
    let distance = length(relative);
    let speed = length(velocity);
    if !distance.is_finite() || !speed.is_finite() || distance <= f32::EPSILON || speed < 5.0 {
        return None;
    }

    let approach = closing(relative, velocity);
    if !approach.is_finite() || approach < speed * 0.7 {
        return None;
    }

    Some((distance + opponent_distance) / approach * 1_000.0)

}

pub(crate) fn preclick_dispatch_context_matches(
    expected_ball_id: Option<&str>,
    expected_player_model: Option<usize>,
    player: &PlayerState,
    ball: &BallState,
    context: PreclickContext<'_>,
) -> bool {

    let Some(position) = player.position else {
        return false;
    };

    let distance = length(sub(ball.position, position));
    let physical_speed = ball
        .reported_velocity_valid
        .then_some(ball.reported_velocity)
        .filter(|velocity| valid_vec(*velocity))
        .map(length);
    let speed = ball
        .command_velocity
        .filter(|velocity| valid_vec(*velocity))
        .or(ball.reported_velocity_valid.then_some(ball.reported_velocity))
        .map(length)
        .zip(physical_speed)
        .map(|(command, physical)| command.min(physical));

    expected_ball_id.is_some_and(|expected| expected == format!("{:016x}", ball.address))
        && expected_player_model == Some(player.model)
        && player.alive
        && ball.snapshot_consistent
        && !context.target.is_empty()
        && ((ball.target == player.name
            && ((!context.repeat && context.opponent_position.is_none())
                || ball.from.as_deref() == Some(context.target)))
            || (ball.target == context.target && ball.from.as_deref() == Some(player.name.as_str())))
        && context.max_distance.is_finite()
        && context.max_distance > 0.0
        && distance.is_finite()
        && (0.0..=context.max_distance).contains(&distance)
        && context.opponent_distance.is_finite()
        && context.max_opponent_distance.is_finite()
        && context.max_opponent_distance > 0.0
        && (0.0..=context.max_opponent_distance).contains(&context.opponent_distance)
        && context.window_ms.is_finite()
        && context.window_ms > 0.0
        && (!(context.pair_preclick || context.repeat)
            || (context.turn_age_ms.is_finite() && (0.0..=context.window_ms).contains(&context.turn_age_ms)))
        && (context.repeat
            || (context.minimum_speed.is_finite()
                && speed.is_some_and(|speed| speed >= context.minimum_speed.max(5.0))))
        && (context.repeat
            || if let Some(opponent) = context.opponent_position {
                ball.command_velocity.zip(physical_speed).is_some_and(|(command, _)| {
                    [command, ball.reported_velocity].into_iter().all(|velocity| {
                        preclick_time_ms(ball.position, opponent, velocity, context.opponent_distance)
                            .is_some_and(|remaining| remaining <= context.window_ms)
                    })
                })
            } else {
                speed.is_some_and(|speed| {
                    speed.is_finite()
                        && speed >= 5.0
                        && (if context.pair_preclick {
                            ((distance + context.opponent_distance) / speed * 1_000.0 - context.turn_age_ms).max(0.0)
                        } else {
                            (distance + context.opponent_distance) / speed * 1_000.0
                        }) <= context.window_ms
                })
            })

}

pub(crate) fn predictive_dispatch_context_matches(player: &PlayerState, ball: &BallState) -> bool {

    let Some(player_position) = player.position else {
        return false;
    };

    if ball.target.is_empty()
        || ball.target == player.name
        || ball.from.as_deref() != Some(player.name.as_str())
        || !ball.reported_velocity_valid
    {
        return false;
    }

    let relative = sub(ball.position, player_position);
    let geometry = fallback_geometry(player.fallback_radius, ball.radius, 1.0);
    let speed = length(ball.reported_velocity);
    if speed < 5.0 || closing(relative, ball.reported_velocity) / speed < 0.7 {
        return false;
    }

    geometry.ray_toi(relative, ball.reported_velocity, 0.120).is_some()

}

#[cfg(test)]
pub(crate) fn suppress_spawn_contact(contact_armed: bool, contact: bool, relative_speed: f32) -> bool {

    suppress_spawn_contact_with_tuning(contact_armed, contact, relative_speed, &AutoParryTuningSettings::default())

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

    timing::stationary_contact_radius(player_radius.max(0.0) + ball_radius.max(0.0), ping_ms, observation_age_ms)

}

pub(crate) fn target_contact_ready(local_target: bool, distance: f32, radius: f32) -> bool {

    local_target && distance.is_finite() && radius.is_finite() && distance <= radius

}

pub(crate) fn apply_timing(telemetry: &mut BallTelemetryDto, timing: TimingEnvelope) {

    telemetry.required_lead_ms = Some(timing.hard_lead * 1_000.0);
    telemetry.preferred_lead_ms = Some(timing.preferred_lead * 1_000.0);
    telemetry.context_cushion_ms = Some(timing.context_cushion * 1_000.0);
    telemetry.humanizer_requested_ms = Some(timing.humanizer_requested * 1_000.0);
    telemetry.humanizer_feasible_ms = Some(timing.humanizer_cushion * 1_000.0);
    telemetry.humanizer_clamp_reason = Some(timing.humanizer_clamp_reason.to_string());
    telemetry.timing_pressure = Some(timing.pressure);
    telemetry.preferred_extra_distance = Some(timing.preferred_extra_distance);
    telemetry.timing_reason = timing.reason.as_str().to_string();

}

#[cfg(test)]
pub(crate) fn clash_radius(speed: f32, ping_ms: Option<f32>) -> f32 {

    clash_radius_with_tuning(speed, ping_ms, &AutoParryTuningSettings::default())

}

pub(crate) fn clash_radius_with_tuning(speed: f32, ping_ms: Option<f32>, tuning: &AutoParryTuningSettings) -> f32 {

    let speed = if speed.is_finite() { speed.max(0.0) } else { 0.0 };
    let ping = ping_ms.filter(|value| value.is_finite()).unwrap_or(50.0);

    (12.0 + speed * 0.035 + ping.clamp(0.0, 250.0) * 0.02)
        .clamp(tuning.clash_minimum_radius, tuning.clash_maximum_radius)

}

pub(crate) fn read_primitive_vec(process: &dyn ProcessIo, primitive: usize, offset: usize) -> Option<Vec3> {

    (primitive != 0)
        .then(|| read_value::<Vec3>(process, primitive + offset).ok())
        .flatten()
        .filter(|value| valid_vec(*value))

}

use super::*;
