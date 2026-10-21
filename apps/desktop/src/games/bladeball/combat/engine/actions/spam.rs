use super::*;

impl CombatEngine {
    pub(in crate::games::bladeball::combat) fn finish_pending_spam(
        &mut self,
        ball: &mut BallTelemetryDto,
        settings: &AppSettings,
        now: Instant,
    ) -> bool {

        let Some((completed_at, result)) = self.input.service.poll_spam() else {
            return false;
        };
        let Some(pending) = self.pending_spam.take() else {
            return true;
        };
        if let Err(error) = &result {
            self.input.fail(error.clone());
        }
        let receipt = result.and_then(|result| match result {

            InputDispatchReceipt::Spam(receipt) => Ok(receipt),
            InputDispatchReceipt::Cancelled => Err("input cancelled before send".into()),
            _ => Err("input dispatcher returned the wrong receipt".into()),

        });
        let dispatch = self.record_spam(
            pending.owner,
            pending.pulses,
            (pending.ball_generation, pending.generation),
            completed_at,
            pending.source_window,
            receipt,
        );
        if let Some((sequence, completed)) = dispatch {

            let fury = pending.context.as_ref().is_some_and(|context| context.fury);
            if fury {
                self.slashes_fury.record_input(completed, completed_at);
            }
            self.kill_pre_parry.consume("other_input_won");
            ball.action_sequence = Some(sequence);
            ball.decision = if fury { "slashes_fury_spam" } else { "clash_spam" }.into();
            if let Some((pending_parry, close, preparry_pending, deadline_advance, predicted_turn)) = pending.cps {

                if !fury && (close || !pending_parry) {
                    self.cursor_clash.record_input(completed_at, deadline_advance);
                }
                if !fury && !pending_parry {

                    self.auto_parry.record_spam_parry(ball, sequence, settings.auto_parry.game_parry_key, completed_at);
                    if predicted_turn {
                        self.auto_parry.commit_predicted_parry(
                            pending.generation,
                            completed_at,
                            Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms)),
                        );
                    }
                    self.triggerbot.pending_at = None;
                    self.ability_triggerbot.pending_at = None;

                }
                if !fury {
                    ball.decision = if pending_parry {
                        "pending_primary_spam"
                    } else if preparry_pending {
                        "cursor_preparry"
                    } else {
                        "cps_spam"
                    }
                    .into();
                }
                self.state.cursor_preparry_sent = self.cursor_clash.preparry_sent();
                self.state.cursor_last_input_ms =
                    Some(now.saturating_duration_since(completed_at).as_secs_f32() * 1000.0);
                self.state.cursor_deadline_advanced = self.cursor_clash.deadline_advanced();

            }
            ball.last_input_result = self.state.last_input_result.clone();

        }
        true

    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dispatch_spam(
        &mut self,
        owner: CombatOwner,
        pulses: u32,
        parry_type: ParryType,
        key: u16,
        external2_mode: bool,
        generation: u64,
        now: Instant,
        source_window: Duration,
    ) -> Option<(u64, u32)> {

        if pulses == 0 {
            return None;
        }

        if owner == CombatOwner::AutoSpam && self.slashes_fury.charging() {
            self.slashes_fury.prepare_input();
        }
        self.input.sync_config(parry_type, key);
        let action = self
            .input
            .submit_spam(
                InputRequest::Spam {
                    mode: input_mode(external2_mode),
                    parry_type,
                    key,
                    pulses,
                    alternate_devices: false,
                    press: InputPress::NoHold,
                },
                None,
            )
            .and_then(|receipt| match receipt {

                None => Ok(None),
                Some(InputDispatchReceipt::Spam(receipt)) => Ok(Some(receipt)),
                Some(InputDispatchReceipt::Busy) => Err("input worker busy".into()),
                Some(InputDispatchReceipt::Cancelled) => Err("input cancelled before send".to_string()),
                _ => Err("input dispatcher returned the wrong receipt".to_string()),

            });

        let action = match action {

            Ok(None) => {

                self.pending_spam = Some(PendingSpam {
                    context: self.spam_context.clone(),
                    owner,
                    generation,
                    ball_generation: self.auto_parry.ball_generation,
                    pulses,
                    source_window,
                    cps: None,
                });
                return None;

            }
            Ok(Some(receipt)) => Ok(receipt),
            Err(error) => Err(error),

        };
        self.record_spam(owner, pulses, (self.auto_parry.ball_generation, generation), now, source_window, action)

    }

    fn record_spam(
        &mut self,
        owner: CombatOwner,
        pulses: u32,
        pass: (u64, u64),
        now: Instant,
        source_window: Duration,
        action: Result<SpamReceipt, String>,
    ) -> Option<(u64, u32)> {

        match action {

            Ok(receipt) => {

                let sequence = receipt.sequence;
                let completed = receipt.completed_pulses;
                let missing = receipt.requested_pulses.saturating_sub(receipt.completed_pulses);
                match owner {

                    CombatOwner::ManualSpam => {

                        self.manual_spam.drop_pulses(missing);
                        self.manual_rate.record(now, receipt.completed_pulses);

                    }
                    CombatOwner::AutoSpam => {

                        self.auto_spam.drop_pulses(missing);
                        self.auto_rate.record(now, receipt.completed_pulses);
                        if receipt.completed_pulses > 0 {
                            self.last_auto_spam_pass = Some(pass);
                        }

                    }
                    _ => {}

                }
                if receipt.completed_pulses > 0 {

                    self.record_recent_parries(now, receipt.completed_pulses, source_window);
                    self.state.last_action_source = Some(owner);

                }
                self.state.last_input_result = Some(format_spam(receipt));
                (completed > 0).then_some((sequence, completed))

            }
            Err(error) => {

                match owner {

                    CombatOwner::ManualSpam => self.manual_spam.drop_pulses(pulses),
                    CombatOwner::AutoSpam => self.auto_spam.drop_pulses(pulses),
                    _ => {}

                }
                self.state.last_input_result = Some(error);
                None

            }

        }

    }
}
