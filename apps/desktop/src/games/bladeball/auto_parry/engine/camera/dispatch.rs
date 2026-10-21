use super::*;

#[derive(Clone, Copy)]
pub(crate) enum CameraStep {
    Curve {
        before: PendingCurve,
        after: PendingCurve,
        movement: (i32, i32),
    },
    Restore {
        before: PendingRestore,
        after: Option<PendingRestore>,
        movement: (i32, i32),
    },
}

impl CameraStep {
    pub(crate) fn movement(self) -> (i32, i32) {

        match self {
            Self::Curve { movement, .. } | Self::Restore { movement, .. } => movement,
        }

    }

    pub(crate) fn current(self, engine: &AutoParryEngine) -> bool {

        match self {

            Self::Curve { before, .. } => {
                engine.pass_generation == before.generation && engine.pending_curve == Some(before)
            }
            Self::Restore { before, .. } => engine.pending_restore == Some(before),

        }

    }
}

impl AutoParryEngine {
    pub(crate) fn restore_curve_step(&mut self, step: CameraStep, now: Instant) {

        let CameraStep::Curve { movement: (x, y), .. } = step else {
            return;
        };
        self.queue_curve_restore(x, y, false, now);

    }

    pub(crate) fn complete_curve_step(
        &mut self,
        telemetry: &mut BallTelemetryDto,
        step: CameraStep,
        sent: bool,
        now: Instant,
    ) -> bool {

        let CameraStep::Curve { mut after, .. } = step else {
            return false;
        };
        if !step.current(self) {
            return false;
        }
        if sent {

            after.last_step_at = now;
            self.pending_curve = Some(after);
            telemetry.auto_curve_delta = Some([after.sent_x, after.sent_y]);
            telemetry.auto_curve_result = Some("camera_preparing".to_string());

        } else {

            self.cancel_curve(now);
            telemetry.auto_curve_result = Some("camera_prepare_failed".to_string());

        }
        true

    }

    pub(crate) fn prepare_restore_step(&mut self, now: Instant) -> Option<CameraStep> {

        let mut restore = self.pending_restore.filter(|restore| now >= restore.at)?;
        if restore.started_at.is_none() {

            let outbound = restore.generation != self.pass_generation || self.pass_phase == PassPhase::OutboundProof;
            if restore.await_outbound && !outbound && now.saturating_duration_since(restore.at) < restore_max_wait {
                return None;
            }
            restore.started_at = Some(now);
            restore.last_step_at = Some(now);
            self.pending_restore = Some(restore);
            return None;

        }
        let before = restore;
        let progress = (now.saturating_duration_since(restore.started_at?).as_secs_f32()
            / restore_duration.as_secs_f32())
        .clamp(0.0, 1.0);
        let eased = progress * progress * (3.0 - 2.0 * progress);
        let target_x = (restore.x as f32 * eased).round() as i32;
        let target_y = (restore.y as f32 * eased).round() as i32;
        let last_step_at = restore.last_step_at.or(restore.started_at)?;
        let limit = (curve_max_pixels_per_second * now.saturating_duration_since(last_step_at).as_secs_f32()).min(16.0);
        let step = bounded_camera_step(target_x - restore.restored_x, target_y - restore.restored_y, limit);
        restore.restored_x += step.0;
        restore.restored_y += step.1;
        if step != (0, 0) {
            restore.last_step_at = Some(now);
        }
        let after = ((restore.restored_x, restore.restored_y) != (restore.x, restore.y)).then_some(restore);
        if step == (0, 0) {

            self.pending_restore = after;
            return None;

        }
        Some(CameraStep::Restore { before, after, movement: step })

    }

    pub(crate) fn accept_restore_step(&mut self, step: CameraStep) -> bool {

        let CameraStep::Restore { after, .. } = step else {
            return false;
        };
        if !step.current(self) {
            return false;
        }
        self.pending_restore = after;
        true

    }

    pub(crate) fn complete_restore_step(&mut self, step: CameraStep, at: Instant) -> bool {

        if !self.accept_restore_step(step) {
            return false;
        }
        if let Some(restore) = &mut self.pending_restore {
            restore.last_step_at = Some(at);
        }
        true

    }

    pub(crate) fn retry_restore_step(&mut self, step: CameraStep) -> bool {

        if !matches!(step, CameraStep::Restore { .. }) || !step.current(self) {
            return false;
        }
        if let Some(restore) = &mut self.pending_restore {
            restore.last_step_at = None;
        }
        true

    }

    pub(crate) fn reject_restore_step(&mut self, step: CameraStep) -> bool {

        if !matches!(step, CameraStep::Restore { .. }) || !step.current(self) {
            return false;
        }
        self.pending_restore = None;
        true

    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/games/bladeball/auto_parry/tests/camera_step.rs"]
mod tests;
