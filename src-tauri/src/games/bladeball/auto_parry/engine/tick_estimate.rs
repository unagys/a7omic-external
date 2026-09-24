use super::*;

pub(super) struct EstimateTickContext<'a> {
    pub(super) telemetry: BallTelemetryDto,
    pub(super) ball: &'a BallState,
    pub(super) player: &'a PlayerState,
    pub(super) estimate: MotionEstimate,
    pub(super) command_relative: Vec3,
    pub(super) command_projected: bool,
    pub(super) current_distance: f32,
    pub(super) source_distance_multiplier: f32,
    pub(super) settings: &'a AutoParrySettings,
    pub(super) activity: FeatureActivity,
    pub(super) now: Instant,
    pub(super) ping_ms: Option<f32>,
    pub(super) render_fps: Option<f32>,
    pub(super) contact_ready: bool,
    pub(super) source_curve: CurveResult,
    pub(super) source_ready: bool,
    pub(super) source_inbound: bool,
    pub(super) source_trigger_distance: f32,
    pub(super) contact_radius: f32,
    pub(super) command_speed: f32,
}

impl AutoParryEngine {
    pub(super) fn tick_estimate(
        &mut self,
        context: EstimateTickContext<'_>,
    ) -> Result<BallTelemetryDto, String> {
        let EstimateTickContext {
            mut telemetry,
            ball,
            player,
            estimate,
            command_relative,
            command_projected,
            current_distance,
            source_distance_multiplier,
            settings,
            activity,
            now,
            ping_ms,
            render_fps,
            contact_ready,
            source_curve,
            source_ready,
            source_inbound,
            source_trigger_distance,
            contact_radius,
            command_speed,
        } = context;
        let relative_command_velocity = ball
            .command_velocity
            .map(|velocity| sub(velocity, estimate.player_velocity));
        let command_closing = relative_command_velocity
            .map(|velocity| closing(command_relative, velocity).max(0.0))
            .unwrap_or_default();
        let lag_ball_compensated =
            command_projected || lag_ball_motion(estimate, telemetry.local_target);
        let target_speed = target_speed_evidence(estimate, relative_command_velocity);
        let lead_speed = target_speed.unwrap_or_else(|| {
            estimate
                .relative_speed
                .max(estimate.latest.speed)
                .max(estimate.derived_speed)
        });
        let curve_multiplier = if activity.external2_mode {
            source_distance_multiplier
        } else {
            self.ensure_curve_multiplier(settings, activity.randomized_curve_multiplier)
        };
        let base_required_lead = self.latency.required_lead_with_tuning(
            now,
            ping_ms,
            render_fps,
            estimate.observation_age_ms,
            lag_ball_compensated,
            &self.tuning,
        );
        let base_command_required_lead = self.latency.required_lead_with_tuning(
            now,
            ping_ms,
            render_fps,
            0.0,
            command_projected,
            &self.tuning,
        );
        let close_clash_bonus = close_clash_lead_bonus_with_tuning(
            activity.closest_player_distance,
            estimate
                .relative_speed
                .max(estimate.latest.speed)
                .max(command_speed),
            &self.tuning,
        );
        let direct_geometry = fallback_geometry(player.fallback_radius, ball.radius, 2.0);
        let direct_return = telemetry.local_target
            && estimate.distinct_segments >= 2
            && source_curve.valid
            && !source_curve.rejected
            && source_curve.sample_age_ms <= 80.0
            && source_curve.dot >= 0.85
            && source_curve.velocity.is_some_and(|velocity| {
                direct_geometry
                    .ray_toi(estimate.relative, velocity, 0.750)
                    .is_some()
            })
            && relative_command_velocity.is_some_and(|velocity| {
                closing(command_relative, velocity) > 5.0
                    && (direct_geometry
                        .ray_toi(command_relative, velocity, 0.280)
                        .is_some()
                        || targeted_time_to_impact(estimate, Some(velocity), direct_geometry)
                            .is_some_and(|time| time <= 0.280))
            });
        let responsive_bonus = if activity.external2_mode && direct_return {
            responsive_lead_bonus_with_tuning(
                lead_speed.max(command_speed),
                activity.closest_player_distance,
                &self.tuning,
            )
        } else {
            0.0
        };
        let required_lead = if activity.external2_mode {
            (base_required_lead + responsive_bonus).min(self.tuning.maximum_lead_ms / 1_000.0)
        } else {
            speed_required_lead_with_tuning(
                base_required_lead + close_clash_bonus,
                lead_speed,
                lag_ball_compensated,
                &self.tuning,
            )
        };
        let command_required_lead = if activity.external2_mode {
            (base_command_required_lead + responsive_bonus)
                .min(self.tuning.maximum_lead_ms / 1_000.0)
        } else {
            speed_required_lead_with_tuning(
                base_command_required_lead + close_clash_bonus,
                lead_speed,
                command_projected,
                &self.tuning,
            )
        };
        telemetry.curve_multiplier = Some(curve_multiplier);
        telemetry.responsive_lead_ms = Some(responsive_bonus * 1_000.0);
        let margin = (0.25 + estimate.sigma_velocity * required_lead.max(command_required_lead))
            .clamp(0.25, 2.0);
        let valid_obb = player.collider_rotation.is_some()
            && player.collider_size.is_some()
            && player
                .collider_rotation
                .zip(player.collider_size)
                .and_then(|(rotation, size)| {
                    CollisionGeometry::obb(rotation, size, ball.radius, margin)
                })
                .is_some();
        self.geometry_latch.update(valid_obb);
        let (geometry, geometry_mode) = if self.geometry_latch.obb_active {
            player
                .collider_rotation
                .zip(player.collider_size)
                .and_then(|(rotation, size)| {
                    CollisionGeometry::obb(rotation, size, ball.radius, margin)
                })
                .map(|geometry| (geometry, "obb"))
                .unwrap_or_else(|| {
                    (
                        fallback_geometry(player.fallback_radius, ball.radius, margin),
                        "sphere_fallback",
                    )
                })
        } else {
            (
                fallback_geometry(player.fallback_radius, ball.radius, margin),
                "sphere_fallback",
            )
        };
        let mut curve_estimate = estimate;
        curve_estimate.lateral_acceleration =
            scale(curve_estimate.lateral_acceleration, curve_multiplier);
        let prediction = physics::predict(curve_estimate, geometry, required_lead);
        let targeted_tti = telemetry
            .local_target
            .then(|| targeted_time_to_impact(estimate, relative_command_velocity, geometry))
            .flatten();
        let command_tti =
            command_time_to_impact(command_relative, relative_command_velocity, geometry);
        let mut conservative_tti = earliest_time(
            earliest_time(prediction.time_to_impact, targeted_tti),
            command_tti,
        );
        let clash_distance = clash_radius_with_tuning(
            estimate
                .latest
                .speed
                .max(estimate.relative_speed)
                .max(relative_command_velocity.map(length).unwrap_or_default()),
            ping_ms,
            &self.tuning,
        );
        telemetry.pass_generation = self.pass_generation;
        telemetry.pass_phase = self.pass_phase.as_str().to_string();
        telemetry.target_state = effective_target_state(telemetry.local_target, self.pass_phase);
        telemetry.derived_speed = Some(estimate.derived_speed);
        telemetry.observed_ball_velocity = Some(estimate.observed_ball_velocity);
        telemetry.player_velocity = Some(estimate.player_velocity);
        telemetry.reported_velocity_trusted = estimate.reported_trusted;
        telemetry.stable_speed = Some(estimate.derived_speed);
        telemetry.distance = Some(current_distance);
        telemetry.closing_speed = Some(estimate.closing_high.max(command_closing));
        telemetry.time_to_impact_ms = conservative_tti.map(|time| time * 1_000.0);
        telemetry.conservative_tti_ms = conservative_tti.map(|time| time * 1_000.0);
        telemetry.curve_score = Some(source_curve.score);
        telemetry.predicted_miss = prediction
            .predicted_miss
            .is_finite()
            .then_some(prediction.predicted_miss);
        telemetry.trigger_distance = Some(source_trigger_distance);
        telemetry.hard_trigger_distance = telemetry.trigger_distance;
        telemetry.observation_age_ms = Some(estimate.observation_age_ms);
        telemetry.replication_interval_ms = Some(estimate.replication_interval_ms);
        telemetry.lag_ball_compensated = lag_ball_compensated;
        telemetry.motion_confidence = Some(estimate.confidence);
        telemetry.required_lead_ms = Some(required_lead.max(command_required_lead) * 1_000.0);
        telemetry.geometry_mode = if targeted_tti.is_some_and(|targeted| {
            prediction
                .time_to_impact
                .is_none_or(|predicted| targeted < predicted)
                && command_tti.is_none_or(|command| targeted < command)
        }) {
            format!("{geometry_mode}_target_homing")
        } else if command_projected && command_tti.is_some() {
            format!("{geometry_mode}_command")
        } else {
            geometry_mode.to_string()
        };
        if contact_ready {
            telemetry.geometry_mode = "target_contact".to_string();
            telemetry.trigger_distance = Some(contact_radius);
            telemetry.hard_trigger_distance = Some(contact_radius);
        }
        telemetry.swept_contact = prediction.swept_contact;
        let command_contact = geometry.contains(command_relative);
        let contact = prediction.inside || prediction.swept_contact || command_contact;
        let effective_closing = estimate
            .closing_high
            .max(command_closing)
            .max(target_speed.unwrap_or_default())
            .max(0.0);
        let predictive_return = activity.external2_mode
            && self.sync_predictive_return(
                ball,
                &player.name,
                estimate,
                source_curve,
                geometry,
                activity.closest_player_distance,
            );
        if predictive_return {
            conservative_tti = earliest_time(
                conservative_tti,
                geometry.ray_toi(
                    estimate.relative,
                    sub(estimate.observed_ball_velocity, estimate.player_velocity),
                    0.120,
                ),
            );
            telemetry.time_to_impact_ms = conservative_tti.map(|time| time * 1_000.0);
            telemetry.conservative_tti_ms = telemetry.time_to_impact_ms;
        }
        telemetry.predictive_return = predictive_return;
        let effective_local_target = telemetry.local_target || predictive_return;
        self.recover_unaccepted_pass(
            activity.external2_mode,
            !activity.external2_mode || (telemetry.snapshot_consistent && activity.input_allowed),
            effective_local_target,
            current_distance,
            effective_closing,
            contact || contact_ready,
            conservative_tti,
            now,
        );
        telemetry.pass_phase = self.pass_phase.as_str().to_string();
        telemetry.target_state = if predictive_return {
            "predicted_return".to_string()
        } else {
            effective_target_state(telemetry.local_target, self.pass_phase)
        };
        if !contact {
            self.contact_armed = true;
        }
        if suppress_spawn_contact_with_tuning(
            self.contact_armed,
            contact,
            estimate
                .relative_speed
                .max(relative_command_velocity.map(length).unwrap_or_default()),
            &self.tuning,
        ) && !predictive_return
            && !contact_ready
            && !source_ready
        {
            telemetry.decision = "spawn_contact".to_string();
            return Ok(telemetry);
        }

        telemetry.clash_ready = self.clash_ready(now, current_distance, clash_distance);
        if !activity.auto_parry {
            telemetry.decision = "disabled".to_string();
            return Ok(telemetry);
        }
        if !effective_local_target {
            telemetry.decision = "target_other".to_string();
            return Ok(telemetry);
        }
        let turn_lead = self.physical_turn_lead(
            now,
            ping_ms,
            render_fps,
            required_lead.max(command_required_lead),
        );
        let acknowledged_reentry = activity.external2_mode
            && self.cooldown_return_rearmed
            && self.pass_phase == PassPhase::Armed
            && telemetry.local_target
            && ball.snapshot_consistent
            && estimate.distinct_segments > 0
            && source_curve.valid
            && source_curve.sample_age_ms <= 80.0
            && conservative_tti.is_some_and(|time| time <= required_lead)
            && ball.command_velocity.is_some_and(|command| {
                command_homing_ready(command, estimate, geometry, required_lead)
            });
        let released_fury =
            self.cache.slashes_fury_terminal_seen || telemetry.slashes_fury_counter == Some(35);
        if (activity.external2_mode || released_fury)
            && (!predictive_return || released_fury)
            && !contact_ready
            // speed anticipation cannot turn an outward curve into an urgent contact.
            && !acknowledged_reentry
            && waiting_for_physical_turn(ball, estimate, geometry, turn_lead, released_fury)
        {
            telemetry.decision = "awaiting_physical_turn".to_string();
            return Ok(telemetry);
        }
        if estimate.observation_age_ms > stale_observation_limit(estimate, telemetry.local_target)
            && !contact_ready
            && command_tti.is_none()
            && !source_ready
        {
            telemetry.decision = "stale_observation".to_string();
            return Ok(telemetry);
        }
        let observed_hard_ready = prediction.inside
            || prediction.swept_contact
            || contact_ready
            || prediction
                .time_to_impact
                .is_some_and(|time| time <= required_lead)
            || targeted_tti.is_some_and(|time| time <= required_lead);
        let command_hard_ready =
            command_contact || command_tti.is_some_and(|time| time <= command_required_lead);
        let hard_ready = observed_hard_ready || command_hard_ready;
        let sparse_hard_inbound = estimate.distinct_segments >= 1
            && (prediction.inside || prediction.swept_contact || estimate.closing_high > 5.0);
        let homing_inbound = activity.external2_mode
            && ball.command_velocity.is_some_and(|command| {
                command_homing_ready(command, estimate, geometry, required_lead)
            });
        let command_inbound = (command_tti.is_some() && command_closing > 5.0) || homing_inbound;
        let physical_inbound = estimate.distinct_segments >= 1 && estimate.closing_high > 5.0;
        let turn_inbound = activity.external2_mode
            && estimate.distinct_segments >= 1
            && source_curve.valid
            && !source_curve.rejected
            && source_curve.sample_age_ms <= 80.0
            && source_curve.dot > 0.35
            && ball.command_velocity.is_some_and(|command| {
                [command, sub(command, estimate.player_velocity)]
                    .into_iter()
                    .all(|velocity| {
                        let radial = closing(estimate.relative, velocity);
                        radial > 5.0 && radial >= length(velocity) * 0.75
                    })
            });
        let inbound_ready = source_inbound || physical_inbound || command_inbound || turn_inbound;
        let actionable =
            contact || contact_ready || inbound_ready || (hard_ready && sparse_hard_inbound);
        if !actionable {
            telemetry.decision = "invalid_trajectory".to_string();
            return Ok(telemetry);
        }
        if !self.prepare_generation(&mut telemetry, settings, activity.humanizer) {
            return Ok(telemetry);
        }

        let relative_command_speed = relative_command_velocity.map(length).unwrap_or_default();
        let command_speed = ball.command_velocity.map(length).unwrap_or_default();
        let physical_speed = estimate
            .relative_speed
            .max(estimate.latest.speed)
            .max(relative_command_speed)
            .max(target_speed.unwrap_or_default());
        let acceleration =
            length(estimate.lateral_acceleration).max(estimate.closing_acceleration_high.abs());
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
            humanizer_active: activity.humanizer,
            humanizer_offset_studs: if activity.humanizer {
                self.humanizer_distance
            } else {
                0.0
            },
        });
        apply_timing(&mut telemetry, timing);
        let parry_deadline = if activity.external2_mode {
            accuracy_deadline(timing, settings.accuracy)
        } else {
            normal_deadline(timing)
        };
        telemetry.send_deadline_ms = Some(parry_deadline * 1_000.0);
        let accuracy_ready = external2_timing_ready(conservative_tti, timing, settings.accuracy);
        let deadline_ready = if activity.external2_mode {
            accuracy_ready
        } else {
            hard_ready
                || (activity.humanizer
                    && conservative_tti.is_some_and(|time| {
                        time.is_finite() && time >= 0.0 && time <= parry_deadline
                    }))
        };
        let ready = if activity.external2_mode {
            // a swept path proves trajectory, not current body contact.
            let immediate_contact = prediction.inside || contact_ready;
            external2_parry_ready(
                effective_local_target,
                deadline_ready,
                inbound_ready,
                immediate_contact,
            )
        } else {
            humanizer_source_ready(
                source_ready,
                activity.humanizer,
                conservative_tti.is_some(),
                deadline_ready,
            )
        };
        telemetry.trigger_distance = Some(source_trigger_distance);
        telemetry.hard_trigger_distance = Some(
            prediction
                .hard_distance
                .max(geometry.bounding_radius() + command_closing * command_required_lead),
        );
        telemetry.stationary_fallback =
            contact_ready && !estimate.incoming() && command_tti.is_none();
        let observed_relative = sub(ball.position, player.position.unwrap_or_default());
        let curve_deadline = if activity.humanizer {
            parry_deadline.max(required_lead)
        } else {
            required_lead
        };
        let physical_tti = source_curve
            .velocity
            .and_then(|velocity| geometry.ray_toi(observed_relative, velocity, curve_deadline));
        // a fast command cannot erase a much slower physical curve away.
        let reported_inbound = ball.reported_velocity_valid
            && closing(observed_relative, ball.reported_velocity) > 5.0
            && closing(
                observed_relative,
                sub(ball.reported_velocity, estimate.player_velocity),
            ) > 5.0;
        let reported_return = reported_inbound
            && geometry
                .ray_toi(
                    observed_relative,
                    sub(ball.reported_velocity, estimate.player_velocity),
                    parry_deadline,
                )
                .is_some();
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
                    || [command, sub(command, estimate.player_velocity)]
                        .into_iter()
                        .all(|velocity| {
                            closing(observed_relative, velocity) > 5.0
                                && geometry
                                    .ray_toi(observed_relative, velocity, parry_deadline)
                                    .is_some()
                        })
            });
        let curve_hold = source_curve.hold(
            settings.dot_protection,
            geometry.contains(observed_relative),
            physical_tti,
            curve_deadline,
        ) && !command_deadline;
        telemetry.curve_override = settings.dot_protection && source_curve.rejected && !curve_hold;
        if curve_hold {
            telemetry.decision = "curve_hold".to_string();
            return Ok(telemetry);
        }
        telemetry.would_fire = ready;
        if !ready {
            telemetry.decision = if !activity.external2_mode
                && source_ready
                && conservative_tti.is_some()
                && !deadline_ready
            {
                "before_parry_window"
            } else if activity.external2_mode && source_ready {
                "source_wait_timing"
            } else {
                "tracking"
            }
            .to_string();
            return Ok(telemetry);
        }
        if source_ready {
            telemetry.geometry_mode = "source_distance".to_string();
        }
        telemetry.timing_reason = if activity.external2_mode {
            if predictive_return {
                "external2_predicted_return"
            } else if accuracy_ready && !hard_ready {
                "external2_accuracy_deadline"
            } else {
                "external2_hard_deadline"
            }
        } else if activity.humanizer && !hard_ready {
            "humanized_deadline"
        } else {
            "source_distance"
        }
        .to_string();
        Ok(self.queue_intent(telemetry))
    }
}
