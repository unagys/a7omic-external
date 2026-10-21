use super::*;

impl AutoParryEngine {
    pub(crate) fn reset_tracking(&mut self) {

        self.ball_tracks.clear();
        self.primary_pinned = false;
        self.last_primary_ball = None;
        if let Some(reader) = &self.cache.parry_reader {
            reader.set_balls(None);
        }
        self.motion.reset();
        self.command.reset();
        self.dribble.reset();
        self.ability_press.reset();
        self.fracture = fracture::FractureGuard::default();
        if let Some(reader) = &self.cache.parry_reader {
            reader.set_fracture(None);
        }
        self.source_curve = CurveTracker::default();
        self.tracked_player_model = None;
        self.parry_sample = None;
        self.tracked_ball = None;
        self.tracked_primitive = None;
        self.return_target = None;
        self.ball_missing_since = None;
        self.pass_phase = PassPhase::Searching;
        self.last_local_target = false;
        self.last_command_velocity = None;
        self.geometry_latch = GeometryLatch::default();
        self.contact_armed = false;
        self.clash_until = None;
        self.reset_generation();

    }

    pub(crate) fn mark_clash(&mut self, now: Instant) {

        self.clash_until = Some(now + clash_window);

    }

    pub(crate) fn clash_ready(&self, now: Instant, distance: f32, radius: f32) -> bool {

        distance.is_finite()
            && radius.is_finite()
            && distance <= radius
            && self.clash_until.is_some_and(|until| now <= until)

    }

    pub(crate) fn fail_generation(&mut self, mut telemetry: BallTelemetryDto, error: String) -> BallTelemetryDto {

        self.fired_generation = Some(self.pass_generation);
        self.suppressed_generation = None;
        self.pass_phase = PassPhase::Failed;
        if self.input_ack_state != InputAckState::Idle {
            self.input_ack_state = InputAckState::Cancelled;
        }
        self.last_input_result = Some(error);
        telemetry.last_input_result = self.last_input_result.clone();
        telemetry.pass_phase = self.pass_phase.as_str().to_string();
        telemetry.decision = "input_error".to_string();
        telemetry

    }

    pub(crate) fn prepare_generation(
        &mut self,
        telemetry: &mut BallTelemetryDto,
        settings: &AutoParrySettings,
        humanizer_active: bool,
    ) -> bool {

        self.ensure_generation(settings, humanizer_active);
        telemetry.accuracy_roll = self.accuracy_roll;
        telemetry.accuracy_chance = self.accuracy_chance;
        telemetry.humanizer_offset_studs = humanizer_active.then_some(self.humanizer_distance);
        telemetry.sampled_accuracy_multiplier = settings
            .multiplier_timing
            .then_some(self.humanizer_multiplier.unwrap_or(settings.accuracy).clamp(0.5, 2.0));
        if self.fired_generation == Some(self.pass_generation) && !telemetry.deadline_retry {

            telemetry.decision = if self.suppressed_generation == Some(self.pass_generation) {
                "suppressed"
            } else {
                match self.pass_phase {

                    PassPhase::Failed => "input_failed_generation",
                    _ if self.input_ack_state != InputAckState::Idle => {
                        self.input_ack_state.as_str()
                    }
                    _ => "fired",

                }
            }
            .to_string();
            return false;

        }
        true

    }

    pub(crate) fn queue_intent(&mut self, mut telemetry: BallTelemetryDto) -> BallTelemetryDto {

        self.intent_ready = true;
        telemetry.decision = if self.input_ack_state == InputAckState::RetryReady {
            InputAckState::RetryReady.as_str()
        } else {
            "ready"
        }
        .to_string();
        telemetry

    }

    pub fn has_intent(&self) -> bool {

        self.intent_ready

    }

    pub fn auto_spam_suppression(&self) -> Option<&'static str> {

