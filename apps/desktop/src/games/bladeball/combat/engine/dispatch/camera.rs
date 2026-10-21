use super::*;

mod restore;

#[derive(Clone, Copy)]
pub(in crate::games::bladeball::combat) struct CameraContext {
    generation: u64,
    restore: bool,
    model: Option<usize>,
    ball: Option<usize>,
    revision: Option<u64>,
    policy_epoch: u64,
    scene: (u64, u64, u64),
}

impl CameraContext {
    fn same_target(&self, engine: &CombatEngine) -> bool {

        self.model == engine.auto_parry.tracked_player_model
            && self.ball == engine.auto_parry.tracked_ball
            && self.scene
                == (
                    engine.state.rally_session_epoch,
                    engine.state.rally_ball_lifecycle,
                    engine.state.rally_character_epoch,
                )

    }

    fn same_scene(&self, engine: &CombatEngine) -> bool {

        (self.restore || self.generation == engine.auto_parry.pass_generation) && self.same_target(engine)

    }

    fn current(&self, engine: &CombatEngine) -> bool {

        self.same_scene(engine)
            && self.revision == engine.input.revision
            && self.policy_epoch == engine.action_ledger.status().4

    }
}

pub(in crate::games::bladeball::combat) struct PendingCamera {
    context: CameraContext,
    step: CameraStep,
    ticket: Option<InputTicket>,
    result: Option<String>,
    delta: Option<[i32; 2]>,
    revoked: bool,
}

impl CombatEngine {
    pub(in crate::games::bladeball::combat) fn start_curve(
        &mut self,
        ball: &mut BallTelemetryDto,
        settings: &crate::settings::AutoParrySettings,
        target: Option<(usize, u64, i32)>,
        eligible: bool,
        now: Instant,
    ) {

        debug_assert!(!self.pending_input());
        if self.camera_unknown.as_ref().is_some_and(|context| context.same_scene(self)) {

            self.auto_parry.cancel_curve(now);
            ball.auto_curve_result = Some("camera_submission_unknown".into());
            return;

        }
        self.camera_unknown = None;
        let Some(step) = self.auto_parry.prepare_curve_step(ball, settings, target, eligible, now) else {
            return;
        };
        self.start_camera(ball, step, now);

    }

    fn start_camera(&mut self, ball: &mut BallTelemetryDto, step: CameraStep, now: Instant) {

        debug_assert!(!self.pending_input());
        let (x, y) = step.movement();
        let mut pending = PendingCamera {
            context: CameraContext {
                generation: self.auto_parry.pass_generation,
                restore: matches!(step, CameraStep::Restore { .. }),
                model: self.auto_parry.tracked_player_model,
                ball: self.auto_parry.tracked_ball,
                revision: self.input.revision,
                policy_epoch: self.action_ledger.status().4,
                scene: (
                    self.state.rally_session_epoch,
                    self.state.rally_ball_lifecycle,
                    self.state.rally_character_epoch,
                ),
            },
            step,
            ticket: None,
            result: None,
            delta: None,
            revoked: false,
        };
        match self.input.submit_guarded(InputRequest::MoveMouse { x, y }, None) {

            Ok(InputSubmission::Pending(ticket)) => {

                pending.ticket = Some(ticket);
                self.pending_camera = Some(pending);
                if matches!(step, CameraStep::Restore { .. }) {
                    ball.auto_curve_restore_result = Some("camera_restore_pending".into());
                } else {
                    ball.auto_curve_result = Some("camera_input_pending".into());
                }

            }
            immediate => {

                let result = match immediate {

                    Ok(InputSubmission::Ready(receipt)) => Ok(receipt),
                    Err(error) => Err(error),
                    Ok(InputSubmission::Pending(_)) => unreachable!(),

                };
                let attempted = !matches!(&result, Ok(InputDispatchReceipt::Busy | InputDispatchReceipt::Cancelled));
                pending = self.complete_camera(
                    pending,
                    InputCompletion { completed_at: now, result, attempted, revoked: false },
                    true,
                );
                if pending.context.restore {
                    ball.auto_curve_restore_result = pending.result;
                } else {

                    ball.auto_curve_delta = pending.delta;
                    ball.auto_curve_result = pending.result;

                }

            }

        }

    }

    pub(in crate::games::bladeball::combat) fn poll_camera_receipt(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        activity: FeatureActivity,
        now: Instant,
    ) -> u64 {

        let Some(mut pending) = self.pending_camera.take() else {
            return 0;
        };
        let started = Instant::now();
        let permitted = activity.input_allowed
            && (pending.context.restore || (activity.auto_parry && activity.auto_curve))
            && pending.context.current(self)
            && self.input.guard.as_ref().is_none_or(|guard| guard());
        let Some(ticket) = &mut pending.ticket else {

            self.pending_camera = Some(pending);
            return started.elapsed().as_micros() as u64;

        };
        if !permitted {

            pending.revoked = true;
            ticket.cancel();

        }
        if let Some(completion) = ticket.poll() {

            let live = pending.context.same_target(self)
                && if pending.context.restore {
                    activity.input_allowed && process.target_foreground().unwrap_or(activity.input_allowed)
                } else {
                    pending.context.model.is_some_and(|model| {
                        self.auto_parry.live_snapshot(process, workspace, local_player, model).is_some_and(
                            |(ball, _)| Some(ball.address) == pending.context.ball && ball.snapshot_consistent,
                        )
                    })
                };
            pending = self.complete_camera(pending, completion, live);

        }
        self.pending_camera = Some(pending);
        started.elapsed().as_micros() as u64

    }

