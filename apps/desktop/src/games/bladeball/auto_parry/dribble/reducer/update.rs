use super::*;

impl DribbleReducer {
    pub(crate) fn update(&mut self, observation: DribbleObservation<'_>, config: DribbleConfig) -> DribbleAssessment {

        self.observed_sequence = self.observed_sequence.wrapping_add(1).max(1);
        let previous_scope = self.scope;
        let scope_changed = previous_scope != Some(observation.scope);
        let character_changed = previous_scope.is_none_or(|scope| scope.local_model != observation.scope.local_model);
        let mode_changed = self.support_mode != config.support_mode;

        if character_changed || mode_changed {

            self.scope = Some(observation.scope);
            self.last = None;
            self.phase = DribbleMotionPhase::Unknown;
            self.observation_revision = 0;
            self.clear_trigger();
            self.ability_key_down = false;
            self.ability_active = false;
            self.ability_state_known = false;
            self.support_mode = config.support_mode;

        } else if scope_changed {

            self.scope = Some(observation.scope);
            self.last = None;
            self.phase = DribbleMotionPhase::Unknown;
            self.observation_revision = 0;

        }

        let ability_name = observation.ability_name.map(str::trim).filter(|value| !value.is_empty());

        if self.ability_name.as_deref() != ability_name {

            self.clear_trigger();
            self.ability_name = ability_name.map(str::to_string);
            self.ability_key = ability_name.map(normalize_ability_name);
            self.ability_policy = AbilityTakeoverPolicy::from_name(ability_name);

        }

        if self.trigger_phase == DribbleTriggerPhase::ReturnReady && (scope_changed || !observation.local_target) {
            self.clear_trigger();
        }

        let key_pressed = observation.ability_key_down && !self.ability_key_down;
        let ability_started = self.ability_state_known
            && observation.ability_state_known
            && observation.ability_active
            && !self.ability_active;
        let ability_ready_again = self.ability_state_known
            && observation.ability_state_known
            && !observation.ability_active
            && self.ability_active;

        self.ability_key_down = observation.ability_key_down;
        self.ability_active = observation.ability_active;
        self.ability_state_known = observation.ability_state_known;

        if config.support_mode == DribbleSupportMode::Disabled {

            self.scope = Some(observation.scope);
            self.last = None;
            self.phase = DribbleMotionPhase::Unknown;
            self.clear_trigger();
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::NoOpinion,
                "disabled",
                None,
                None,
                None,
                observation.partial_read,
                observation.discontinuity,
            );

        }

        let watches = self.ability_policy.watches();
        let hold_limit = match self.ability_policy {

            AbilityTakeoverPolicy::Adaptive => config.ball_control_hold_limit,
            AbilityTakeoverPolicy::SelfDeflect => config.self_deflect_hold_limit,
            AbilityTakeoverPolicy::BallControl => config.ball_control_hold_limit,
            _ => Duration::ZERO,

        };

        if matches!(self.trigger_phase, DribbleTriggerPhase::Holding | DribbleTriggerPhase::ReturnReady)
            && self.trigger_started_at.is_some_and(|started| {
                observation.observed_at.checked_duration_since(started).is_some_and(|elapsed| elapsed > hold_limit)
            })
        {
            self.clear_trigger();
        }

        if self.trigger_phase == DribbleTriggerPhase::Observing
            && self.trigger_started_at.is_some_and(|started| {
                observation
                    .observed_at
                    .checked_duration_since(started)
                    .is_none_or(|elapsed| elapsed > config.adaptive_confirmation_window)
            })
        {
            self.clear_trigger();
        }

