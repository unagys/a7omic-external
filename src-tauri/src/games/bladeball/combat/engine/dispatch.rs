use super::*;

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
        if external2_mode && owner == CombatOwner::AutoSpam {
            self.manual_spam.pause();
            return self.dispatch_cps_spam(ball, settings, auto_activity, now, source_window);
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
            settings
                .auto_spam
                .slashes_fury_rps
                .clamp(1, __SLASHES_FURY_RPS)
        } else {
            external_auto_spam_rps(settings.auto_spam.rps)
        };
        let auto_active =
            owner == CombatOwner::AutoSpam && automatic_target_valid && !self.input.blocked();
        let fury_starting = fury_spam && auto_active && self.slashes_fury.take_start_burst();
        let auto_pulses = if fury_starting {
            self.auto_spam.rate = auto_spam_rps;
            self.auto_spam.last_tick = Some(now);
            self.auto_spam.debt_nanos = 0;
            __SLASHES_FURY_START_BURST
        } else if owner == CombatOwner::AutoSpam
            && automatic_target_valid
            && contact_rescue
            && self.clash_rescue.completed_generation != Some(ball.pass_generation)
            && !self.input.blocked()
        {
            self.auto_spam.pause();
            1
        } else if fury_spam {
            self.auto_spam
                .tick_burst(auto_active, auto_spam_rps, now, __SLASHES_FURY_START_BURST)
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
                    settings.manual_spam.parry_type,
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
                    settings.auto_spam.parry_type,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                    ball.pass_generation,
                    now,
                    source_window,
                );
                if let Some((sequence, _)) = sequence {
                    self.kill_pre_parry.consume("other_input_won");
                    ball.decision = if fury_spam {
                        "slashes_fury_spam"
                    } else {
                        "clash_spam"
                    }
                    .to_string();
                    ball.action_sequence = Some(sequence);
                    ball.last_input_result = self.state.last_input_result.clone();
                }
                if contact_rescue
                    && self.last_auto_spam_dispatch_generation == Some(ball.pass_generation)
                {
                    self.clash_rescue.completed_generation = Some(ball.pass_generation);
                }
            }
            CombatOwner::Triggerbot => {
                if self.dispatch_single(
                    CombatOwner::Triggerbot,
                    settings.triggerbot.parry_type,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                ) {
                    self.kill_pre_parry.consume("other_input_won");
                }
            }
            CombatOwner::AbilityTriggerbot => {
                let (parry_type, key) = ability_trigger_input();
                if self.dispatch_single(
                    CombatOwner::AbilityTriggerbot,
                    parry_type,
                    key,
                    external2_mode,
                ) {
                    self.kill_pre_parry.consume("other_input_won");
                }
            }
            CombatOwner::KillPreParry => {
                let sent = self.dispatch_single(
                    CombatOwner::KillPreParry,
                    settings.auto_parry.parry_type,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                );
                if sent {
                    self.auto_parry
                        .commit_external_parry(ball.pass_generation, now);
                    self.kill_pre_parry.consume("fired");
                    self.record_recent_parries(now, 1, source_window);
                    ball.decision = "kill_pre_parry_fired".to_string();
                    ball.last_input_result = self.state.last_input_result.clone();
                } else {
                    ball.decision = "kill_pre_parry_input_failed".to_string();
                }
            }
            CombatOwner::AutoParry => {
                if external2_mode
                    && self.last_auto_spam_dispatch_generation == Some(ball.pass_generation)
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
                if let Some((x, y)) = restore
                    && let Err(error) = self.input.send_input(InputRequest::MoveMouse { x, y })
                {
                    self.state.last_input_result = Some(error);
                }
                if let Some(decision) = auto_parry_target_guard(&ball) {
                    self.auto_parry.cancel_pending();
                    ball.decision = decision.to_string();
                } else if auto_parry_ready {
                    self.input.sync_config(
                        settings.auto_parry.parry_type,
                        settings.auto_parry.game_parry_key,
                    );
                    ball = self.auto_parry.dispatch_ready(
                        ball,
                        &settings.auto_parry,
                        auto_activity,
                        &mut self.input,
                        now,
                    );
                    self.state.last_input_result = ball.last_input_result.clone();
                    if matches!(
                        ball.decision.as_str(),
                        "fired" | "input_unconfirmed" | "input_retry_fired"
                    ) {
                        self.kill_pre_parry.consume("normal_parry_won");
                        self.record_recent_parries(now, 1, source_window);
                        self.clash_rescue = ClashRescue {
                            generation: Some(ball.pass_generation),
                            action_at: Some(now),
                            seeded: clash_rescue_seed_with_tuning(
                                &ball,
                                closest_player_distance,
                                &settings.auto_spam.tuning,
                            ),
                            completed_generation: None,
                        };
                        self.state.last_action_source = Some(CombatOwner::AutoParry);
                    }
                }
            }
            CombatOwner::None => {}
        }
        ball
    }
}

impl CombatEngine {
    pub(super) fn revalidate_parry(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        ball: &mut BallTelemetryDto,
        input_allowed: bool,
        now: Instant,
    ) -> Result<bool, String> {
        let revalidation_started = Instant::now();
        let focus_current = process.target_foreground().unwrap_or(input_allowed);
        let expected_ball_id = ball.ball_id.clone();
        let slashes_fury = self.slashes_fury.charging() && ball.slashes_fury_active;
        let context_current = if slashes_fury {
            if focus_current && input_allowed {
                let (valid, counter) = self.auto_parry.revalidate_slashes_fury_dispatch(
                    process,
                    workspace,
                    local_player,
                    expected_ball_id.as_deref(),
                    now,
                )?;
                let lost_counter = ball.slashes_fury_counter.is_some() && counter.is_none();
                ball.slashes_fury_counter = counter;
                let ready = self.slashes_fury.observe(true, valid, ball, Instant::now());
                ball.slashes_fury_active = self.slashes_fury.blocks_auto_parry();
                valid && !lost_counter && ready
            } else {
                false
            }
        } else {
            focus_current
                && input_allowed
                && self.auto_parry.revalidate_dispatch(
                    process,
                    workspace,
                    local_player,
                    expected_ball_id.as_deref(),
                    now,
                )?
        };
        ball.timings.revalidation_us = revalidation_started.elapsed().as_micros() as u64;
        if !context_current {
            if slashes_fury {
                ball.slashes_fury_active = self.slashes_fury.blocks_auto_parry();
            }
            self.auto_parry.cancel_pending();
            ball.decision = if focus_current {
                "dispatch_context_changed"
            } else {
                "focus_changed"
            }
            .to_string();
        }
        Ok(context_current)
    }
}
