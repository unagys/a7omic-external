use super::*;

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
    let physical_speed = target_speed_evidence(estimate, None)?;
    let observed_speed = length(estimate.observed_ball_velocity);
    let recent_inbound = estimate.distinct_segments >= 2
        && estimate.latest.distance_delta <= -3.0
        && (0.006..=0.060).contains(&estimate.latest.dt)
        && estimate.closing_high >= 100.0
        && observed_speed >= 100.0
        && closing(estimate.relative, estimate.observed_ball_velocity) >= observed_speed * 0.8;
    let physical_closing = if recent_inbound {
        // the latest measured approach can outrun a smoothed closing estimate.
        estimate.closing_high.max(estimate.latest.closing.min(estimate.closing_high * 2.5 + 25.0))
    } else {
        estimate.closing_high.max(0.0)
    };

    let fast_homing_command = command_velocity.filter(|velocity| valid_vec(*velocity)).is_some_and(|velocity| {

        let speed = length(velocity);
        speed.is_finite() && speed >= physical_speed * 0.75 && closing(estimate.relative, velocity) >= speed * 0.75

    });
    let target_speed = if physical_closing < physical_speed * 0.65 && !fast_homing_command {

        let command_closing = command_velocity
            .filter(|velocity| valid_vec(*velocity))
            .and_then(|velocity| {

                let speed = length(velocity);
                (speed.is_finite() && speed >= 5.0).then_some(
                    closing(estimate.relative, velocity).max(0.0) * speed.min(physical_speed * 1.55 + 25.0) / speed,
                )

            })
            .unwrap_or_default();
        // lateral motion alone cannot spend the parry before a physical turn.
        physical_closing.max(command_closing).min(target_speed)

    } else {
        target_speed
    };
    if target_speed < 5.0 {
        return None;
    }

    let time = geometry.distance_outside(estimate.relative) / target_speed;
    let accelerating_inbound = fast_homing_command
        && estimate.distinct_segments >= 2
        && estimate.latest.distance_delta <= -0.5
        && estimate.latest.closing >= 100.0
        && estimate.closing_acceleration_high > 0.0
        && command_velocity.is_some_and(|velocity| {

            let speed = length(velocity);
            speed >= 5.0 && closing(estimate.relative, velocity) >= speed * 0.9

        })
        && {

            let observed_speed = length(estimate.observed_ball_velocity);
            observed_speed >= 100.0
                && closing(estimate.relative, estimate.observed_ball_velocity) >= observed_speed * 0.8

        };
    let time = if accelerating_inbound {
        physics::acceleration_adjusted_toi(time, target_speed, estimate.closing_acceleration_high)
    } else {
        time
    };

    Some(time).filter(|time| time.is_finite() && *time >= 0.0)

}

pub(crate) fn confirmed_homing_time(
    estimate: MotionEstimate,
    command_velocity: Option<Vec3>,
    geometry: CollisionGeometry,
    source_dot: f32,
    source_age_ms: f32,
) -> Option<f32> {

    if estimate.distinct_segments < 2
        || estimate.observation_age_ms > 25.0
        || estimate.confidence < 0.25
        || estimate.latest.distance_delta > -1.5
        || !(0.006..=0.060).contains(&estimate.latest.dt)
        || estimate.latest.closing < 100.0
        || source_dot < 0.7
        || source_age_ms > 25.0
    {
        return None;
    }

    let observed_speed = length(estimate.observed_ball_velocity);
    let observed_closing = closing(estimate.relative, estimate.observed_ball_velocity);
    if observed_speed < 100.0 || observed_closing < observed_speed * 0.65 {
        return None;
    }

    let command = command_velocity.filter(|velocity| valid_vec(*velocity))?;
    let command_speed = length(command);
    let command_closing = closing(estimate.relative, command);
    if command_speed < 300.0 || command_closing < command_speed * 0.9 || command_closing < observed_closing * 1.5 {
        return None;
    }

    let time = geometry.distance_outside(estimate.relative) / command_closing;

    Some(time).filter(|time| time.is_finite() && *time >= 0.0)

}

pub(crate) fn measured_return_time(
    estimate: MotionEstimate,
    curve: CurveResult,
    geometry: CollisionGeometry,
) -> Option<f32> {

    if estimate.distinct_segments < 2
        || estimate.observation_age_ms > 25.0
        || estimate.confidence < 0.35
        || estimate.latest.distance_delta > -3.0
        || !(0.006..=0.060).contains(&estimate.latest.dt)
        || !curve.valid
        || curve.rejected
        || curve.sample_age_ms > 25.0
        || curve.dot < 0.85
    {
        return None;
    }

    let velocity = curve.velocity.filter(|velocity| valid_vec(*velocity))?;
    let speed = length(velocity);
    let radial = closing(estimate.relative, velocity);
    if speed < 300.0 || radial < 300.0 || radial < speed * 0.8 {
        return None;
    }

    let time = geometry.distance_outside(estimate.relative) / radial;

    Some(time).filter(|time| time.is_finite() && *time >= 0.0)

}