        self.auto_spam_suppression_for(false)

    }

    pub(crate) fn auto_spam_suppression_for(&self, allow_cooldown_return: bool) -> Option<&'static str> {

        if self.block_cooldown_active && !allow_cooldown_return {
            return Some("spam_blocked_by_cooldown");
        }
        if self.input_ack_state.blocks_spam() {
            return Some("spam_waiting_for_parry_ack");
        }
        if self.fired_generation == Some(self.pass_generation) {
            return Some("spam_waiting_for_next_pass");
        }
        (!self.block_cooldown_known).then_some("spam_waiting_for_cooldown_state")

    }

    pub fn suppress_intent(&mut self) {

        if !self.intent_ready {
            return;
        }
        self.intent_ready = false;
        self.fired_generation = Some(self.pass_generation);
        self.suppressed_generation = Some(self.pass_generation);
        self.pass_phase = PassPhase::Committed;
        if self.input_ack_state == InputAckState::RetryReady {
            self.input_ack_state = InputAckState::Cancelled;
        }

    }

    pub(crate) fn commit_external_parry(&mut self, generation: u64, now: Instant) -> bool {

        if self.pass_generation != generation {
            return false;
        }
        self.intent_ready = false;
        self.fired_generation = Some(self.pass_generation);
        self.suppressed_generation = None;
        self.pass_phase = PassPhase::Committed;
        self.last_action_at = Some(now);
        true

    }

    pub(crate) fn commit_predicted_parry(&mut self, generation: u64, now: Instant, window: Duration) -> bool {

        if !self.commit_external_parry(generation, now) {
            return false;
        }
        // the delayed target edge belongs to this preclick.
        self.predictive_generation = Some(generation);
        self.outbound_overlap_generation = Some(generation);
        self.outbound_overlap_until = Some(now + window);
        self.outbound_overlap_departed = true;
        true

    }

    pub(crate) fn record_spam_parry(
        &mut self,
        telemetry: &mut BallTelemetryDto,
        sequence: u64,
        key: u16,
        now: Instant,
    ) {

        if self.fired_generation == Some(telemetry.pass_generation)
            || !self.commit_external_parry(telemetry.pass_generation, now)
        {
            return;
        }
        self.committed_distance = telemetry.distance;
        self.pass_min_distance = telemetry.distance;
        self.outbound_peak_distance = None;
        self.outbound_velocity = None;
        self.departure_proven = false;
        self.outbound_motion_seen = false;
        self.origin_turn_seen = false;
        self.target_departed = false;
        self.departure_ready = self
            .motion
            .estimate(now)
            .is_none_or(|motion| motion.latest.closing >= -self.tuning.pass_radial_minimum);
        self.last_action_sequence = Some(sequence);
        self.parry_baseline = self.parry_input_sample(now);
        self.parry_accepted_sequence = None;
        self.last_input_key = Some(key);
        // spam has its own native event receipt; never attach an older primary receipt.
        self.last_input_receipt = None;
        self.input_ack_state = InputAckState::PendingPrimary;
        self.input_ack_reason = "awaiting_spam_physical_evidence";
        self.input_ack_latency_ms = None;
        telemetry.action_sequence = Some(sequence);
        telemetry.input_key = Some(key);
        telemetry.input_receipt = None;
        self.apply_generation_telemetry(telemetry);

    }

    pub fn defer_intent(&mut self) {

        self.intent_ready = false;

    }

    pub(crate) fn cancel_dispatch(&mut self, mut telemetry: BallTelemetryDto) -> BallTelemetryDto {

        self.cancel_pending();
        telemetry.decision = "dispatch_context_changed".to_string();
        self.last_input_result = Some("input cancelled before send".to_string());
        telemetry.last_input_result = self.last_input_result.clone();
        telemetry

    }

    pub fn cancel_pending(&mut self) {

        self.intent_ready = false;
        if matches!(
            self.input_ack_state,
            InputAckState::PendingPrimary
                | InputAckState::PendingRescue
                | InputAckState::RetryReady
                | InputAckState::PendingRetry
        ) {
            self.input_ack_state = InputAckState::Cancelled;
        }

    }

    pub fn take_restore(&mut self, now: Instant) -> Option<(i32, i32)> {

        let step = self.prepare_restore_step(now)?;
        self.accept_restore_step(step).then_some(step.movement())

    }

    pub(crate) fn retry_restore(&mut self, x: i32, y: i32, now: Instant) {

        if let Some(restore) = &mut self.pending_restore {

            restore.restored_x -= x;
            restore.restored_y -= y;
            restore.last_step_at = None;

        } else {
            self.pending_restore = Some(PendingRestore {
                at: now,
                generation: self.pass_generation,
                await_outbound: false,
                started_at: Some(now.checked_sub(restore_duration).unwrap_or(now)),
                last_step_at: None,
                x,
                y,
                restored_x: 0,
                restored_y: 0,
            });
        }

    }
}
