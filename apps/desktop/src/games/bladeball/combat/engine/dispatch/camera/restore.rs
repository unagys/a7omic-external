use super::*;

impl CombatEngine {
    pub(crate) fn restore_camera(&mut self, ball: &mut BallTelemetryDto, now: Instant) {

        if self.pending_input() {
            return;
        }
        if self.camera_unknown.as_ref().is_some_and(|context| context.restore && context.same_scene(self)) {

            ball.auto_curve_restore_result = Some("camera_restore_submission_unknown".into());
            return;

        }
        if let Some(step) = self.auto_parry.prepare_restore_step(now) {
            self.start_camera(ball, step, now);
        }

    }

    pub(super) fn complete_restore(
        &mut self,
        mut pending: PendingCamera,
        completion: InputCompletion,
        live: bool,
    ) -> PendingCamera {

        pending.ticket = None;
        let same_target = pending.context.same_target(self);
        let matching = pending.step.current(&self.auto_parry);
        let moved = matches!(&completion.result, Ok(InputDispatchReceipt::MouseMoved));
        let unknown = completion.attempted && !moved && !matches!(&completion.result, Ok(InputDispatchReceipt::Busy));
        let retired = !live || !same_target || pending.revoked || completion.revoked || !pending.context.current(self);
        let context_changed = moved && same_target && !matching;
        if moved && same_target && matching {
            self.auto_parry.complete_restore_step(pending.step, completion.completed_at);
        } else if unknown || !same_target {
            self.auto_parry.reject_restore_step(pending.step);
        } else if !moved && matching {
            self.auto_parry.retry_restore_step(pending.step);
        }
        if unknown || context_changed {

            self.camera_unknown = Some(pending.context);
            self.state.last_input_result = Some(
                if unknown {
                    "admitted camera restore outcome unknown"
                } else {
                    "camera restore context changed; remaining movement withheld"
                }
                .into(),
            );

        }
        pending.result = Some(if unknown {
            "camera_restore_submission_unknown".into()
        } else if context_changed || retired {
            "camera_restore_retired".into()
        } else {
            match completion.result {

                Ok(InputDispatchReceipt::MouseMoved) => "camera_restored".into(),
                Ok(InputDispatchReceipt::Cancelled) => "camera_restore_cancelled".into(),
                Ok(_) => "camera_restore_wrong_receipt".into(),
                Err(error) => format!("camera_restore_failed: {error}"),

            }
        });
        pending

    }

    pub(in crate::games::bladeball::combat) fn prepare_phantom_camera(
        &mut self,
        ball: &mut BallTelemetryDto,
        enabled: bool,
        mode: AntiPhantomMode,
        now: Instant,
    ) -> bool {

        if !enabled
            || !ball.phantom_active
            || self.anti_phantom_latched
            || (mode == AntiPhantomMode::Teleport && (!ball.real_ball || ball.position.is_none()))
        {

            self.phantom_camera = None;
            return true;

        }
        if !self.camera_before_phantom(true) {
            return false;
        }
        if let Some(context) = self.phantom_camera.take() {
            if context.current(self) && context.generation == self.auto_parry.pass_generation {
                return true;
            }
        }
        self.retire_pending_input();
        self.auto_parry.cancel_curve(now);
        self.restore_camera(ball, now);
        if let Some(pending) = &self.pending_camera {

            self.phantom_camera = Some(pending.context);
            return false;

        }
        true

    }

    pub(in crate::games::bladeball::combat) fn retire_inactive_input(&mut self, input_allowed: bool) {

        if input_allowed
            && self
                .pending_camera
                .as_ref()
                .is_some_and(|pending| {
                    pending.context.restore && pending.context.current(self)
                })
        {
            self.retire_pending_actions();
        } else {
            self.retire_pending_input();
        }

    }
}

#[cfg(test)]
#[path = "../../../../../../../tests/unit/games/bladeball/combat/tests/pending_restore.rs"]
mod tests;
