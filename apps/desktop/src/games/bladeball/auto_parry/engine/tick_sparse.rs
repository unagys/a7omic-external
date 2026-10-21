use super::*;

pub(super) struct SparseTickContext<'a> {
    pub(super) telemetry: BallTelemetryDto,
    pub(super) ball: &'a BallState,
    pub(super) player: &'a PlayerState,

    pub(super) command_relative: Vec3,
    pub(super) command_projected: bool,
    pub(super) current_relative: Vec3,
    pub(super) current_distance: f32,

    pub(super) source_velocity: Vec3,
    pub(super) source_velocity_valid: bool,
    pub(super) source_speed: f32,
    pub(super) source_inbound: bool,

    pub(super) settings: &'a AutoParrySettings,
    pub(super) activity: FeatureActivity,
    pub(super) now: Instant,
    pub(super) ping_ms: Option<f32>,
    pub(super) game_fps: Option<f32>,

    pub(super) contact_ready: bool,
    pub(super) source_curve: CurveResult,
    pub(super) source_ready: bool,
    pub(super) source_trigger_distance: f32,

    pub(super) observation_age_ms: f32,
    pub(super) clash_distance: f32,
    pub(super) command_speed: f32,
}

impl AutoParryEngine {
    pub(super) fn tick_sparse(&mut self, context: SparseTickContext<'_>) -> Result<BallTelemetryDto, String> {

        let SparseTickContext {
            mut telemetry,
            ball,
            player,
            command_relative,
            command_projected,
            current_relative,
            current_distance,
            source_velocity,
            source_velocity_valid,
            source_speed,
            source_inbound,
            settings,
            activity,
            now,
            ping_ms,
            game_fps,
            contact_ready,
            source_curve,
            source_ready,
            source_trigger_distance,
            observation_age_ms,
            clash_distance,
            command_speed,
        } = context;

        telemetry.pass_generation = self.pass_generation;
        telemetry.pass_phase = self.pass_phase.as_str().to_string();
        telemetry.target_state = effective_target_state(telemetry.local_target, self.pass_phase);
        telemetry.distance = Some(current_distance);
        telemetry.observation_age_ms = Some(observation_age_ms);
        telemetry.trigger_distance = Some(source_trigger_distance);
        telemetry.hard_trigger_distance = telemetry.trigger_distance;
        telemetry.lag_ball_compensated = command_projected;

        let command_geometry = fallback_geometry(player.fallback_radius, ball.radius, 0.5);
        telemetry.current_contact = contact_ready || command_geometry.contains(current_relative);
        let command_tti = command_time_to_impact(command_relative, ball.command_velocity, command_geometry);
        let source_tti = command_time_to_impact(
            current_relative,
            source_velocity_valid.then_some(source_velocity),
            command_geometry,
        );

        // a repeated sample must not restart a proven straight ray's travel time.
        let source_age_ms = if activity.external2_mode
            && telemetry.local_target
            && ball.snapshot_consistent
            && !self.cache.fury_release_recent(now)
            && source_curve.valid
            && !source_curve.curved
            && !source_curve.rejected
            && source_curve.dot >= 0.95
            && (0.0..=80.0).contains(&source_curve.sample_age_ms)
            && (0.0..=80.0).contains(&observation_age_ms)
        {
            observation_age_ms.min(source_curve.sample_age_ms)
        } else {
            0.0
        };
        let source_tti = source_tti.map(|time| (time - source_age_ms / 1_000.0).max(0.0));
        telemetry.source_age_compensation_ms = Some(source_age_ms);
        let conservative_tti = earliest_time(source_tti, command_tti);

        let base_required_lead =
            self.latency.required_lead_with_tuning(now, ping_ms, game_fps, 0.0, command_projected, &self.tuning);
        telemetry.lead_raw_ms = self.latency.last_raw_lead_ms;
        telemetry.lead_floor_ms = self.latency.last_floor_ms;
        telemetry.lead_floor_active =
            Some(telemetry.lead_raw_ms.zip(telemetry.lead_floor_ms).is_some_and(|(raw, floor)| raw < floor));

        let close_clash_bonus = close_clash_lead_bonus_with_tuning(
            activity.closest_player_distance,
            command_speed.max(source_speed),
            &self.tuning,
        );
        let required_lead = if activity.external2_mode {
            // speed already shortens time to impact.
            base_required_lead
        } else {
            speed_required_lead_with_tuning(
                base_required_lead + close_clash_bonus,
                command_speed.max(source_speed),
                command_projected,
                &self.tuning,
            )
        };

        let command_closing = ball
            .command_velocity
            .map(|velocity| closing(command_relative, velocity).max(0.0))
            .unwrap_or_default();
        let source_closing = if source_velocity_valid {
            closing(current_relative, source_velocity).max(0.0)
        } else {
            0.0
        };
        let effective_closing = command_closing.max(source_closing);
        let command_inbound = command_tti.is_some() && command_closing > 5.0;
        let inbound_ready = source_inbound || command_inbound;
        telemetry.clash_ready = self.clash_ready(now, current_distance, clash_distance);

        let timing = timing::evaluate(TimingContext {
            hard_lead: required_lead,
            closing_speed: effective_closing,
            physical_speed: command_speed.max(source_speed),
            acceleration: 0.0,
            observation_age_ms,
            replication_interval_ms: 0.0,
            confidence: if conservative_tti.is_some() { 0.35 } else { 0.0 },
            derived_speed: 0.0,
            command_speed,
            lag_ball: command_projected,
            clash: telemetry.clash_ready,
            geometry_radius: command_geometry.bounding_radius(),
            ping_ms,
            humanizer_active: activity.humanizer && !settings.multiplier_timing,
            humanizer_offset_studs: if activity.humanizer && !settings.multiplier_timing {
                self.humanizer_distance
            } else {
                0.0
            },
            proximity_lead: 0.0,
        });
        let _stationary_contact_radius = timing.stationary_contact_radius;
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
        let released_fury = self.cache.fury_release_recent(now);
        let requested_deadline = parry_deadline;
        let parry_deadline = if released_fury {
            fury_return_deadline(
                parry_deadline,
                timing.hard_lead,
                source_velocity_valid.then(|| length(source_velocity)).unwrap_or_default(),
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

        let mandatory = self.mandatory_deadline(
            &mut telemetry,
            ball,
            player,
            None,
            command_geometry,
            timing.hard_lead,
            activity,
            now,
        );
        let hard_ready = contact_ready || conservative_tti.is_some_and(|time| time <= required_lead);
        let accuracy_ready = (settings.multiplier_timing
            || (activity.external2_mode && external2_timing_ready(conservative_tti, timing, settings.accuracy)))
            && conservative_tti.is_some_and(|time| time <= parry_deadline);
        let deadline_ready = if activity.external2_mode {
            accuracy_ready
        } else {
            hard_ready
                || ((activity.humanizer || settings.multiplier_timing)
                    && conservative_tti.is_some_and(|time| time.is_finite() && time >= 0.0 && time <= parry_deadline))
        };
        let ready = if settings.multiplier_timing {
            external2_parry_ready(telemetry.local_target, deadline_ready, inbound_ready, contact_ready)
        } else if activity.external2_mode {
            external2_parry_ready(telemetry.local_target, deadline_ready, inbound_ready, contact_ready)
        } else {
            // sparse inbound rays use the same deadline as the measured path.
            external2_parry_ready(telemetry.local_target, hard_ready, inbound_ready, contact_ready)
                || humanizer_source_ready(source_ready, activity.humanizer, conservative_tti.is_some(), deadline_ready)
        };

        let ready = ready || mandatory;
        telemetry.deadline_ready = Some(deadline_ready || mandatory);
        telemetry.timing_candidate = Some(ready);
        telemetry.trigger_distance = Some(if settings.multiplier_timing {
            command_geometry.bounding_radius() + effective_closing * parry_deadline
        } else {
            source_trigger_distance
        });
        telemetry.hard_trigger_distance = telemetry.trigger_distance;
        telemetry.conservative_tti_ms = conservative_tti.map(|time| time * 1_000.0);
        telemetry.time_to_impact_ms = telemetry.conservative_tti_ms;
        telemetry.closing_speed = Some(effective_closing);
        telemetry.humanizer_offset_studs = activity.humanizer.then_some(self.humanizer_distance);

        if conservative_tti.is_some() {

            telemetry.geometry_mode =
                if source_tti.is_some_and(|source| command_tti.is_none_or(|command| source <= command)) {
                    "source_ray"
                } else if command_projected {
                    "command_projected"
                } else {
                    "command"
                }
                .to_string();
            telemetry.hard_trigger_distance =
                Some(command_geometry.bounding_radius() + effective_closing * timing.hard_lead);
            if !settings.multiplier_timing {
                telemetry.trigger_distance = Some(
                    source_trigger_distance
                        .max(command_geometry.bounding_radius() + effective_closing * timing.preferred_lead),
                );
            }

        }

        self.recover_unaccepted_pass(
            activity.external2_mode,
            !activity.external2_mode || (telemetry.snapshot_consistent && activity.input_allowed),
            telemetry.local_target,
            current_distance,
            effective_closing,
            contact_ready,
            conservative_tti,
            now,
        );
        telemetry.pass_phase = self.pass_phase.as_str().to_string();
        telemetry.target_state = effective_target_state(telemetry.local_target, self.pass_phase);

        let observed_relative = sub(ball.position, player.position.unwrap_or_default());
        let physical_tti = source_curve
            .velocity
            .and_then(|velocity| command_geometry.ray_toi(observed_relative, velocity, parry_deadline));
        let observed_contact = command_geometry.contains(observed_relative);
        let curve_hold =
            !mandatory && source_curve.hold(settings.dot_protection, observed_contact, physical_tti, parry_deadline);
        telemetry.curve_hold = Some(curve_hold);

        if activity.assist {

            // sparse command samples cannot establish a measured incoming trajectory.
            telemetry.timing_candidate = Some(false);
            telemetry.would_fire = false;
            telemetry.decision = "assist_motion_unknown".to_string();
            return Ok(telemetry);

        }

        telemetry.curve_override = settings.dot_protection && source_curve.rejected && !curve_hold;
        telemetry.curve_override_reason = telemetry.curve_override.then(|| {
            if mandatory {
                "mandatory_deadline"
            } else if observed_contact {
                "observed_contact"
            } else {
                "fresh_physical_ray"
            }
            .to_string()
        });

        if curve_hold {

            telemetry.decision = "curve_hold".to_string();
            return Ok(telemetry);

        }

        if ready {

            if source_ready && !settings.multiplier_timing {
                telemetry.geometry_mode = "source_distance".to_string();
            }
            telemetry.stationary_fallback = source_speed.max(command_speed) < 0.001;
            telemetry.timing_reason = if mandatory {
                "mandatory_deadline"
            } else if settings.multiplier_timing {
                "multiplier_deadline"
            } else if activity.external2_mode {
                if source_ready {
                    "external2_source_distance"
                } else if accuracy_ready && !hard_ready {
                    "external2_accuracy_deadline"
                } else {
                    "external2_hard_deadline"
                }
            } else if !source_ready && hard_ready {
                "hard_deadline"
            } else {
                "source_distance"
            }
            .to_string();
            telemetry.would_fire = true;
            if !activity.auto_parry {

                telemetry.decision = "disabled".to_string();
                return Ok(telemetry);

            }
            if !self.prepare_generation(&mut telemetry, settings, activity.humanizer) {
                return Ok(telemetry);
            }
            return Ok(self.queue_intent(telemetry));

        }

        telemetry.decision = if settings.multiplier_timing && conservative_tti.is_some() && !deadline_ready {
            "before_multiplier_window"
        } else if !activity.external2_mode && source_ready && conservative_tti.is_some() && !hard_ready {
            "before_parry_window"
        } else if activity.external2_mode && source_ready {
            "source_wait_timing"
        } else {
            "source_tracking"
        }
        .to_string();
        Ok(telemetry)

    }
}
