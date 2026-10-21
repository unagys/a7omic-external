use super::*;

pub(super) fn urgent_fury_parry(
    pending_fury: bool,
    local_target: bool,
    distance: f32,
    contact_radius: f32,
    closing_speed: f32,
) -> bool {

    pending_fury
        && local_target
        && distance.is_finite()
        && contact_radius.is_finite()
        && closing_speed.is_finite()
        && closing_speed >= 150.0
        && (distance - contact_radius).max(0.0) * 1_000.0 <= closing_speed * 110.0

}

impl AutoParryEngine {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mandatory_deadline(
        &self,
        telemetry: &mut BallTelemetryDto,
        ball: &BallState,
        player: &PlayerState,
        motion: Option<MotionEstimate>,
        geometry: CollisionGeometry,
        hard_lead: f32,
        activity: FeatureActivity,
        now: Instant,
    ) -> bool {

        telemetry.hard_deadline_ms = Some(hard_lead * 1_000.0);
        if !activity.auto_parry
            || !activity.input_allowed
            || activity.assist
            || !telemetry.local_alive
            || !telemetry.local_target
            || !telemetry.real_ball
            || !ball.snapshot_consistent
            || !hard_lead.is_finite()
            || hard_lead <= 0.0
            || !telemetry.observation_age_ms.is_some_and(|age| (0.0..=80.0).contains(&age))
        {
            return false;
        }
        let Some(position) = player.position else {
            return false;
        };
        let relative = sub(ball.position, position);
        if !valid_vec(relative) {
            return false;
        }
        let primary_pending = self.fired_generation == Some(self.pass_generation)
            && self.input_ack_state == InputAckState::PendingPrimary
            && self
                .deadline_action_at
                .or(self.last_action_at)
                .is_some_and(|at| {
                    now.checked_duration_since(at).is_some_and(|age| age.as_secs_f32() < hard_lead)
                });
        let motion = motion.map(|mut motion| {

            // deadline rays need the same spike bound as the physical predictor.
            if (primary_pending || activity.external2_mode)
                && motion.distinct_segments >= 2
                && valid_vec(motion.paced_velocity)
            {

                let paced = add(motion.paced_velocity, motion.player_velocity);
                if primary_pending {

                    let speed = length(motion.observed_ball_velocity);
                    let limit = length(paced);
                    if speed > limit {
                        motion.observed_ball_velocity = scale(motion.observed_ball_velocity, limit / speed);
                    }

                } else {
                    motion.observed_ball_velocity =
                        physics::bounded_recent_velocity(paced, motion.observed_ball_velocity);
                }

            }
            motion

        });
        let player_velocity = motion.map(|motion| motion.player_velocity).unwrap_or_default();
        let sample_age = telemetry
            .source_age_compensation_ms
            .filter(|age| (0.0..=max_lag_stale_observation_ms).contains(age))
            .unwrap_or_default()
            / 1_000.0;
        let horizon = hard_lead.max(
            telemetry.send_deadline_ms.filter(|lead| lead.is_finite() && *lead > 0.0).unwrap_or_default() / 1_000.0,
        ) + sample_age;
        // physical rays must approach the ball's target, not just a moving character.
        let impact = |velocity| {

            let relative_velocity = sub(velocity, player_velocity);
            if !valid_vec(velocity)
                || closing(relative, velocity) <= 0.001
                || closing(relative, relative_velocity) <= 0.001
            {
                return None;
            }
            geometry.ray_toi(relative, relative_velocity, horizon).map(|time| (time - sample_age).max(0.0))

        };
        let reported = (ball.reported_velocity_valid && motion.is_none_or(|motion| motion.reported_trusted))
            .then(|| impact(ball.reported_velocity))
            .flatten();
        let observed = motion
            .filter(|motion| {
                motion.distinct_segments > 0
                    && (0.0..=80.0).contains(&motion.observation_age_ms)
                    && motion.latest.distance_delta < 0.0
                    && motion.latest.closing > 0.001
            })
            .and_then(|motion| impact(motion.observed_ball_velocity));
        // a homing ball can meet the send boundary before its straight ray intersects the body.
        let homing_inbound = |velocity| {

            let radial = closing(relative, velocity);
            valid_vec(velocity)
                && radial > 5.0
                && radial >= length(velocity) * 0.75
                && closing(relative, sub(velocity, player_velocity)) > 5.0

        };
        let homing = motion
            .filter(|motion| {
                motion.distinct_segments >= 2
                    && (0.0..=35.0).contains(&motion.observation_age_ms)
                    && motion.latest.distance_delta < -0.01
                    && motion.latest.closing > 5.0
                    && homing_inbound(motion.observed_ball_velocity)
                    && ball.command_velocity.is_some_and(homing_inbound)
            })
            .and_then(|_| telemetry.conservative_tti_ms.filter(|tti| tti.is_finite() && *tti >= 0.0))
            .map(|tti| tti / 1_000.0);
        // fleeing or jumping cannot shrink the parry window to the moving root collider.
        let contact = motion
            .filter(|motion| {
                activity.external2_mode
                    && ((self.fired_generation == Some(self.pass_generation)
                        && self.input_ack_state == InputAckState::PendingPrimary)
                        || (self.fired_generation != Some(self.pass_generation)
                            && ball.from.as_deref() != Some(player.name.as_str())
                            && ball.command_velocity.is_some_and(homing_inbound)))
                    && motion.distinct_segments >= 2
                    && (0.0..=35.0).contains(&motion.observation_age_ms)
                    && motion.latest.distance_delta < -0.01
                    && motion.latest.closing > 5.0
                    && homing_inbound(motion.observed_ball_velocity)
            })
            .and_then(|motion| {

                let radius = target_contact_radius(
                    player.fallback_radius,
                    ball.radius,
                    telemetry.ping_ms,
                    telemetry.observation_age_ms.unwrap_or_default(),
                );
                let window = CollisionGeometry::sphere(radius);
                let straight = window.ray_toi(relative, motion.observed_ball_velocity, horizon);
                let center_time = length(relative) / closing(relative, motion.observed_ball_velocity);
                // a confirmed homing curve cannot wait for its tangent to intersect the contact window.
                let homing =
                    (window.ray_toi(relative, motion.observed_ball_velocity, horizon.max(center_time)).is_none()
                        && ball.from.as_deref() != Some(player.name.as_str())
                        && ball.command_velocity.is_some_and(homing_inbound))
                    .then(|| (length(relative) - radius).max(0.0) / closing(relative, motion.observed_ball_velocity))
                    .filter(|time| time.is_finite() && *time <= horizon);
                earliest_time(straight, homing).map(|time| (time - sample_age).max(0.0))

            });
        let physical = earliest_time(earliest_time(earliest_time(reported, observed), homing), contact);
        // only a proven new return can use a command that leads the visible turn.
        let command = (self.return_confirmed
            && self.pass_phase == PassPhase::Armed
            && ball.from.as_deref().is_some_and(|from| !from.is_empty() && from != player.name)
            && motion.is_some_and(|motion| motion.distinct_segments >= 2
                && (0.0..=35.0).contains(&motion.observation_age_ms)))
        .then(|| ball.command_velocity.and_then(impact))
        .flatten();
        let tti = if geometry.contains(relative) {
            Some(0.0)
        } else {
            earliest_time(physical, command)
        };
        telemetry.deadline_remaining_ms = tti.map(|time| (time - hard_lead) * 1_000.0);
        telemetry.deadline_forced = tti.is_some_and(|time| time.is_finite() && (0.0..=hard_lead).contains(&time));
        // an active shared block cannot turn one faster displacement into another press.
        let retry_reported = ball.reported_velocity_valid
            && (impact(ball.reported_velocity).is_some_and(|time| time <= hard_lead)
                || (homing_inbound(ball.reported_velocity)
                    && ball.command_velocity.is_some_and(homing_inbound)
                    && motion.is_some_and(|motion| {
                        motion.distinct_segments >= 2 && homing_inbound(motion.observed_ball_velocity)
                    })
                    && {

                        let radius = target_contact_radius(
                            player.fallback_radius,
                            ball.radius,
                            telemetry.ping_ms,
                            telemetry.observation_age_ms.unwrap_or_default(),
                        );
                        let time = (length(relative) - radius).max(0.0) / closing(relative, ball.reported_velocity);
                        (time - sample_age).max(0.0) <= hard_lead

                    }));
        telemetry.deadline_retry = activity.external2_mode
            && (physical.is_some() || geometry.contains(relative))
            && (telemetry.block_input_active != Some(true) || retry_reported || geometry.contains(relative))
            && self.deadline_retry(telemetry, now);
        telemetry.deadline_forced

    }

