use super::*;

impl AutoParryEngine {
    pub(super) fn predict_estimate(&mut self, context: &mut EstimateTickContext<'_>) -> EstimatePrediction {

        let EstimateTickContext {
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
            game_fps,
            contact_ready,
            source_curve,
            source_trigger_distance,
            contact_radius,
            command_speed,
            ..
        } = *context;
        let telemetry = &mut context.telemetry;

        let relative_command_velocity = ball.command_velocity.map(|velocity| sub(velocity, estimate.player_velocity));
        let command_closing = relative_command_velocity
            .map(|velocity| closing(command_relative, velocity).max(0.0))
            .unwrap_or_default();
        let lag_ball_compensated = command_projected || lag_ball_motion(estimate, telemetry.local_target);
        let target_speed = target_speed_evidence(estimate, relative_command_velocity);
        let lead_speed = target_speed
            .unwrap_or_else(|| estimate.relative_speed.max(estimate.latest.speed).max(estimate.derived_speed));
        let curve_multiplier = if activity.external2_mode {
            source_distance_multiplier
        } else {
            self.ensure_curve_multiplier(settings, activity.randomized_curve_multiplier)
        };

        let base_required_lead = self.latency.required_lead_with_tuning(
            now,
            ping_ms,
            game_fps,
            estimate.observation_age_ms,
            lag_ball_compensated,
            &self.tuning,
        );
        let lead_raw_ms = self.latency.last_raw_lead_ms;
        let lead_floor_ms = self.latency.last_floor_ms;
        let base_command_required_lead =
            self.latency.required_lead_with_tuning(now, ping_ms, game_fps, 0.0, command_projected, &self.tuning);
        let command_lead_raw_ms = self.latency.last_raw_lead_ms;
        let command_lead_floor_ms = self.latency.last_floor_ms;

        let close_clash_bonus = close_clash_lead_bonus_with_tuning(
            activity.closest_player_distance,
            estimate.relative_speed.max(estimate.latest.speed).max(command_speed),
            &self.tuning,
        );
        let direct_geometry = fallback_geometry(player.fallback_radius, ball.radius, 2.0);
        let direct_return = telemetry.local_target
            && estimate.distinct_segments >= 2
            && source_curve.valid
            && !source_curve.rejected
            && source_curve.sample_age_ms <= 80.0
            && source_curve.dot >= 0.85
            && source_curve
                .velocity
                .is_some_and(|velocity| direct_geometry.ray_toi(estimate.relative, velocity, 0.750).is_some())
            && relative_command_velocity.is_some_and(|velocity| {
                closing(command_relative, velocity) > 5.0
                    && (direct_geometry.ray_toi(command_relative, velocity, 0.280).is_some()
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
            (base_command_required_lead + responsive_bonus).min(self.tuning.maximum_lead_ms / 1_000.0)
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

        let margin = (0.25 + estimate.sigma_velocity * required_lead.max(command_required_lead)).clamp(0.25, 2.0);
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
                .and_then(|(rotation, size)| CollisionGeometry::obb(rotation, size, ball.radius, margin))
                .map(|geometry| (geometry, "obb"))
                .unwrap_or_else(|| (fallback_geometry(player.fallback_radius, ball.radius, margin), "sphere_fallback"))
        } else {
            (fallback_geometry(player.fallback_radius, ball.radius, margin), "sphere_fallback")
        };

        let mut curve_estimate = estimate;
        curve_estimate.lateral_acceleration = scale(curve_estimate.lateral_acceleration, curve_multiplier);
        let prediction = physics::predict(curve_estimate, geometry, required_lead);
        let targeted_tti = telemetry
            .local_target
            .then(|| targeted_time_to_impact(estimate, relative_command_velocity, geometry))
            .flatten();
        let confirmed_homing_tti = (activity.external2_mode
            && telemetry.local_target
            && ball.snapshot_consistent
            && !self.cache.fury_release_recent(now)
            && source_curve.valid
            && !source_curve.rejected)
            .then(|| {
                confirmed_homing_time(
                    estimate,
                    relative_command_velocity,
                    geometry,
                    source_curve.dot,
                    source_curve.sample_age_ms,
                )
            })
            .flatten();
        let targeted_tti = earliest_time(targeted_tti, confirmed_homing_tti);
        let measured_return_tti = (activity.external2_mode
            && telemetry.local_target
            && ball.snapshot_consistent
            && !self.cache.fury_release_recent(now))
        .then(|| measured_return_time(estimate, source_curve, geometry))
        .flatten();
        // current player velocity is not a safe long-horizon escape guarantee.
        let stationary_targeted_tti = (telemetry.local_target
            && ball.snapshot_consistent
            && estimate.distinct_segments >= 2
            && source_curve.valid
            && source_curve.curved
            && !source_curve.rejected
            && source_curve.dot >= 0.7
            && closing(estimate.relative, estimate.player_velocity) >= 10.0
            && ball.command_velocity.is_some_and(|command| {
                valid_vec(command)
                    && length(command) >= 5.0
                    && closing(estimate.relative, command) >= length(command) * 0.75
            }))
        .then(|| targeted_time_to_impact(estimate, ball.command_velocity, geometry))
        .flatten();
        let command_tti = command_time_to_impact(command_relative, relative_command_velocity, geometry);
        // a confirmed homing curve can reach the game's contact zone before its tangent hits the obb.
        let curved_contact_tti = (activity.external2_mode
            && telemetry.local_target
            && ball.snapshot_consistent
            && estimate.distinct_segments >= 2
            && estimate.observation_age_ms <= 35.0
            && estimate.confidence >= 0.6
            && estimate.closing_high >= 25.0
            && source_curve.valid
            && source_curve.curved
            && source_curve.rejected
            && source_curve.sample_age_ms <= 25.0
            && source_curve.dot >= 0.2
            && ball.command_velocity.is_some_and(|command| {

                let speed = length(command);
                speed >= 25.0 && closing(estimate.relative, command) >= speed * 0.9

            }))
        .then(|| {
            curved_contact_time(
                estimate.relative,
                ball.command_velocity,
                relative_command_velocity,
                contact_radius,
                source_curve.dot,
            )
        })
        .flatten();
        let trajectory_tti = earliest_time(
            earliest_time(earliest_time(prediction.time_to_impact, targeted_tti), stationary_targeted_tti),
            command_tti,
        );
        let mut conservative_tti =
            earliest_time(earliest_time(trajectory_tti, curved_contact_tti), measured_return_tti);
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
        telemetry.physical_tti_ms = prediction.time_to_impact.map(|time| time * 1_000.0);
        telemetry.stopped_player_tti_ms = stationary_targeted_tti.map(|time| time * 1_000.0);
        telemetry.curve_score = Some(source_curve.score);
        telemetry.predicted_miss = prediction.predicted_miss.is_finite().then_some(prediction.predicted_miss);
        telemetry.trigger_distance = Some(source_trigger_distance);
        telemetry.hard_trigger_distance = telemetry.trigger_distance;
        telemetry.observation_age_ms = Some(estimate.observation_age_ms);
        telemetry.replication_interval_ms = Some(estimate.replication_interval_ms);
        telemetry.lag_ball_compensated = lag_ball_compensated;
        telemetry.motion_confidence = Some(estimate.confidence);
        telemetry.required_lead_ms = Some(required_lead.max(command_required_lead) * 1_000.0);
        telemetry.lead_raw_ms = lead_raw_ms;
        telemetry.command_lead_raw_ms = command_lead_raw_ms;
        telemetry.lead_floor_ms = lead_floor_ms.into_iter().chain(command_lead_floor_ms).reduce(f32::max);
        telemetry.lead_floor_active = Some(
            lead_raw_ms.zip(lead_floor_ms).is_some_and(|(raw, floor)| raw < floor)
                || command_lead_raw_ms.zip(command_lead_floor_ms).is_some_and(|(raw, floor)| raw < floor),
        );
        telemetry.geometry_mode = if targeted_tti.is_some_and(|targeted| {
            prediction.time_to_impact.is_none_or(|predicted| targeted < predicted)
                && command_tti.is_none_or(|command| targeted < command)
        }) {
            format!("{geometry_mode}_target_homing")
        } else if command_projected && command_tti.is_some() {
            format!("{geometry_mode}_command")
        } else {
            geometry_mode.to_string()
        };
        if curved_contact_tti.is_some_and(|contact| trajectory_tti.is_none_or(|trajectory| contact < trajectory)) {
            telemetry.geometry_mode = "curved_target_contact".to_string();
        }
        if contact_ready {

            telemetry.geometry_mode = "target_contact".to_string();
            telemetry.trigger_distance = Some(contact_radius);
            telemetry.hard_trigger_distance = Some(contact_radius);

        }
        telemetry.swept_contact = prediction.swept_contact;
        telemetry.current_contact = prediction.inside || contact_ready;
        let command_contact = geometry.contains(command_relative);
        let contact = prediction.inside || command_contact;
        let effective_closing =
            estimate.closing_high.max(command_closing).max(target_speed.unwrap_or_default()).max(0.0);
        let predictive_return = activity.external2_mode
            && self.sync_predictive_return(
                ball,
                &player.name,
                estimate,
                source_curve,
                geometry,
                activity.closest_player_distance,
                required_lead.max(command_required_lead),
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

        EstimatePrediction {
            relative_command_velocity,
            command_closing,
            lag_ball_compensated,
            target_speed,
            lead_speed,
            responsive_bonus,
            required_lead,
            command_required_lead,
            geometry,
            prediction: ContactPrediction {
                time_to_impact: prediction.time_to_impact,
                inside: prediction.inside,
                hard_distance: prediction.hard_distance,
            },
            targeted_tti,
            measured_return_tti,
            command_tti,
            curved_contact_tti,
            conservative_tti,
            clash_distance,
            command_contact,
            contact,
            effective_closing,
            predictive_return,
        }

    }
}

pub(super) fn curved_contact_time(
    relative: Vec3,
    command_velocity: Option<Vec3>,
    relative_command_velocity: Option<Vec3>,
    radius: f32,
    curve_dot: f32,
) -> Option<f32> {

    let contact = CollisionGeometry::sphere(radius);
    earliest_time(
        command_velocity.and_then(|velocity| contact.ray_toi(relative, velocity, 0.280)),
        relative_command_velocity.and_then(|velocity| contact.ray_toi(relative, velocity, 0.280)),
    )
    .map(|time| time + (1.0 - curve_dot).clamp(0.0, 1.0) * 0.100)
    .filter(|time| time.is_finite() && *time <= 0.280)

}
