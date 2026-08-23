use super::*;

impl AutoParryEngine {
    pub(crate) fn sync_ball(&mut self, ball: usize, now: Instant) {
        let missing_gap = self
            .ball_missing_since
            .take()
            .and_then(|missing| now.checked_duration_since(missing));
        if self.tracked_ball != Some(ball)
            || missing_gap.is_some_and(|elapsed| elapsed > __BALL_GAP_REARM)
        {
            self.start_ball(ball, now);
        }
    }

    pub(crate) fn start_ball(&mut self, ball: usize, now: Instant) {
        self.motion.reset();
        self.command.reset();
        self.source_curve.reset(ball, now);
        self.tracked_ball = Some(ball);
        self.ball_missing_since = None;
        self.contact_armed = false;
        self.clash_until = None;
        self.external2_target = None;
        self.pass_generation = self.pass_generation.wrapping_add(1).max(1);
        self.pass_phase = PassPhase::Tracking;
        self.last_local_target = false;
        self.last_command_velocity = None;
        self.reset_generation();
    }

    pub(crate) fn sync_target_pass(&mut self, local_target: bool, distance: f32, _now: Instant) {
        let returned = local_target && !self.last_local_target;
        self.last_local_target = local_target;
        if !local_target
            && matches!(
                self.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof | PassPhase::Failed
            )
        {
            self.target_departed = true;
        }
        let source_target_handoff = returned
            && self.target_departed
            && matches!(
                self.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof | PassPhase::Failed
            );
        if source_target_handoff {
            self.arm_next_pass(distance);
            return;
        }
        if self.pass_phase != PassPhase::OutboundProof {
            return;
        }
        self.observe_outbound_distance(distance);
        if returned
            && self.target_departed
            && self.departure_proven
            && self.reentry_separated(distance, 0.0)
        {
            self.arm_next_pass(distance);
        }
    }

    pub(crate) fn sync_external2_latch(
        &mut self,
        target: &str,
        distance: f32,
        physical_inbound: bool,
        now: Instant,
    ) {
        let target_changed = match self.external2_target.as_deref() {
            Some(previous) => previous != target,
            None => false,
        };
        if self.external2_target.is_none() || target_changed {
            self.external2_target = Some(target.to_string());
        }
        if !self.external2_latched() {
            return;
        }
        let timed_out = self
            .last_action_at
            .and_then(|action_at| now.checked_duration_since(action_at))
            .is_some_and(|elapsed| elapsed >= __EXTERNAL2_REARM_DELAY);
        if target_changed || (timed_out && physical_inbound) {
            self.arm_next_pass(distance);
        }
    }

    pub(crate) fn external2_latched(&self) -> bool {
        self.fired_generation == Some(self.pass_generation)
    }

    pub(crate) fn physical_rearm_allowed(&self, external2_mode: bool, now: Instant) -> bool {
        if !external2_mode || !self.external2_latched() {
            return true;
        }
        self.last_action_at
            .and_then(|action_at| now.checked_duration_since(action_at))
            .is_some_and(|elapsed| elapsed >= __EXTERNAL2_PHYSICAL_REARM_DELAY)
    }

    pub(crate) fn sync_pass(&mut self, estimate: MotionEstimate, local_target: bool) {
        let speed = estimate.latest.speed.max(estimate.relative_speed);
        let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
        let hysteresis = (speed * estimate.latest.dt * 0.25).max(0.35);
        let distance = length(estimate.relative);
        if self.pass_phase == PassPhase::Tracking {
            if local_target && estimate.incoming() {
                self.pass_phase = PassPhase::Armed;
                self.armed_inbound_seen = true;
                self.pass_min_distance = Some(distance);
            }
            return;
        }
        if self.pass_phase != PassPhase::OutboundProof {
            let minimum = self
                .pass_min_distance
                .map_or(distance, |current| current.min(distance));
            self.pass_min_distance = Some(minimum);
        }
        if !local_target
            && matches!(
                self.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof | PassPhase::Failed
            )
        {
            self.target_departed = true;
        }
        if self.pass_phase == PassPhase::OutboundProof {
            self.observe_outbound_distance(distance);
        }
        let outbound_separation = distance - self.pass_min_distance.unwrap_or(distance);
        let outbound_movement = outbound_separation.max(estimate.latest.distance_delta);
        let outbound = estimate.latest.closing <= -threshold && outbound_movement >= hysteresis;
        let inbound = estimate.latest.closing >= threshold;
        if self.pass_phase == PassPhase::Armed && local_target && inbound {
            self.armed_inbound_seen = true;
        }

        let can_depart = matches!(self.pass_phase, PassPhase::Committed | PassPhase::Failed)
            || (self.pass_phase == PassPhase::Armed && self.armed_inbound_seen);
        if can_depart && outbound {
            self.pass_phase = PassPhase::OutboundProof;
            self.departure_proven = true;
            self.outbound_velocity = Some(estimate.latest.velocity);
            self.outbound_peak_distance = Some(distance);
            return;
        }
        if self.pass_phase == PassPhase::OutboundProof
            && self.departure_proven
            && local_target
            && inbound
            && self.reentry_separated(distance, hysteresis)
        {
            self.arm_next_pass(distance);
        }
    }

