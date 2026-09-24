use super::*;

impl AutoParryEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn recover_unaccepted_pass(
        &mut self,
        external2_mode: bool,
        context_valid: bool,
        local_target: bool,
        distance: f32,
        closing_speed: f32,
        contact: bool,
        time_to_impact: Option<f32>,
        now: Instant,
    ) -> bool {
        if external2_mode {
            if self.pass_phase == PassPhase::OutboundProof {
                return false;
            }
            if !context_valid || !local_target {
                if matches!(
                    self.input_ack_state,
                    InputAckState::PendingPrimary
                        | InputAckState::PendingRescue
                        | InputAckState::RetryReady
                        | InputAckState::PendingRetry
                ) {
                    self.input_ack_state = InputAckState::Cancelled;
                }
                return false;
            }
            // a delayed response does not prove that submitted input was rejected.
            return false;
        }
        if !local_target
            || !matches!(
                self.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof
            )
            || self.fired_generation != Some(self.pass_generation)
            || if external2_mode {
                !self.block_cooldown_known || self.block_cooldown_active
            } else {
                self.block_cooldown_active
            }
            || self.unaccepted_retries >= self.recovery_retry_limit
            || !distance.is_finite()
            || !closing_speed.is_finite()
        {
            return false;
        }
        if self.last_action_sequence.is_some() {
            self.input_ack_reason = "submitted_primary_response_unknown";
            return false;
        }
        let Some(action_at) = self.last_action_at else {
            return false;
        };
        let Some(committed_distance) = self.committed_distance.filter(|value| value.is_finite())
        else {
            return false;
        };
        if (!external2_mode && !self.tuning.recovery_enabled)
            || committed_distance <= self.tuning.recovery_distance
        {
            return false;
        }
        let elapsed = now.checked_duration_since(action_at).unwrap_or_default();
        let lost_distance = committed_distance - distance;
        let required_loss = (committed_distance * 0.12).clamp(1.0, 3.0);
        let inbound = closing_speed >= 5.0 && lost_distance >= required_loss;
        if !inbound {
            // distance jitter is not departure or a rejected primary input.
            return false;
        }
        let recovery_deadline_ms = if external2_mode {
            __EXTERNAL2_RECOVERY_DEADLINE_MS
        } else {
            self.tuning.recovery_deadline_ms
        };
        let hard_deadline = time_to_impact
            .is_some_and(|time| time.is_finite() && time * 1_000.0 <= recovery_deadline_ms);
        let urgent = contact || hard_deadline || distance <= self.tuning.recovery_distance;
        if external2_mode && !urgent {
            return false;
        }
        let crossed_recovery_band = distance <= (committed_distance * 0.72).max(6.0);
        let delay_ready = if urgent {
            let delay_ms = if external2_mode {
                __EXTERNAL2_ACK_DELAY_MS
            } else {
                self.tuning.recovery_delay_ms
            };
            elapsed >= Duration::from_millis(u64::from(delay_ms))
        } else {
            elapsed >= Duration::from_millis(u64::from(self.tuning.recovery_normal_delay_ms))
                && crossed_recovery_band
        };
        if !delay_ready {
            return false;
        }

        self.fired_generation = None;
        self.suppressed_generation = None;
        self.pass_phase = PassPhase::Armed;
        self.pass_min_distance = Some(distance);
        self.unaccepted_retries = self.unaccepted_retries.saturating_add(1);
        if external2_mode {
            self.input_ack_state = InputAckState::RetryReady;
        }
        true
    }

    pub(crate) fn sync_stationary_target(
        &mut self,
        local_target: bool,
        target_ready: bool,
        distance: f32,
        _now: Instant,
    ) {
        if !local_target {
            return;
        }
        if local_target && self.pass_phase == PassPhase::Tracking && target_ready {
            self.pass_phase = PassPhase::Armed;
            self.armed_inbound_seen = true;
            self.pass_min_distance = Some(distance);
        }
    }

    pub(crate) fn ensure_generation(
        &mut self,
        settings: &AutoParrySettings,
        humanizer_active: bool,
    ) {
        if self.accuracy_chance.is_some() {
            return;
        }
        self.accuracy_chance = Some(source_logic::legacy_accuracy_percent(settings.accuracy));
        self.accuracy_roll = None;
        self.humanizer_distance = if humanizer_active {
            let minimum = settings.humanizer_distance_min as f32;
            let maximum = settings.humanizer_distance_max as f32;
            let low = minimum.min(maximum);
            let high = minimum.max(maximum);
            low + (high - low) * self.random_unit()
        } else {
            0.0
        };
    }

    pub(crate) fn ensure_curve_multiplier(
        &mut self,
        settings: &AutoParrySettings,
        randomized: bool,
    ) -> f32 {
        if let Some(multiplier) = self.generation_curve_multiplier {
            return multiplier;
        }
        let multiplier = self.sample_curve_multiplier(settings, randomized);
        self.generation_curve_multiplier = Some(multiplier);
        multiplier
    }

    pub(crate) fn sample_curve_multiplier(
        &mut self,
        settings: &AutoParrySettings,
        randomized: bool,
    ) -> f32 {
        if randomized {
            let minimum = settings
                .min_curve_multiplier
                .min(settings.max_curve_multiplier);
            let maximum = settings
                .min_curve_multiplier
                .max(settings.max_curve_multiplier);
            minimum + self.random_unit() * (maximum - minimum)
        } else {
            settings.curve_multiplier
        }
        .clamp(0.1, 5.0)
    }

    pub(crate) fn ensure_external2_curve_multiplier(
        &mut self,
        settings: &AutoParrySettings,
        randomized: bool,
    ) -> f32 {
        self.ensure_curve_multiplier(settings, randomized)
    }

    pub(crate) fn reset_generation(&mut self) {
        self.fired_generation = None;
        self.suppressed_generation = None;
        self.accuracy_roll = None;
        self.accuracy_chance = None;
        self.humanizer_distance = 0.0;
        self.generation_curve_multiplier = None;
        self.outbound_velocity = None;
        self.origin_outbound = None;
        self.cooldown_outbound = None;
        self.origin_departed = false;
        self.origin_turn_seen = false;
        self.return_confirmed = false;
        self.cooldown_return_rearmed = false;
        self.predictive_return = false;
        self.predictive_generation = None;
        self.outbound_overlap_generation = None;
        self.outbound_overlap_until = None;
        self.outbound_overlap_departed = false;
        self.outbound_overlap_started_local = false;
        self.pass_min_distance = None;
        self.outbound_peak_distance = None;
        self.departure_proven = false;
        self.outbound_motion_seen = false;
        self.departure_ready = true;
        self.armed_inbound_seen = false;
        self.target_departed = false;
        self.committed_distance = None;
        self.unaccepted_retries = 0;
        self.input_ack_state = InputAckState::Idle;
        self.input_ack_reason = "none";
        self.input_ack_latency_ms = None;
        self.cooldown_rescue_generation = None;
    }

    pub(crate) fn update_input_ack(&mut self, now: Instant) {
        if self.input_ack_state == InputAckState::PendingRetry
            && self.last_action_at.is_some_and(|action_at| {
                now.checked_duration_since(action_at)
                    .is_some_and(|elapsed| {
                        elapsed >= Duration::from_millis(u64::from(__EXTERNAL2_ACK_DELAY_MS))
                    })
            })
        {
            self.input_ack_state = InputAckState::Exhausted;
            self.input_ack_reason = "retry_exhausted_without_physical_evidence";
        }
    }

    pub(crate) fn observe_physical_ack(
        &mut self,
        ball: &BallState,
        local: &str,
        relative: Vec3,
        motion: Option<MotionEstimate>,
        distinct_motion: bool,
        now: Instant,
    ) -> bool {
        let pending = matches!(
            self.input_ack_state,
            InputAckState::PendingPrimary
                | InputAckState::PendingRescue
                | InputAckState::PendingRetry
        );
        let Some(action_at) = self.last_action_at else {
            return false;
        };
        if !pending
            || self.fired_generation != Some(self.pass_generation)
            || self.tracked_ball != Some(ball.address)
            || self.pass_phase != PassPhase::OutboundProof
            || !self.departure_proven
            || !ball.snapshot_consistent
            || !valid_vec(relative)
            || now <= action_at
        {
            return false;
        }

        let local_departure =
            !ball.target.is_empty() && ball.target != local && ball.from.as_deref() == Some(local);
        let command_outbound = ball.command_velocity.is_some_and(|command| {
            if !valid_vec(command) {
                return false;
            }
            let speed = length(command);
            let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
            speed >= 5.0 && closing(relative, command) <= -threshold
        });
        let motion_outbound = distinct_motion
            && motion.is_some_and(|motion| {
                let speed = motion.latest.speed.max(motion.relative_speed);
                let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
                let separation = (speed * motion.latest.dt * 0.25).max(0.35);
                let observed_relative = sub(motion.observed_ball_velocity, motion.player_velocity);
                motion.distinct_segments > 0
                    && speed.is_finite()
                    && speed >= 5.0
                    && motion.latest.closing <= -threshold
                    && closing(relative, observed_relative) <= -threshold
                    && motion.latest.distance_delta >= separation
            });
        let reason = match (motion_outbound, local_departure && command_outbound) {
            (true, true) => "physical_outbound_and_local_departure",
            (true, false) => "physical_outbound",
            (false, true) => "local_departure_with_outbound_command",
            (false, false) => return false,
        };

        self.input_ack_state = InputAckState::Acknowledged;
        self.input_ack_reason = reason;
        self.input_ack_latency_ms = now
            .checked_duration_since(action_at)
            .map(|elapsed| elapsed.as_secs_f32() * 1_000.0);
        true
    }

    pub(crate) fn apply_generation_telemetry(&self, telemetry: &mut BallTelemetryDto) {
        telemetry.return_confirmed = self.return_confirmed;
        telemetry.predictive_return = self.predictive_return;
        telemetry.input_ack_state = self.input_ack_state.as_str().to_string();
        telemetry.input_ack_reason = self.input_ack_reason.to_string();
        telemetry.input_ack_latency_ms = self.input_ack_latency_ms;
        telemetry.input_retry_count = self.unaccepted_retries;
        telemetry.curve_multiplier = telemetry
            .curve_multiplier
            .or(self.generation_curve_multiplier);
    }
}