        if config.support_mode != DribbleSupportMode::HeuristicOnly
            || !observation.input_allowed
            || !watches
            || !observation.ability_state_known
            || ability_ready_again
            || (self.trigger_phase != DribbleTriggerPhase::Idle
                && !observation.local_target
                && !self.keeps_target_handoff())
        {
            self.clear_trigger();
        } else if ability_started && (observation.local_target || self.keeps_target_handoff()) {
            if self.ability_policy == AbilityTakeoverPolicy::Adaptive {
                self.observe_trigger(observation.observed_at);
            } else {

                self.confirm_trigger(observation.observed_at);
                self.trigger_outbound_seen = !observation.local_target;

            }
        } else if key_pressed && observation.ability_ready && (observation.local_target || self.keeps_target_handoff())
        {

            self.trigger_started_at = Some(observation.observed_at);
            self.trigger_outbound_seen = !observation.local_target;
            self.trigger_phase = if self.ability_policy == AbilityTakeoverPolicy::Adaptive {
                DribbleTriggerPhase::Observing
            } else if observation.ability_active || self.confirms_on_ready_press() {
                DribbleTriggerPhase::Holding
            } else {
                DribbleTriggerPhase::Pending
            };

        } else if self.trigger_phase == DribbleTriggerPhase::Pending {
            if observation.ability_active {
                self.confirm_trigger(observation.observed_at);
            } else if self.trigger_started_at.is_some_and(|started| {
                observation
                    .observed_at
                    .checked_duration_since(started)
                    .is_some_and(|elapsed| elapsed > config.trigger_confirmation_window)
            }) {
                self.clear_trigger();
            }
        }

        let target_hash = observation.target.filter(|value| !value.is_empty()).map(target_hash);
        let stored = StoredObservation {
            observed_at: observation.observed_at,
            ball_position: observation.ball_position,
            local_position: observation.local_position,
            target_hash,
        };
        let invalid = !observation.snapshot_consistent
            || observation.partial_read
            || observation.discontinuity
            || !finite_vec(observation.ball_position)
            || !finite_vec(observation.local_position)
            || observation.measured_velocity.is_some_and(|value| !finite_vec(value));

