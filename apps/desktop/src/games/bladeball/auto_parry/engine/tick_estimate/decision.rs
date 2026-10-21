use super::*;

impl AutoParryEngine {
    pub(super) fn decide_estimate(
        &mut self,
        context: EstimateTickContext<'_>,
        predicted: EstimatePrediction,
        selected: EstimateTiming,
        effective_local_target: bool,
    ) -> Result<BallTelemetryDto, String> {

        let EstimateTickContext {
            mut telemetry,
            ball,
            player,
            estimate,
            current_distance,
            settings,
            activity,
            contact_ready,
            source_curve,
            source_ready,
            source_trigger_distance,
            now,
            ..
        } = context;
        let EstimatePrediction {
            command_closing,
            required_lead,
            command_required_lead,
            geometry,
            prediction,
            command_tti,
            curved_contact_tti,
            conservative_tti,
            contact,
            effective_closing,
            predictive_return,
            ..
        } = predicted;
        let EstimateTiming {
            acknowledged_reentry,
            released_fury,
            imminent_command_return,
            hard_ready,
            sparse_hard_inbound,
            inbound_ready,
            command_speed,
            timing,
            parry_deadline,
        } = selected;

        let accuracy_ready = (settings.multiplier_timing
            || external2_timing_ready(conservative_tti, timing, settings.accuracy))
            && conservative_tti.is_some_and(|time| time <= parry_deadline);
        let deadline_ready = if activity.external2_mode {
            accuracy_ready
        } else {
            hard_ready
                || ((activity.humanizer || settings.multiplier_timing)
                    && conservative_tti.is_some_and(|time| time.is_finite() && time >= 0.0 && time <= parry_deadline))
        };
        let ready = if settings.multiplier_timing {
            external2_parry_ready(
                effective_local_target,
                deadline_ready,
                inbound_ready,
                prediction.inside || contact_ready,
            )
        } else if activity.external2_mode {

            // a swept path proves trajectory, not current body contact.
            let immediate_contact = prediction.inside || contact_ready;
            external2_parry_ready(effective_local_target, deadline_ready, inbound_ready, immediate_contact)

        } else {
            // a proven impact deadline wins over the legacy distance band.
            external2_parry_ready(telemetry.local_target, hard_ready, inbound_ready, prediction.inside || contact_ready)
                || humanizer_source_ready(source_ready, activity.humanizer, conservative_tti.is_some(), deadline_ready)
        };
        let observed_relative = sub(ball.position, player.position.unwrap_or_default());
        let mandatory = self.mandatory_deadline(
            &mut telemetry,
            ball,
            player,
            Some(estimate),
            geometry,
            timing.hard_lead,
            activity,
            now,
        );
        let curve_deadline = parry_deadline + telemetry.source_age_compensation_ms.unwrap_or_default() / 1_000.0;
        let physical_tti = source_curve
            .velocity
            .and_then(|velocity| geometry.ray_toi(observed_relative, velocity, curve_deadline));
        // the physical window includes only this ball's measured turn delay.
        let reported_inbound = ball.reported_velocity_valid
            && estimate.reported_trusted
            && closing(observed_relative, ball.reported_velocity) > 5.0
            && closing(observed_relative, sub(ball.reported_velocity, estimate.player_velocity)) > 5.0;
        let reported_return = reported_inbound
            && geometry
                .ray_toi(observed_relative, sub(ball.reported_velocity, estimate.player_velocity), parry_deadline)
                .is_some();
        // a verified close handoff uses its send window before visual contact.
        let close_target = activity.external2_mode
            && (self.return_confirmed || (self.last_action_at.is_none() && self.last_action_sequence.is_none()))
            && self.pass_phase == PassPhase::Armed
            && telemetry.local_target
            && ball.snapshot_consistent
            && !released_fury
            && activity.closest_player_distance.is_some_and(|distance| {
                distance.is_finite() && distance > 0.0 && distance <= self.tuning.close_clash_distance
            })
            && ball.reported_velocity_valid
            && length(ball.reported_velocity) <= self.tuning.fast_lead_start_speed
            && ball.from.as_deref().is_some_and(|from| !from.is_empty() && from != player.name)
            && estimate.distinct_segments >= 2
            && (0.0..=35.0).contains(&estimate.observation_age_ms)
            && source_curve.valid
            && (0.0..=25.0).contains(&source_curve.sample_age_ms)
            && ball.command_velocity.is_some_and(|command| {

                let speed = length(command);
                let radial = closing(observed_relative, command);
                valid_vec(command)
                    && speed >= 5.0
                    && speed <= self.tuning.fast_lead_start_speed
                    && radial > 5.0
                    && radial >= speed * 0.5
                    && geometry.distance_outside(observed_relative) / radial <= parry_deadline
                    && (contact_ready || {

                        let relative = sub(command, estimate.player_velocity);
                        let radial = closing(observed_relative, relative);
                        radial > 5.0
                            && radial >= length(relative) * 0.5
                            && geometry.distance_outside(observed_relative) / radial <= parry_deadline

                    })

            });
        let early_ready = !activity.external2_mode
            || telemetry.active_ball_count <= 1
            || prediction.inside
            || contact_ready
            || physical_send_ready(ball, estimate, observed_relative, geometry, curve_deadline, &self.tuning);
        let ready = ready || close_target || mandatory;
        let command_deadline = activity.external2_mode
            && ball.snapshot_consistent
            && estimate.distinct_segments > 0
            && estimate.observation_age_ms <= 80.0
            && (reported_return
                || (reported_inbound
                    && length(ball.reported_velocity) >= 5.0
                    && command_speed <= length(ball.reported_velocity) * 3.0)
                || acknowledged_reentry
                || (source_curve.valid
                    && source_curve.sample_age_ms <= 80.0
                    && source_curve.dot > -0.75
                    && conservative_tti.is_some_and(|time| time <= required_lead)))
            && ball.command_velocity.is_some_and(|command| {
                command_homing_ready(command, estimate, geometry, parry_deadline)
                    || [command, sub(command, estimate.player_velocity)].into_iter().all(|velocity| {
                        closing(observed_relative, velocity) > 5.0
                            && geometry.ray_toi(observed_relative, velocity, parry_deadline).is_some()
                    })
            });
        let measured_curve_hold = source_curve.hold(
            settings.dot_protection,
            geometry.contains(observed_relative),
            physical_tti,
            curve_deadline,
        );
        let curve_urgency = CurveUrgency {
            target_valid: telemetry.local_target,
            snapshot_consistent: ball.snapshot_consistent,
            distinct_segments: estimate.distinct_segments,
            observation_age_ms: estimate.observation_age_ms,
            closing_speed: estimate.closing_high,
            latest_inbound: estimate.latest.distance_delta < -0.01
                && estimate.latest.closing > 5.0
                && closing(observed_relative, estimate.observed_ball_velocity) > 5.0,
            distance: length(observed_relative),
            contact_radius: geometry.bounding_radius(),
            conservative_tti,
            send_deadline: parry_deadline,
        };
        let urgent_inbound = source_curve.urgent_inbound(curve_urgency);
        // the completed role cycle owns this return, not the lingering fury animation.
        let confirmed_fury_return = released_fury
            && self.return_confirmed
            && self.pass_phase == PassPhase::Armed
            && telemetry.local_target
            && ball.from.as_deref().is_some_and(|from| !from.is_empty() && from != player.name)
            && estimate.distinct_segments >= 2
            && estimate.observation_age_ms <= 35.0
            && source_curve.valid
            && source_curve.sample_age_ms <= 25.0
            && current_distance >= geometry.bounding_radius() + 12.0
            && command_deadline;
        let confirmed_curve_return = activity.external2_mode
            && self.return_confirmed
            && self.pass_phase == PassPhase::Armed
            && !released_fury
            && ball.from.as_deref().is_some_and(|from| !from.is_empty() && from != player.name)
            && confirmed_curve_deadline(estimate, source_curve, curve_urgency, ball.command_velocity);
        let estimated_curve_hold = source_curve.hold_estimated(
            settings.dot_protection,
            geometry.contains(observed_relative),
            physical_tti,
            curve_deadline,
            curve_urgency,
        );
        let curved_contact_deadline = curved_contact_tti.is_some_and(|time| time <= parry_deadline);
        let curve_hold = estimated_curve_hold
            && !mandatory
            && !close_target
            && !command_deadline
            && !curved_contact_deadline
            && !confirmed_curve_return
            && !imminent_command_return;
        telemetry.curve_hold = Some(curve_hold);
        telemetry.curve_override = settings.dot_protection && source_curve.rejected && !curve_hold;
        telemetry.curve_override_reason = telemetry.curve_override.then(|| {
            if confirmed_fury_return {
                "confirmed_fury_return"
            } else if mandatory {
                "mandatory_deadline"
            } else if close_target {
                "close_target_command"
            } else if confirmed_curve_return {
                "confirmed_curved_return"
            } else if curved_contact_deadline {
                "curved_target_contact"
            } else if command_deadline {
                "command_deadline"
            } else if imminent_command_return {
                "imminent_command_return"
            } else if urgent_inbound || measured_curve_hold && !estimated_curve_hold {
                "urgent_physical_inbound"
            } else if geometry.contains(observed_relative) {
                "observed_contact"
            } else {
                "fresh_physical_ray"
            }
            .to_string()
        });
        let early_ready = early_ready
            || confirmed_curve_return
            || confirmed_fury_return
            || curved_contact_deadline
            || imminent_command_return;
        let ready = (ready && early_ready) || close_target || mandatory;
        telemetry.deadline_ready = Some((deadline_ready && early_ready) || close_target || mandatory);
        telemetry.timing_candidate = Some(ready);
        if mandatory || close_target || urgent_inbound || confirmed_curve_return || confirmed_fury_return {
            telemetry.physical_turn_hold = Some(false);
        }
        if telemetry.physical_turn_hold == Some(true) {

            telemetry.decision = "awaiting_physical_turn".to_string();
            return Ok(telemetry);

        }
        if estimate.observation_age_ms > stale_observation_limit(estimate, telemetry.local_target)
            && !contact_ready
            && command_tti.is_none()
            && (!source_ready || settings.multiplier_timing)
        {

            telemetry.decision = "stale_observation".to_string();
            return Ok(telemetry);

        }
        let actionable = mandatory
            || close_target
            || contact
            || contact_ready
            || inbound_ready
            || (hard_ready && sparse_hard_inbound);
        if !actionable {

            telemetry.decision = "invalid_trajectory".to_string();
            return Ok(telemetry);

        }
        if activity.assist {

            telemetry.timing_candidate =
                Some(!curve_hold && source_curve.valid && !source_curve.rejected && estimate.distinct_segments >= 1);
            telemetry.would_fire = false;
            telemetry.decision = "assist_observation".to_string();
            return Ok(telemetry);

        }
        if !self.prepare_generation(&mut telemetry, settings, activity.humanizer) {
            return Ok(telemetry);
        }
        telemetry.trigger_distance = Some(if settings.multiplier_timing {
            geometry.bounding_radius() + effective_closing * parry_deadline
        } else {
            source_trigger_distance
        });
        telemetry.hard_trigger_distance =
            Some(prediction.hard_distance.max(geometry.bounding_radius() + command_closing * command_required_lead));
        telemetry.stationary_fallback = contact_ready && !estimate.incoming() && command_tti.is_none();
        if curve_hold {

            telemetry.decision = "curve_hold".to_string();
            return Ok(telemetry);

        }
        telemetry.would_fire = ready;
        if !ready {

            telemetry.decision = if !early_ready && deadline_ready {
                "before_physical_window"
            } else if settings.multiplier_timing && conservative_tti.is_some() && !deadline_ready {
                "before_multiplier_window"
            } else if !activity.external2_mode && source_ready && conservative_tti.is_some() && !deadline_ready {
                "before_parry_window"
            } else if activity.external2_mode && source_ready {
                "source_wait_timing"
            } else {
                "tracking"
            }
            .to_string();
            return Ok(telemetry);

        }
        if source_ready && !settings.multiplier_timing {
            telemetry.geometry_mode = "source_distance".to_string();
        }
        telemetry.timing_reason = if mandatory {
            "mandatory_deadline"
        } else if settings.multiplier_timing {
            "multiplier_deadline"
        } else if activity.external2_mode {
            if predictive_return {
                "external2_predicted_return"
            } else if accuracy_ready && !hard_ready {
                "external2_accuracy_deadline"
            } else {
                "external2_hard_deadline"
            }
        } else if activity.humanizer && !hard_ready {
            "humanized_deadline"
        } else if !source_ready && hard_ready {
            "hard_deadline"
        } else {
            "source_distance"
        }
        .to_string();
        Ok(self.queue_intent(telemetry))

    }
}

