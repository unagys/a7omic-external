use super::*;

mod camera;
pub(in crate::games::bladeball::combat) use camera::{CameraContext, PendingCamera};

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dispatch_owner(
        &mut self,
        mut ball: BallTelemetryDto,
        owner: CombatOwner,
        restore: Option<(i32, i32)>,
        contact_rescue: bool,
        external2_mode: bool,
        source_window: Duration,
        settings: &AppSettings,
        auto_activity: FeatureActivity,
        closest_player_distance: Option<f32>,
        now: Instant,
    ) -> BallTelemetryDto {

        if self.pending_input() {

            ball.decision = "single_input_pending".into();
            return ball;

        }
        let rally = self.observe_rally(&ball, now);
        let context = SpamContext {
            owner,
            generation: ball.pass_generation,
            ball_generation: self.auto_parry.ball_generation,
            ball_id: ball.ball_id.clone(),
            character_epoch: self.state.rally_character_epoch,
            fury: self.slashes_fury.charging(),
            charge_started_at: self.slashes_fury.charge_started_at(),
        };
        if self.pending_spam.as_ref().is_some_and(|pending| pending.context.as_ref() != Some(&context)) {

            self.input.service.cancel_spam();
            self.pending_spam = None;

        }
        self.spam_context = Some(context);
        if self.pending_spam.is_some() && !self.finish_pending_spam(&mut ball, settings, now) {

            ball.decision = "spam_input_pending".to_string();
            return ball;

        }

        if self.preparry.blocks()
            && matches!(
                owner,
                CombatOwner::AutoParry
                    | CombatOwner::Triggerbot
                    | CombatOwner::KillPreParry
            )
        {

            let rally = self.observe_rally(&ball, now);
            self.preparry.bind_return(&mut self.action_ledger, &rally);
            self.auto_parry.cancel_pending();
            ball.decision = "preparry_already_submitted".to_string();
            return ball;

        }
        if owner == CombatOwner::AutoParry && self.preparry.pending.is_some() {
            return self.dispatch_preparry(ball, settings, external2_mode, now);
        }
        if external2_mode && owner == CombatOwner::AutoSpam {

            self.manual_spam.pause();
            return self.dispatch_cps_spam(ball, settings, auto_activity, now, source_window);

        }
        if let Some(restore) = restore {

            debug_assert_eq!(owner, CombatOwner::None);
            self.send_camera_restore(&mut ball, restore, now);

        }

        let auto_parry_ready = self.auto_parry.has_intent();
        let fury_spam = self.slashes_fury.charging();

        let automatic_target_valid = if fury_spam {
            slashes_fury_input_valid(&ball) && ball.slashes_fury_active
        } else {
            automatic_target_guard(&ball).is_none()
        };
        let manual_pulses = self.manual_spam.tick(
            owner == CombatOwner::ManualSpam && !self.input.blocked(),
            settings.manual_spam.target_cps,
            now,
        );

        let auto_spam_rps = if fury_spam {
            slashes_fury_rate(settings.auto_spam.slashes_fury_rps, ball.game_fps)
        } else {
            external_auto_spam_rps(settings.auto_spam.rps)
        };
        let auto_active = owner == CombatOwner::AutoSpam && automatic_target_valid && !self.input.blocked();
        let fury_start_pulses = self.slashes_fury.start_burst_pulses();
        let fury_starting = fury_spam && auto_active && fury_start_pulses > 0;
        let previous_auto_schedule = (self.auto_spam.rate, self.auto_spam.last_tick, self.auto_spam.debt_nanos);

        let auto_pulses = if fury_starting {

            // the caught ball replaces our held primary input immediately.
            self.input.release(ParryType::Keyboard, settings.auto_parry.game_parry_key);
            self.auto_spam.rate = auto_spam_rps;
            self.auto_spam.last_tick = Some(now);
            self.auto_spam.debt_nanos = 0;
            fury_start_pulses

        } else if owner == CombatOwner::AutoSpam
            && automatic_target_valid
            && contact_rescue
            && self.clash_rescue.completed_generation != Some(ball.pass_generation)
            && !self.input.blocked()
        {

            self.auto_spam.pause();
            1

        } else if fury_spam {
            self.auto_spam.tick_burst(auto_active, auto_spam_rps, now, self.slashes_fury.burst_limit())
        } else {
            self.auto_spam.tick(auto_active, auto_spam_rps, now)
        };
        let auto_pulses = if fury_spam {
            self.slashes_fury.limit(auto_pulses, now)
        } else {
            auto_pulses
        };

        match owner {

            CombatOwner::ManualSpam => {

                let sequence = self.dispatch_spam(
                    CombatOwner::ManualSpam,
                    manual_pulses,
                    ParryType::Keyboard,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                    ball.pass_generation,
                    now,
                    source_window,
                );
                if sequence.is_some() {
                    self.kill_pre_parry.consume("other_input_won");
                }

            }
            CombatOwner::AutoSpam => {

                let sequence = self.dispatch_spam(
                    CombatOwner::AutoSpam,
                    auto_pulses,
                    ParryType::Keyboard,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                    ball.pass_generation,
                    now,
                    source_window,
                );
                if let Some((sequence, completed)) = sequence {

                    if fury_spam {
                        self.slashes_fury.record_input(completed, now);
                    }
                    self.kill_pre_parry.consume("other_input_won");
                    ball.decision = if fury_spam { "slashes_fury_spam" } else { "clash_spam" }.to_string();
                    ball.action_sequence = Some(sequence);
                    ball.last_input_result = self.state.last_input_result.clone();

                } else if auto_pulses > 0 && !fury_spam && self.pending_spam.is_none() {

                    // an unsent pulse still owns the next eligible update.
                    self.auto_spam.rate = previous_auto_schedule.0;
                    self.auto_spam.last_tick = previous_auto_schedule.1;
                    self.auto_spam.debt_nanos = previous_auto_schedule.2;

                }
                if contact_rescue && self.spam_pass(&ball) {
                    self.clash_rescue.completed_generation = Some(ball.pass_generation);
                }

            }
            CombatOwner::Triggerbot => {

                let reservation = match self.action_ledger.reserve_primary(&rally, CombatOwner::Triggerbot) {

                    Ok(reservation) => reservation,
                    Err(denied) => {

                        self.auto_parry.cancel_pending();
                        ball.decision = denied.as_str().to_string();
                        return ball;

                    }

                };
                self.start_single(
                    &mut ball,
                    CombatOwner::Triggerbot,
                    settings.triggerbot.parry_type,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                    Some(reservation),
                    source_window,
                    now,
                );

            }
            CombatOwner::AbilityTriggerbot => {

                let (parry_type, key) = ability_trigger_input();
                self.start_single(
                    &mut ball,
                    CombatOwner::AbilityTriggerbot,
                    parry_type,
                    key,
                    external2_mode,
                    None,
                    source_window,
                    now,
                );

            }
            CombatOwner::KillPreParry => {

                let reservation = match self.action_ledger.reserve_primary(&rally, CombatOwner::KillPreParry) {

                    Ok(reservation) => reservation,
                    Err(denied) => {

                        self.auto_parry.cancel_pending();
                        ball.decision = denied.as_str().to_string();
                        return ball;

                    }

                };
                self.start_single(
                    &mut ball,
                    CombatOwner::KillPreParry,
                    settings.auto_parry.parry_type,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                    Some(reservation),
                    source_window,
                    now,
                );

            }
            CombatOwner::AutoParry => {

                if external2_mode
                    && !ball.cooldown_rescue_retry
                    && self.spam_pass(&ball)
                    && self.auto_rate.samples.back().is_some_and(|(at, _)| {
                        now.saturating_duration_since(*at)
                            < manual_period(
                                self.slashes_fury
                                    .handoff_rate(settings.auto_spam.slashes_fury_rps)
                                    .unwrap_or(settings.auto_spam.rps)
                                    .max(1),
                            )
                    })
                {

                    self.auto_parry.defer_intent();
                    ball.decision = "spam_handoff_wait".to_string();
                    return ball;

                }
                if let Some(decision) = auto_parry_target_guard(&ball) {

                    self.auto_parry.cancel_pending();
                    ball.decision = decision.to_string();

                } else if auto_parry_ready {

                    let reserved = if ball.cooldown_rescue_retry {
                        self.action_ledger.reserve_rescue(&rally)
                    } else if ball.deadline_retry {
                        self.action_ledger.reserve_deadline(&rally, &ball)
                    } else {
                        self.action_ledger.reserve_primary(&rally, CombatOwner::AutoParry)
                    };
                    let reservation = match reserved {

                        Ok(reservation) => reservation,
                        Err(denied) => {

                            self.auto_parry.cancel_pending();
                            ball.decision = denied.as_str().to_string();
                            return ball;

                        }

                    };
                    ball = self.start_parry(
                        ball,
                        reservation,
                        settings,
                        auto_activity,
                        source_window,
                        closest_player_distance,
                        now,
                    );

                }

            }
            CombatOwner::None | CombatOwner::AssistAbility => {}

        }
        ball

    }
}