    fn complete_camera(&mut self, pending: PendingCamera, completion: InputCompletion, live: bool) -> PendingCamera {

        if pending.context.restore {
            self.complete_restore(pending, completion, live)
        } else {
            self.complete_curve(pending, completion, live)
        }

    }

    fn complete_curve(&mut self, mut pending: PendingCamera, completion: InputCompletion, live: bool) -> PendingCamera {

        pending.ticket = None;
        let moved = matches!(&completion.result, Ok(InputDispatchReceipt::MouseMoved));
        let unknown = completion.attempted && !moved && !matches!(&completion.result, Ok(InputDispatchReceipt::Busy));
        let physical = live && pending.context.same_target(self);
        let matching = pending.step.current(&self.auto_parry);
        let mut report = BallTelemetryDto::default();
        if moved && physical {

            if !self.auto_parry.complete_curve_step(&mut report, pending.step, true, completion.completed_at) {
                self.auto_parry.restore_curve_step(pending.step, completion.completed_at);
            }
            if pending.revoked || completion.revoked || !pending.context.current(self) {

                if matching {
                    self.auto_parry.cancel_curve(completion.completed_at);
                }
                report.auto_curve_result = Some("camera_input_retired".into());

            }

        } else if pending.context.same_target(self) && matching {
            self.auto_parry.complete_curve_step(&mut report, pending.step, false, completion.completed_at);
        }
        if unknown {

            self.camera_unknown = Some(pending.context);
            report.auto_curve_result = Some("camera_submission_unknown".into());
            self.state.last_input_result = Some("admitted camera outcome unknown".into());

        } else if !physical {
            report.auto_curve_result = Some("camera_input_retired".into());
        }
        pending.delta = report.auto_curve_delta;
        pending.result = report.auto_curve_result.or_else(|| Some("camera_input_retired".into()));
        pending

    }

    pub(in crate::games::bladeball::combat) fn observe_pending_camera(&mut self, ball: &mut BallTelemetryDto) -> u64 {

        let Some(mut pending) = self.pending_camera.take() else {
            return 0;
        };
        let started = Instant::now();
        if let Some(result) = pending.result.take() {
            if pending.context.same_scene(self) {
                if pending.context.restore {
                    ball.auto_curve_restore_result = Some(result);
                } else {

                    ball.auto_curve_delta = pending.delta;
                    ball.auto_curve_result = Some(result);

                }
            }
        } else {

            if !pending.context.current(self) {

                pending.revoked = true;
                if let Some(ticket) = &mut pending.ticket {
                    ticket.cancel();
                }

            }
            if pending.context.restore {
                ball.auto_curve_restore_result = Some("camera_restore_pending".into());
            } else {
                ball.auto_curve_result = Some("camera_input_pending".into());
            }
            self.pending_camera = Some(pending);

        }
        started.elapsed().as_micros() as u64

    }

    pub(in crate::games::bladeball::combat) fn camera_before_phantom(&mut self, takeover: bool) -> bool {

        if takeover && let Some(pending) = &mut self.pending_camera {

            if !pending.context.restore {

                pending.revoked = true;
                if let Some(ticket) = &mut pending.ticket {
                    ticket.cancel();
                }

            }
            return false;

        }
        true

    }

    pub(in crate::games::bladeball::combat) fn retire_pending_camera(&mut self) {

        let Some(mut pending) = self.pending_camera.take() else {
            return;
        };
        let Some(ticket) = &mut pending.ticket else {
            return;
        };
        pending.revoked = true;
        ticket.cancel();
        if let Some(completion) = ticket.poll() {
            self.complete_camera(pending, completion, true);
        } else {

            if pending.context.restore {
                self.auto_parry.reject_restore_step(pending.step);
            }
            self.camera_unknown = Some(pending.context);
            self.state.last_input_result = Some("admitted camera outcome unknown".into());

        }

    }

    pub(super) fn send_camera_restore(&mut self, ball: &mut BallTelemetryDto, (x, y): (i32, i32), now: Instant) {

        let result = self.input.send_input(InputRequest::MoveMouse { x, y });
        if !matches!(&result, Ok(InputDispatchReceipt::MouseMoved)) {
            self.auto_parry.retry_restore(x, y, now);
        }

        ball.auto_curve_restore_result = Some(match result {

            Ok(InputDispatchReceipt::MouseMoved) => "camera_restored".to_string(),
            Ok(InputDispatchReceipt::Cancelled) => "camera_restore_cancelled".to_string(),
            Ok(_) => "camera_restore_wrong_receipt".to_string(),
            Err(error) => format!("camera_restore_failed: {error}"),

        });

    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/games/bladeball/combat/tests/pending_curve.rs"]
mod tests;