    pub(super) fn deadline_retry(&self, telemetry: &BallTelemetryDto, now: Instant) -> bool {

        let activation_ended = self.parry_accepted_sequence.is_some()
            && self.parry_accepted_sequence == self.last_action_sequence
            && telemetry.block_input_active == Some(false)
            && self
                .parry_input_sample(now)
                .zip(self.last_action_at)
                .is_some_and(|(sample, action_at)| {
                    sample.parrying == Some(false) && sample.started > action_at
                });
        let contact = telemetry
            .hard_deadline_ms
            .zip(telemetry.deadline_remaining_ms)
            .is_some_and(|(lead, remaining)| lead.is_finite() && lead > 0.0 && remaining <= -lead);
        let response_wait = if activation_ended || contact {
            primary_hold
        } else {
            telemetry
                .ping_ms
                .zip(telemetry.hard_deadline_ms)
                .filter(|(ping, lead)| ping.is_finite() && (0.0..=2_000.0).contains(ping)
                    && lead.is_finite() && *lead > 0.0)
                .map(|(ping, lead)| Duration::from_secs_f32(ping.min(lead) / 1_000.0))
                .unwrap_or(primary_hold)
                .max(primary_hold)
        };
        // an ended block or another ball's feedback cannot spend this ball's last attempt.
        let wait = if telemetry.active_ball_count > 1
            || activation_ended
            || self.parry_input_sample(now).is_some_and(|sample| sample.parrying == Some(true))
        {
            response_wait
        } else {
            telemetry
                .hard_deadline_ms
                .filter(|lead| lead.is_finite() && *lead > 0.0)
                .map(|lead| Duration::from_secs_f32(lead / 1_000.0))
                .unwrap_or(primary_hold)
                .max(primary_hold)
        };
        telemetry.deadline_forced
            && telemetry.real_ball
            && telemetry.local_alive
            && telemetry.local_target
            && telemetry.snapshot_consistent
            && self.fired_generation == Some(self.pass_generation)
            && self.deadline_generation != Some(self.pass_generation)
            && matches!(self.pass_phase, PassPhase::Committed | PassPhase::OutboundProof)
            && self.input_ack_state == InputAckState::PendingPrimary
            // shared character feedback and a leading command do not confirm this ball's departure.
            && (!self.departure_proven || telemetry.active_ball_count > 1 || activation_ended)
            && !self.outbound_motion_seen
            && self.unaccepted_retries == 0
            && (telemetry.active_ball_count > 1 || activation_ended || self.parry_accepted_sequence != self.last_action_sequence)
            && self
                .deadline_action_at
                .or(self.last_action_at)
                .is_some_and(|at| {
                    now.checked_duration_since(at).is_some_and(|age| age >= wait)
                })
            && self.last_input_receipt.is_some_and(|receipt| {
                Some(receipt.sequence) == self.last_action_sequence
                    && receipt.sent == receipt.requested
                    && receipt.sent > 0
                    && !receipt.partial
            })

    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/games/bladeball/auto_parry/engine/deadline.rs"]
mod tests;