pub(crate) fn target_speed_evidence(estimate: MotionEstimate, command_velocity: Option<Vec3>) -> Option<f32> {

    if estimate.distinct_segments == 0 {
        return None;
    }

    let bounded_latest = physics::bounded_recent_velocity(estimate.paced_velocity, estimate.latest_velocity);
    let bounded_fast = physics::bounded_recent_velocity(estimate.paced_velocity, estimate.fast_velocity);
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

    let velocity =
        velocity.filter(|value| {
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

pub(crate) fn waiting_for_physical_turn(
    ball: &BallState,
    motion: MotionEstimate,
    geometry: CollisionGeometry,
    lead: f32,
    released_fury: bool,
) -> bool {

    if !ball.reported_velocity_valid || motion.distinct_segments == 0 || geometry.contains(motion.relative) {
        return false;
    }

    let relative_observed = sub(motion.observed_ball_velocity, motion.player_velocity);
    let relative_reported = sub(ball.reported_velocity, motion.player_velocity);
    let rapid_return = motion.distinct_segments >= 2
        && motion.latest.distance_delta <= -1.5
        && motion.latest.closing >= 150.0
        && ball.command_velocity.is_some_and(|command| {

            let radial = closing(motion.relative, command);
            radial >= 300.0
                && radial >= length(command) * 0.75
                && geometry.distance_outside(motion.relative) / radial <= lead.min(0.12)

        });
    if rapid_return {
        // the latest displacement can reverse before the smoothed velocities do.
        return false;
    }

    if [motion.observed_ball_velocity, ball.reported_velocity].into_iter().all(|velocity| {

        let outward = -closing(motion.relative, velocity);
        outward > 5.0 && (released_fury || outward >= length(velocity) * 0.75)

    }) {
        // command speed cannot turn two outward physical readings into a return.
        return true;
    }
    let physical_return = [motion.observed_ball_velocity, ball.reported_velocity].into_iter().all(|velocity| {

        let relative_velocity = sub(velocity, motion.player_velocity);
        let radial = closing(motion.relative, relative_velocity);
        closing(motion.relative, velocity) > 5.0 && radial > 5.0 && radial >= length(relative_velocity) * 0.35

    });
    if physical_return {
        // timing owns the send deadline once both physical sources agree on a return.
        return false;
    }

    let Some(command) = ball.command_velocity else {
        return false;
    };

    let physically_urgent = [relative_observed, relative_reported]
        .into_iter()
        .all(|velocity| geometry.ray_toi(motion.relative, velocity, lead).is_some());
    let physical_homing_urgent = [relative_observed, relative_reported].into_iter().any(|velocity| {

        let radial = closing(motion.relative, velocity);
        radial > 5.0 && radial >= length(velocity) * 0.75 && geometry.distance_outside(motion.relative) / radial <= lead

    });
    if physically_urgent || physical_homing_urgent {
        return false;
    }

    let command_closing = closing(motion.relative, command);
    if command_closing < -5.0 {
        // a curve aimed away cannot inherit a straight-line homing deadline.
        return true;
    }
    let command_urgent = command_closing > 5.0
        && geometry.ray_toi(motion.relative, command, lead).is_some()
        && geometry.ray_toi(motion.relative, sub(command, motion.player_velocity), lead).is_some();
    if command_urgent {
        // visual replication can remain outbound past the server's next contact.
        return false;
    }

    if command_homing_ready(command, motion, geometry, lead) {
        // a homing command can reach its deadline before its ray intersects the body.
        return false;
    }

    command_closing > 5.0
        && closing(motion.relative, ball.reported_velocity) < -5.0
        && closing(motion.relative, motion.observed_ball_velocity) < -5.0

}

pub(crate) fn physical_send_ready(
    ball: &BallState,
    motion: MotionEstimate,
    position: Vec3,
    geometry: CollisionGeometry,
    lead: f32,
    tuning: &AutoParryTuningSettings,
) -> bool {

    // the early window needs current direction and speed, not an accelerated old leg.
    ball.reported_velocity_valid
        && [ball.reported_velocity, motion.observed_ball_velocity].into_iter().all(|velocity| {

            let relative = sub(velocity, motion.player_velocity);
            let radial = closing(position, relative);
            valid_vec(velocity)
                && closing(position, velocity) > 5.0
                && radial > 5.0
                && (geometry.ray_toi(position, relative, lead).is_some()
                    || (radial >= length(relative) * 0.35
                        && ball.command_velocity.is_some_and(|command| {
                            (length(command) <= tuning.fast_lead_start_speed
                                || (radial >= length(relative) * 0.75
                                    && geometry.distance_outside(position) / radial <= lead))
                                && [command, sub(command, motion.player_velocity)].into_iter().all(|velocity| {
                                    valid_vec(velocity)
                                        && length(velocity) >= 5.0
                                        && closing(position, velocity) >= length(velocity) * 0.75
                                })
                        })))

        })

}

pub(crate) fn command_homing_ready(
    command: Vec3,
    motion: MotionEstimate,
    geometry: CollisionGeometry,
    lead: f32,
) -> bool {

    motion.distinct_segments > 0
        && [command, sub(command, motion.player_velocity)].into_iter().all(|velocity| {

            let radial = closing(motion.relative, velocity);
            radial > 5.0
                && radial >= length(velocity) * 0.75
                && geometry.distance_outside(motion.relative) / radial <= lead

        })

}
