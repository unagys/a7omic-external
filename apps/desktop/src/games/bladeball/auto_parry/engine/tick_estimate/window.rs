use super::*;

impl AutoParryEngine {
    pub(super) fn estimate_window(
        &mut self,
        context: &mut EstimateTickContext<'_>,
        predicted: &mut EstimatePrediction,
    ) -> EstimateTiming {

        let EstimateTickContext {
            ball,
            player,
            estimate,
            current_distance,
            settings,
            activity,
            now,
            ping_ms,
            game_fps,
            contact_ready,
            source_curve,
            source_inbound,
            ..
        } = *context;
        let EstimatePrediction {
            relative_command_velocity,
            command_closing,
            lag_ball_compensated,
            target_speed,
            lead_speed,
            responsive_bonus,
            required_lead,
            command_required_lead,
            geometry,
            ref prediction,
            targeted_tti,
            measured_return_tti,
            command_tti,
            mut conservative_tti,
            command_contact,
            effective_closing,
            predictive_return,
            ..
        } = *predicted;
        let mut telemetry = &mut context.telemetry;

        let turn_lead = self.physical_turn_lead(now, ping_ms, game_fps, required_lead.max(command_required_lead));
        let acknowledged_reentry = activity.external2_mode
            && self.cooldown_return_rearmed
            && self.pass_phase == PassPhase::Armed
            && telemetry.local_target
            && ball.snapshot_consistent
            && estimate.distinct_segments > 0
            && source_curve.valid
            && source_curve.sample_age_ms <= 80.0
            && conservative_tti.is_some_and(|time| time <= required_lead)
            && ball
                .command_velocity
                .is_some_and(|command| command_homing_ready(command, estimate, geometry, required_lead));
        let released_fury = self.cache.fury_release_recent(now);
        let imminent_command_return_tti = (activity.external2_mode
            && telemetry.local_target
            && ball.from.as_deref().is_some_and(|from| !from.is_empty() && from != player.name)
            && ball.snapshot_consistent
            && self.pass_phase == PassPhase::Armed
            && estimate.distinct_segments >= 2
            && estimate.observation_age_ms <= 35.0
            && source_curve.valid
            && source_curve.rejected
            && source_curve.sample_age_ms <= 25.0
            && source_curve.dot <= -0.35
            && current_distance >= geometry.bounding_radius() + 12.0)
            .then(|| {
                ball.command_velocity.and_then(|command| {

                    let relative = sub(command, estimate.player_velocity);
                    let speed = length(relative);
                    // an early randomized window cannot spend a full-speed outward leg.
                    let horizon = if released_fury {
                        required_lead.min(0.100)
                    } else {
                        self.tuning.maximum_lead_ms / 1_000.0
                    };
                    let radial = closing(estimate.relative, relative);
                    let radial_tti = (current_distance - geometry.bounding_radius()).max(0.0) / radial.max(1.0);
                    (speed >= 150.0
                        && ((!released_fury && radial_tti <= required_lead)
                            || estimate
                                .latest
                                .speed
                                .max(length(sub(ball.reported_velocity, estimate.player_velocity)))
                                <= speed * 0.35)
                        && radial >= speed * 0.85
                        && radial_tti <= horizon
                        && (geometry.ray_toi(estimate.relative, relative, horizon).is_some()
                            || command_homing_ready(command, estimate, geometry, horizon)
                            || radial >= speed * 0.96))
                        .then_some(radial_tti)

                })
            })
            .flatten();
        let imminent_command_return = imminent_command_return_tti.is_some();
        let observed_radial_return_tti = (activity.external2_mode
            && telemetry.local_target
            && ball.snapshot_consistent
            && self.pass_phase == PassPhase::Armed
            && !released_fury
            && estimate.distinct_segments >= 2
            && estimate.observation_age_ms <= 35.0
            && source_curve.valid
            && !source_curve.rejected
            && source_curve.sample_age_ms <= 25.0
            && (source_curve.dot >= 0.75
                || (self.return_confirmed
                    && source_curve.dot >= 0.35
                    && estimate.latest.distance_delta <= -0.5
                    && estimate.latest.closing >= 50.0
                    && ball.from.as_deref().is_some_and(|from| !from.is_empty() && from != player.name))))
        .then(|| {

                // a measured return can lead both the smoothed and commanded directions.
                let physical = ball.from.as_deref()
                    .filter(|from| *from != player.name)
                    .and(source_curve.velocity)
                    .filter(|velocity| closing(estimate.relative, *velocity) >= 150.0)
                    .and_then(|velocity| geometry.ray_toi(
                        sub(ball.position, player.position.unwrap_or_default()),
                        velocity,
                        turn_lead,
                    ));
                let radial = relative_command_velocity.filter(|_| {
                    estimate.closing_high > 5.0
                        && current_distance >= geometry.bounding_radius() + 12.0
                }).and_then(|velocity| {

                    let speed = length(velocity);
                    let radial = closing(estimate.relative, velocity);
                    (speed >= 150.0 && radial >= speed * 0.85)
                        .then_some((current_distance - geometry.bounding_radius()) / radial)

                });
                earliest_time(physical, radial)

            })
        .flatten();
        if let Some(time) = earliest_time(imminent_command_return_tti, observed_radial_return_tti) {

            conservative_tti = earliest_time(conservative_tti, Some(time));
            telemetry.time_to_impact_ms = conservative_tti.map(|time| time * 1_000.0);
            telemetry.conservative_tti_ms = telemetry.time_to_impact_ms;
            if observed_radial_return_tti.is_some() {
                telemetry.geometry_mode = "observed_radial_return".to_string();
            }

        }
        if let Some(delay_ms) = telemetry.source_age_compensation_ms {

            // compensate current travel, not an acceleration estimate from the previous leg.
            let relative = sub(ball.position, player.position.unwrap_or_default());
            let delayed_tti = [ball.reported_velocity, add(estimate.paced_velocity, estimate.player_velocity)]
                .into_iter()
                .filter(|velocity| ball.reported_velocity_valid && valid_vec(*velocity))
                .filter_map(|velocity| {

                    let velocity = sub(velocity, estimate.player_velocity);
                    let radial = closing(relative, velocity);
                    (radial > 5.0 && radial >= length(velocity) * 0.75)
                        .then(|| (geometry.distance_outside(relative) / radial - delay_ms / 1_000.0).max(0.0))

                })
                .filter(|time| time.is_finite())
                .reduce(f32::min);
            conservative_tti = earliest_time(conservative_tti, delayed_tti);
            telemetry.time_to_impact_ms = conservative_tti.map(|time| time * 1_000.0);
            telemetry.conservative_tti_ms = telemetry.time_to_impact_ms;

        }
        let check_physical_turn = (activity.external2_mode || released_fury)
            && (!predictive_return || released_fury)
            && !contact_ready
            // only a verified other parrier can spend the short command return window.
            && !acknowledged_reentry
            && !imminent_command_return
            && observed_radial_return_tti.is_none();
        telemetry.physical_turn_hold =
            check_physical_turn.then(|| waiting_for_physical_turn(ball, estimate, geometry, turn_lead, released_fury));
        let observed_hard_ready = prediction.inside
            || contact_ready
            || prediction.time_to_impact.is_some_and(|time| time <= required_lead)
            || targeted_tti.is_some_and(|time| time <= required_lead);
        let command_hard_ready = command_contact || command_tti.is_some_and(|time| time <= command_required_lead);
        let hard_ready = observed_hard_ready || command_hard_ready;
        let sparse_hard_inbound = estimate.distinct_segments >= 1 && (prediction.inside || estimate.closing_high > 5.0);
        let homing_inbound = activity.external2_mode
            && ball
                .command_velocity
                .is_some_and(|command| command_homing_ready(command, estimate, geometry, required_lead));
        let command_inbound = (command_tti.is_some() && command_closing > 5.0) || homing_inbound;
        let physical_inbound = estimate.distinct_segments >= 1 && estimate.closing_high > 5.0;
        let turn_inbound = activity.external2_mode
            && estimate.distinct_segments >= 1
            && source_curve.valid
            && !source_curve.rejected
            && source_curve.sample_age_ms <= 80.0
            && source_curve.dot > 0.35
            && ball.command_velocity.is_some_and(|command| {
                [command, sub(command, estimate.player_velocity)].into_iter().all(|velocity| {

                    let radial = closing(estimate.relative, velocity);
                    radial > 5.0 && radial >= length(velocity) * 0.75

                })
            });
        let inbound_ready = imminent_command_return
            || observed_radial_return_tti.is_some()
            || source_inbound
            || physical_inbound
            || command_inbound
            || turn_inbound
            || measured_return_tti.is_some();
        let relative_command_speed = relative_command_velocity.map(length).unwrap_or_default();
        let command_speed = ball.command_velocity.map(length).unwrap_or_default();
        let physical_speed = estimate
            .relative_speed
            .max(estimate.latest.speed)
            .max(relative_command_speed)
            .max(target_speed.unwrap_or_default());
        let acceleration = length(estimate.lateral_acceleration).max(estimate.closing_acceleration_high.abs());
        let humanizer_offset = if activity.humanizer && !settings.multiplier_timing {
            if telemetry.local_target
                && ball.snapshot_consistent
                && estimate.distinct_segments >= 1
                && estimate.closing_high > 5.0
                && source_curve.valid
                && source_curve.curved
                && !source_curve.rejected
                && source_curve.dot > 0.35
            {
                self.humanizer_distance.max(0.0)
            } else {
                self.humanizer_distance
            }
        } else {
            0.0
        };
        telemetry.humanizer_effective_offset_studs =
            (activity.humanizer && !settings.multiplier_timing).then_some(humanizer_offset);
        let timing = timing::evaluate(TimingContext {
            hard_lead: required_lead.max(command_required_lead),
            closing_speed: effective_closing,
            physical_speed,
            acceleration,
            observation_age_ms: estimate.observation_age_ms,
            replication_interval_ms: estimate.replication_interval_ms,
            confidence: estimate.confidence,
            derived_speed: estimate.derived_speed,
            command_speed,
            lag_ball: lag_ball_compensated,
            clash: telemetry.clash_ready,
            geometry_radius: geometry.bounding_radius(),
            ping_ms,
            humanizer_active: activity.humanizer && !settings.multiplier_timing,
            humanizer_offset_studs: humanizer_offset,
            proximity_lead: (responsive_bonus
                - responsive_lead_bonus_with_tuning(lead_speed.max(command_speed), None, &self.tuning))
            .max(0.0),
        });
        apply_timing(&mut telemetry, timing);
        let parry_deadline = if activity.assist {
            crate::games::bladeball::assist::cue_deadline(timing, activity.cue_advance_ms)
        } else if settings.multiplier_timing {

            let multiplier = self.humanizer_multiplier.unwrap_or(settings.accuracy);
            if activity.humanizer {

                telemetry.humanizer_effective_offset_studs = Some(self.humanizer_distance.max(0.0));
                humanizer_deadline(timing, multiplier, self.humanizer_distance, effective_closing)

            } else {
                multiplier_deadline(timing, multiplier)
            }

        } else if activity.external2_mode {
            accuracy_deadline(timing, settings.accuracy)
        } else {
            normal_deadline(timing)
        };
        // a released fury ball can arrive fast, but its first turn must not spend the full early window.
        let requested_deadline = parry_deadline;
        let parry_deadline = if released_fury {
            fury_return_deadline(
                parry_deadline,
                timing.hard_lead,
                length(sub(estimate.observed_ball_velocity, estimate.player_velocity)),
            )
        } else {
            parry_deadline
        };
        telemetry.send_deadline_ms = Some(parry_deadline * 1_000.0);
        if settings.multiplier_timing {

            telemetry.humanizer_requested_ms = Some(requested_deadline * 1_000.0);
            telemetry.humanizer_feasible_ms = Some((timing.acceptance_lead - timing.hard_lead).max(0.0) * 1_000.0);
            telemetry.humanizer_clamp_reason = Some(
                if parry_deadline < requested_deadline {
                    "fury_return"
                } else if parry_deadline <= timing.hard_lead {
                    "hard_lead"
                } else if parry_deadline >= timing.acceptance_lead {
                    "acceptance_cap"
                } else {
                    "none"
                }
                .to_string(),
            );

        }

        predicted.conservative_tti = conservative_tti;
        EstimateTiming {
            acknowledged_reentry,
            released_fury,
            imminent_command_return,
            hard_ready,
            sparse_hard_inbound,
            inbound_ready,
            command_speed,
            timing,
            parry_deadline,
        }

    }
}