    pub(crate) fn sync_command_pass(
        &mut self,
        relative: Vec3,
        command_velocity: Option<Vec3>,
        local_target: bool,
    ) {
        let Some(command_velocity) = command_velocity.filter(|value| length(*value) >= 5.0) else {
            return;
        };
        let speed = length(command_velocity);
        let command_closing = closing(relative, command_velocity);
        let threshold = (speed * 0.12).max(self.tuning.pass_radial_minimum);
        let distance = length(relative);
        if self.pass_phase != PassPhase::OutboundProof {
            self.pass_min_distance = Some(
                self.pass_min_distance
                    .map_or(distance, |current| current.min(distance)),
            );
        }
        if !local_target
            && matches!(
                self.pass_phase,
                PassPhase::Committed | PassPhase::OutboundProof | PassPhase::Failed
            )
        {
            self.target_departed = true;
        }
        if self.pass_phase == PassPhase::OutboundProof {
            self.observe_outbound_distance(distance);
        }

        if self.pass_phase == PassPhase::Tracking {
            if local_target && command_closing >= threshold {
                self.pass_phase = PassPhase::Armed;
                self.armed_inbound_seen = true;
                self.pass_min_distance = Some(length(relative));
            }
            return;
        }

        if self.pass_phase == PassPhase::Armed && local_target && command_closing >= threshold {
            self.armed_inbound_seen = true;
        }
        let can_depart = matches!(self.pass_phase, PassPhase::Committed | PassPhase::Failed)
            || (self.pass_phase == PassPhase::Armed && self.armed_inbound_seen);
        if can_depart {
            if command_closing <= -threshold {
                self.pass_phase = PassPhase::OutboundProof;
                self.departure_proven = true;
                self.outbound_velocity = Some(command_velocity);
                self.outbound_peak_distance = Some(distance);
            }
            return;
        }

        if self.pass_phase != PassPhase::OutboundProof || !local_target {
            return;
        }
        if command_closing >= threshold
            && self.reentry_separated(distance, self.tuning.target_reentry_distance)
        {
            self.arm_next_pass(distance);
        }
    }

    pub(crate) fn command_evidence_changed(&mut self, command_velocity: Option<Vec3>) -> bool {
        let Some(command_velocity) = command_velocity.filter(|value| length(*value) >= 5.0) else {
            return false;
        };
        let speed = length(command_velocity);
        let changed = self.last_command_velocity.is_none_or(|previous| {
            let previous_speed = length(previous);
            let direction = dot(normalized(previous), normalized(command_velocity));
            let scale = previous_speed.max(speed).max(1.0);
            direction < 0.985 || (speed - previous_speed).abs() / scale > 0.1
        });
        if changed {
            self.last_command_velocity = Some(command_velocity);
        }
        changed
    }

    pub(crate) fn observe_outbound_distance(&mut self, distance: f32) {
        if !distance.is_finite() {
            return;
        }
        self.outbound_peak_distance = Some(
            self.outbound_peak_distance
                .map_or(distance, |current| current.max(distance)),
        );
    }

    pub(crate) fn reentry_separated(&self, distance: f32, hysteresis: f32) -> bool {
        let minimum = self.pass_min_distance.unwrap_or(distance);
        let peak = self
            .outbound_peak_distance
            .unwrap_or(distance)
            .max(distance);
        let threshold = hysteresis.max(self.tuning.target_reentry_distance);
        peak - minimum >= threshold && peak - distance >= threshold
    }

    pub(crate) fn arm_next_pass(&mut self, distance: f32) {
        self.pass_generation = self.pass_generation.wrapping_add(1).max(1);
        self.pass_phase = PassPhase::Armed;
        self.reset_generation();
        self.pass_min_distance = distance.is_finite().then_some(distance);
    }
}