pub(super) fn confirmed_curve_deadline(
    motion: MotionEstimate,
    curve: CurveResult,
    urgency: CurveUrgency,
    command: Option<Vec3>,
) -> bool {

    let window = urgency.send_deadline.min(0.280);
    let physical = sub(motion.observed_ball_velocity, motion.player_velocity);
    urgency.target_valid
        && urgency.snapshot_consistent
        && motion.distinct_segments >= 2
        && (0.0..=35.0).contains(&motion.observation_age_ms)
        && curve.valid
        && curve.curved
        && curve.rejected
        && curve.dot >= 0.2
        && (0.0..=25.0).contains(&curve.sample_age_ms)
        && motion.latest.distance_delta <= -0.5
        && motion.latest.closing >= 50.0
        && valid_vec(physical)
        && closing(motion.relative, physical) >= 50.0
        && window.is_finite()
        && window > 0.0
        && urgency.conservative_tti.is_some_and(|time| time.is_finite() && (0.0..=window).contains(&time))
        && command.is_some_and(|command| {
            [command, sub(command, motion.player_velocity)].into_iter().all(|velocity| {

                let speed = length(velocity);
                let radial = closing(motion.relative, velocity);
                valid_vec(velocity)
                    && speed >= 150.0
                    && radial >= speed * 0.5
                    && urgency.distance <= urgency.contact_radius + radial * window

            })
        })

}