        if invalid {

            self.consume_return();
            self.phase = DribbleMotionPhase::Unknown;
            self.last = None;
            self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::InvalidateStalePrediction,
                "partial_or_discontinuous",
                None,
                None,
                None,
                observation.partial_read,
                observation.discontinuity,
            );

        }

        let Some(previous) = self.last.replace(stored) else {

            self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::NoOpinion,
                "first_observation",
                None,
                None,
                None,
                false,
                false,
            );

        };

        let Some(elapsed) = observation.observed_at.checked_duration_since(previous.observed_at) else {

            self.phase = DribbleMotionPhase::Unknown;
            self.last = Some(previous);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::InvalidateStalePrediction,
                "clock_reversed",
                None,
                None,
                None,
                false,
                true,
            );

        };

        if elapsed.is_zero() || elapsed > config.maximum_gap {

            self.phase = DribbleMotionPhase::Unknown;
            self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::InvalidateStalePrediction,
                "sampling_gap",
                None,
                None,
                None,
                false,
                true,
            );

        }

        let ball_delta = vec_sub(observation.ball_position, previous.ball_position);
        let local_delta = vec_sub(observation.local_position, previous.local_position);
        let relative_delta = vec_sub(ball_delta, local_delta);
        let target_changed = previous.target_hash != target_hash;
        let seconds = elapsed.as_secs_f32();
        let position_velocity = vec_scale(ball_delta, 1.0 / seconds);
        let local_velocity = vec_scale(local_delta, 1.0 / seconds);
        let relative_velocity = vec_scale(relative_delta, 1.0 / seconds);
        let relative = vec_sub(observation.ball_position, observation.local_position);
        let previous_relative = vec_sub(previous.ball_position, previous.local_position);

        let position_speed = vec_length(position_velocity);
        let measured_speed = observation.measured_velocity.map(vec_length).unwrap_or(position_speed);
        let adaptive_capture = self.trigger_phase == DribbleTriggerPhase::Observing
            && self.ability_policy == AbilityTakeoverPolicy::Adaptive
            && observation.ability_active
            && observation.local_target
            && vec_length(relative) <= config.adaptive_capture_distance
            && measured_speed <= config.adaptive_capture_speed
            && position_speed <= config.adaptive_capture_speed;

        if adaptive_capture {
            self.confirm_trigger(observation.observed_at);
        }

        if vec_length(ball_delta) < config.minimum_displacement
            && vec_length(relative_delta) < config.minimum_displacement
            && !target_changed
        {

            self.last = Some(previous);
            return self.assessment(
                observation.scope.ball_generation,
                config.support_mode,
                DribbleRecommendation::NoOpinion,
                "repeated_sample",
                None,
                None,
                None,
                false,
                false,
            );

        }

        self.observation_revision = self.observation_revision.wrapping_add(1).max(1);
        let distance_delta = vec_length(relative) - vec_length(previous_relative);
        let closing_speed = radial_closing(relative, relative_velocity);
        let previous_phase = self.phase;
        self.phase = if distance_delta > config.minimum_displacement {
            DribbleMotionPhase::OutboundCandidate
        } else if distance_delta < -config.minimum_displacement
            && previous_phase == DribbleMotionPhase::OutboundCandidate
        {
            DribbleMotionPhase::ReturningCandidate
        } else if observation.local_target
            && distance_delta < -config.minimum_displacement
            && closing_speed >= config.minimum_closing_speed
        {
            DribbleMotionPhase::LocalThreatCandidate
        } else {
            DribbleMotionPhase::Ordinary
        };

        if self.trigger_phase == DribbleTriggerPhase::Observing
            && self.ability_policy == AbilityTakeoverPolicy::Adaptive
            && observation.ability_active
            && (self.phase == DribbleMotionPhase::OutboundCandidate || (target_changed && !observation.local_target))
        {

            self.confirm_trigger(observation.observed_at);
            self.trigger_outbound_seen = true;

        }

        if self.trigger_phase == DribbleTriggerPhase::Holding {
            if self.phase == DribbleMotionPhase::OutboundCandidate {
                self.trigger_outbound_seen = true;
            } else if self.releases_on_return()
                && observation.local_target
                && self.trigger_outbound_seen
                && matches!(
                    self.phase,
                    DribbleMotionPhase::ReturningCandidate
                        | DribbleMotionPhase::LocalThreatCandidate
                )
            {
                self.trigger_phase = DribbleTriggerPhase::ReturnReady;
            } else if self.ability_policy == AbilityTakeoverPolicy::SelfDeflect
                && !self.keeps_target_handoff()
                && ((self.phase == DribbleMotionPhase::ReturningCandidate && self.trigger_outbound_seen)
                    || (self.phase == DribbleMotionPhase::LocalThreatCandidate
                        && (self.trigger_outbound_seen
                            || self.trigger_started_at.is_some_and(|started| {
                                observation
                                    .observed_at
                                    .checked_duration_since(started)
                                    .is_some_and(|elapsed| {
                                        elapsed >= config.trigger_confirmation_window
                                    })
                            }))))
            {
                self.trigger_phase = DribbleTriggerPhase::ReturnReady;
            }
        }

        let (recommendation, reason_code) = if target_changed {
            (DribbleRecommendation::InvalidateStalePrediction, "target_changed")
        } else if self.phase == DribbleMotionPhase::ReturningCandidate {
            (DribbleRecommendation::ReevaluateNow, "relative_return_observed")
        } else if self.phase == DribbleMotionPhase::LocalThreatCandidate {
            (DribbleRecommendation::ReevaluateNow, "local_threat_observed")
        } else {
            (DribbleRecommendation::NoOpinion, "motion_observed")
        };

        self.assessment(
            observation.scope.ball_generation,
            config.support_mode,
            recommendation,
            reason_code,
            Some(position_velocity),
            Some(local_velocity),
            Some(elapsed.as_secs_f32() * 1_000.0),
            false,
            false,
        )

    }
}
