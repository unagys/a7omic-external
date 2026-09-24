impl AutoParryEngine {
    pub(crate) fn reset_tracking(&mut self) {
        self.motion.reset();
        self.command.reset();
        self.dribble.reset();
        self.ability_press.reset();
        self.source_curve = CurveTracker::default();
        self.tracked_player_model = None;
        self.tracked_ball = None;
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
        self.clash_until = Some(now + __CLASH_WINDOW);
    }

    pub(crate) fn clash_ready(&self, now: Instant, distance: f32, radius: f32) -> bool {
        distance.is_finite()
            && radius.is_finite()
            && distance <= radius
            && self.clash_until.is_some_and(|until| now <= until)
    }

    pub(crate) fn fail_generation(
        &mut self,
        mut telemetry: BallTelemetryDto,
        error: String,
    ) -> BallTelemetryDto {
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
        if self.fired_generation == Some(self.pass_generation) {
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

    pub(crate) fn auto_spam_suppression_for(
        &self,
        allow_cooldown_return: bool,
    ) -> Option<&'static str> {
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
        self.pending_restore = None;
        self.fired_generation = Some(self.pass_generation);
        self.suppressed_generation = None;
        self.pass_phase = PassPhase::Committed;
        self.last_action_at = Some(now);
        true
    }

    pub(crate) fn commit_predicted_parry(
        &mut self,
        generation: u64,
        now: Instant,
        window: Duration,
    ) -> bool {
        if !self.commit_external_parry(generation, now) {
            return false;
        }
        // the delayed target edge belongs to this preclick.
        self.predictive_generation = Some(generation);
        self.outbound_overlap_generation = Some(generation);
        self.outbound_overlap_until = Some(now + window);
        self.outbound_overlap_departed = true;
        self.outbound_overlap_started_local = false;
        true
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
        self.pending_restore = None;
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
        let restore = self.pending_restore.filter(|restore| now >= restore.at)?;
        self.pending_restore = None;
        Some((restore.x, restore.y))
    }
}
use super::*;
