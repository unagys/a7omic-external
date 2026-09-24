use super::*;

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        ping_ms: Option<f32>,
        render_fps: Option<f32>,
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        players: &PlayerRosterSnapshot,
        closest_player_distance: Option<f32>,
        input_allowed: bool,
        poll_interval_ms: f32,
        now: Instant,
    ) -> Result<CombatUpdate, String> {
        let config_changed = self.sync_config(settings, now);
        let auto_activity = Self::auto_activity(
            settings,
            activity,
            guards,
            closest_player_distance,
            input_allowed,
        );
        let mut ball = match self.auto_parry.evaluate(
            process,
            workspace,
            local_player,
            ping_ms,
            render_fps,
            &settings.auto_parry,
            auto_activity,
            poll_interval_ms,
            now,
        ) {
            Ok(ball) => ball,
            Err(error) => {
                self.input.observe_ball(&BallTelemetryDto::default());
                self.clear_input();
                self.triggerbot
                    .interrupt(activity.triggerbot, input_allowed);
                self.ability_triggerbot
                    .interrupt(activity.ability_triggerbot, input_allowed);
                return Err(error);
            }
        };
        if config_changed {
            self.triggerbot
                .prime(ball.ball_id.as_deref(), ball.local_target);
            self.ability_triggerbot
                .prime(ball.ball_id.as_deref(), ball.local_target);
        }
        let rally = self.observe_rally(&ball, now);
        self.preparry
            .observe_lifecycle(&ball, self.auto_parry.tracked_player_model, &rally);
        self.preparry.bind_return(&mut self.action_ledger, &rally);

        self.kill_pre_parry.observe(
            settings.auto_parry.kill_pre_parry && activity.auto_parry,
            local_player,
            players,
            &ball,
            unix_ms(),
            now,
        );

        let operational = input_allowed && ball.local_alive;
        let source_window =
            Duration::from_millis(u64::from(settings.auto_spam.tuning.source_parry_window_ms));
        let fury_ready = self.slashes_fury.observe(
            slashes_fury_enabled(settings, activity),
            input_allowed,
            &ball,
            now,
        );
        ball.slashes_fury_active = self.slashes_fury.blocks_auto_parry();
        if ball.slashes_fury_active {
            self.auto_parry.cancel_pending();
        }
        self.prime_fury_handoff(&ball);
        let selected_target_distance = self.cursor_target().and_then(|target| {
            players
                .players
                .iter()
                .find(|player| target.matches(player) && player.health > 0.0)
                .map(|player| player.distance)
        });
        let spam_player_distance = if settings.combat_logic_mode == CombatLogicMode::External2 {
            selected_target_distance
        } else {
            self.slashes_fury
                .spam_player_distance(selected_target_distance, closest_player_distance)
        };
        if !ball.local_alive {
            self.set_cursor_target(workspace, 0, None);
        }
        let trigger_speed = ball.stable_speed.or(ball.derived_speed).or(ball.speed);
        let trigger_block = trigger_guard(&ball, guards.triggerbot);
        let trigger_eligible = (!settings.triggerbot.no_click_on_spawn
            || trigger_speed.is_some_and(|speed| speed >= settings.triggerbot.minimum_speed))
            && trigger_block.is_none();
        let reaction_delay = if activity.triggerbot
            && ball.local_target
            && ball.snapshot_consistent
            && trigger_eligible
            && self.triggerbot.pending_at.is_none()
        {
            self.trigger_delay(settings)
        } else {
            Duration::from_millis(u64::from(settings.triggerbot.reaction_time_ms))
        };
        let trigger = self.triggerbot.observe(
            activity.triggerbot,
            operational,
            ball.ball_id.as_deref(),
            ball.local_target,
            ball.snapshot_consistent,
            trigger_eligible,
            settings.triggerbot.no_click_on_spawn,
            reaction_delay,
            now,
        );
        let ability_trigger_speed = trigger_speed;
        let ability_trigger_block = trigger_guard(&ball, guards.ability_triggerbot);
        let ability_trigger_eligible = (!settings.ability_triggerbot.no_click_on_spawn
            || ability_trigger_speed
                .is_some_and(|speed| speed >= settings.ability_triggerbot.minimum_speed))
            && ability_trigger_block.is_none();
        let ability_reaction_delay = if activity.ability_triggerbot
            && ball.local_target
            && ball.snapshot_consistent
            && ability_trigger_eligible
            && self.ability_triggerbot.pending_at.is_none()
        {
            self.ability_trigger_delay(settings)
        } else {
            Duration::from_millis(u64::from(settings.ability_triggerbot.reaction_time_ms))
        };
        let ability_trigger = self.ability_triggerbot.observe(
            activity.ability_triggerbot,
            operational,
            ball.ball_id.as_deref(),
            ball.local_target,
            ball.snapshot_consistent,
            ability_trigger_eligible,
            settings.ability_triggerbot.no_click_on_spawn,
            ability_reaction_delay,
            now,
        );
        if let Some(mode) = self.next_anti_phantom(
            guards.auto_parry.anti_phantom,
            settings.auto_parry.anti_phantom_mode,
            &ball,
            operational,
        ) {
            self.reset_rates();
            let anti_phantom_teleport = mode == AntiPhantomMode::Teleport;
            if anti_phantom_teleport {
                self.state.last_input_result = Some("anti phantom teleport pending".to_string());
                ball.decision = "phantom_teleport_pending".to_string();
            } else {
                let outcome = self.dispatch_single(
                    CombatOwner::AutoParry,
                    ParryType::Keyboard,
                    __ANTI_PHANTOM_ABILITY_KEY,
                    true,
                );
                ball.decision = match outcome {
                    SingleDispatchOutcome::Submitted(receipt) => {
                        ball.action_sequence = Some(receipt.sequence);
                        self.commit_anti_phantom_intent();
                        "phantom_q_sent"
                    }
                    SingleDispatchOutcome::Busy => {
                        self.anti_phantom_latched = false;
                        self.anti_phantom_pending_generation = None;
                        "phantom_q_busy"
                    }
                    SingleDispatchOutcome::Cancelled => {
                        self.anti_phantom_latched = false;
                        self.anti_phantom_pending_generation = None;
                        "phantom_q_cancelled"
                    }
                    SingleDispatchOutcome::Rejected(error) => {
                        self.anti_phantom_latched = false;
                        self.anti_phantom_pending_generation = None;
                        ball.last_input_result = Some(error);
                        "phantom_q_failed"
                    }
                }
                .to_string();
            }
            self.finish_state(
                CombatOwner::AutoParry,
                activity,
                trigger.armed,
                ability_trigger.armed,
                false,
                trigger.pending_ms,
                ability_trigger.pending_ms,
                None,
                None,
                SourceSpamDecision::default(),
                closest_player_distance,
                &ball,
                now,
            );
            self.input.observe_ball(&ball);
            return Ok(CombatUpdate {
                ball,
                combat: self.state.clone(),
                anti_phantom_teleport,
            });
        }
        if !operational {
            self.preparry.cancel("input_blocked");
            self.kill_pre_parry.reset(if input_allowed {
                "local_inactive"
            } else {
                "input_blocked"
            });
            if self.operational {
                self.input.clear();
            }
            self.operational = false;
            self.clash_until = None;
            self.reset_rates();
            if self.auto_parry.has_intent() {
                self.auto_parry.defer_intent();
                ball.decision = "input_blocked".to_string();
            }
            self.auto_parry.cancel_pending();
            self.finish_state(
                CombatOwner::None,
                activity,
                trigger.armed,
                ability_trigger.armed,
                false,
                trigger.pending_ms,
                ability_trigger.pending_ms,
                None,
                None,
                SourceSpamDecision::default(),
                closest_player_distance,
                &ball,
                now,
            );
            return Ok(CombatUpdate {
                ball,
                combat: self.state.clone(),
                anti_phantom_teleport: false,
            });
        }
        if !self.operational {
            self.reset_rates();
        }
        self.operational = true;

        let manual_ready = activity.manual_spam;
        self.prune_recent_parries(now, source_window);
        let modern_mode = settings.combat_logic_mode == CombatLogicMode::Modern;
        let external2_mode = settings.combat_logic_mode == CombatLogicMode::External2;
        let spam_windows = auto_spam_windows(&ball, settings);
        let physical_clash = ball.clash_ready;
        let live_clash = modern_mode
            && clash_signal_ready_with_tuning(
                &ball,
                spam_player_distance,
                spam_windows,
                physical_clash,
                &settings.auto_spam.tuning,
            );
        if live_clash {
            self.clash_until = Some(
                now + Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms)),
            );
        } else if !modern_mode {
            self.clash_until = None;
        }
        let clash_latched = modern_mode && self.clash_until.is_some_and(|until| now <= until);
        if modern_mode {
            ball.clash_ready = auto_spam_ready(
                &ball,
                spam_player_distance,
                spam_windows,
                live_clash || clash_latched,
            );
        }
        let contact_rescue = modern_mode
            && clash_rescue_ready_with_tuning(
                self.clash_rescue,
                &ball,
                spam_player_distance,
                physical_clash,
                now,
                &settings.auto_spam.tuning,
            );
        let recent_source_spam = source_auto_spam_ready(
            &ball,
            spam_player_distance,
            spam_windows,
            self.recent_parries.len(),
        );
        let modern_source_spam = modern_mode && recent_source_spam;
        let post_ready = modern_mode
            && post_parry_spam_ready_with_tuning(
                activity.auto_parry,
                &ball,
                self.clash_rescue,
                contact_rescue,
                now,
                &settings.auto_spam.tuning,
            );
        let same_generation_parry =
            modern_mode && same_generation_spam_blocked(self.clash_rescue, ball.pass_generation);
        let mut source_decision = self.spam_decision(
            workspace,
            &mut ball,
            spam_player_distance,
            settings,
            activity,
            guards,
            recent_source_spam,
            now,
        );
        if fury_ready {
            source_decision.ready = true;
            source_decision.reason = "slashes_fury_charge";
        } else if self.slashes_fury.blocks_normal_spam() {
            source_decision.ready = false;
            source_decision.reason = self.slashes_fury.wait_reason();
        }
        let auto_block = auto_spam_guard(&ball, guards.auto_spam);
        let normal_auto_spam_ready = activity.auto_spam
            && !self.slashes_fury.blocks_normal_spam()
            && if external2_mode {
                let target_guard = if source_decision.predictive_return {
                    auto_parry_target_guard(&ball)
                } else {
                    automatic_target_guard(&ball)
                };
                auto_block.is_none()
                    && source_decision.ready
                    && ball.local_alive
                    && target_guard.is_none()
            } else if !modern_mode {
                auto_block.is_none()
                    && source_decision.ready
                    && auto_spam_can_own_with_cooldown(
                        activity.auto_parry,
                        external2_mode,
                        false,
                        &ball,
                    )
            } else {
                auto_block.is_none() && modern_source_spam && post_ready && !same_generation_parry
            };
        let auto_spam_ready_to_own = fury_ready || normal_auto_spam_ready;
        if self.auto_parry.has_intent() {
            if let Some(decision) = auto_parry_target_guard(&ball) {
                self.auto_parry.cancel_pending();
                ball.decision = decision.to_string();
            } else if let Some((decision, suppress)) = auto_parry_guard(&ball, guards.auto_parry) {
                if suppress {
                    self.auto_parry.suppress_intent();
                } else {
                    self.auto_parry.defer_intent();
                }
                ball.decision = decision.to_string();
            } else if triggerbot_can_override_auto_parry(
                trigger.fire,
                activity.triggerbot,
                settings.triggerbot.auto_turn_off_auto_parry,
            ) {
                self.auto_parry.suppress_intent();
                ball.decision = "triggerbot_override".to_string();
            }
        }
        let auto_parry_ready = self.auto_parry.has_intent();
        let kill_pre_parry_block = auto_parry_guard(&ball, guards.auto_parry)
            .map(|(reason, _)| reason)
            .or_else(|| automatic_target_guard(&ball));
        let kill_pre_parry_ready = settings.auto_parry.kill_pre_parry
            && activity.auto_parry
            && self.kill_pre_parry.ready(
                &ball,
                settings.auto_parry.kill_pre_parry_minimum_speed,
                self.input.blocked(),
                kill_pre_parry_block,
                now,
            );
        let auto_ready = fury_ready
            || (auto_spam_ready_to_own
                && (external2_mode
                    || !auto_spam_yields_to_cooldown_rescue(
                        external2_mode,
                        auto_parry_ready,
                        &ball,
                    )));
        let auto_parry_owned = auto_parry_ready;
        let ability_triggerbot_owned = ability_trigger.fire;
        let triggerbot_owned =
            trigger.fire && (!auto_parry_owned || settings.triggerbot.auto_turn_off_auto_parry);
        let mut owner = choose_owner(
            manual_ready,
            auto_ready,
            ability_triggerbot_owned,
            triggerbot_owned,
            kill_pre_parry_ready,
            auto_parry_owned,
        );
        let lead_ms = self
            .auto_parry
            .preparry_lead(&ball, &settings.auto_parry, auto_activity);
        let preparry_ready = if activity.auto_parry
            && settings.auto_parry.preparry_enabled
            && !self.input.blocked()
            && !self.auto_parry.input_ack_state.blocks_spam()
            && auto_parry_guard(&ball, guards.auto_parry).is_none()
        {
            self.preparry.observe(
                &ball,
                players,
                self.auto_parry.tracked_player_model,
                lead_ms,
                unix_ms(),
                now,
            )
        } else {
            self.preparry.cancel("disabled_or_guarded");
            false
        };
        if self.preparry.blocks()
            && matches!(
                owner,
                CombatOwner::AutoParry
                    | CombatOwner::Triggerbot
                    | CombatOwner::KillPreParry
                    | CombatOwner::AutoSpam
            )
        {
            self.auto_parry.cancel_pending();
            owner = CombatOwner::None;
            ball.decision = "preparry_already_submitted".to_string();
        } else if preparry_ready && owner == CombatOwner::None {
            owner = CombatOwner::AutoParry;
        } else {
            self.preparry.pending = None;
        }
        let restore = if matches!(owner, CombatOwner::None | CombatOwner::AutoParry) {
            self.auto_parry.take_restore(now)
        } else {
            None
        };
        if owner == CombatOwner::None && restore.is_some() {
            owner = CombatOwner::AutoParry;
        }

        if owner == CombatOwner::KillPreParry && auto_parry_ready {
            self.auto_parry.cancel_pending();
            ball.decision = "kill_pre_parry_owned".to_string();
        } else if owner != CombatOwner::AutoParry
            && !((external2_mode || fury_ready) && owner == CombatOwner::AutoSpam)
            && auto_parry_ready
        {
            self.auto_parry.suppress_intent();
            ball.decision = "suppressed".to_string();
        }

        let speculative = owner == CombatOwner::AutoParry && self.preparry.pending.is_some();
        if speculative
            && !self.revalidate_preparry(process, workspace, local_player, &ball, players, now)?
        {
            self.preparry.cancel("dispatch_context_changed");
            owner = CombatOwner::None;
        }
        let slashes_fury_dispatch = owner == CombatOwner::AutoSpam && fury_ready;
        if !speculative
            && ((owner == CombatOwner::AutoParry && auto_parry_ready)
                || owner == CombatOwner::Triggerbot
                || owner == CombatOwner::KillPreParry
                || (external2_mode && owner == CombatOwner::AutoSpam)
                || slashes_fury_dispatch)
            && !self.revalidate_parry(
                process,
                workspace,
                local_player,
                &mut ball,
                input_allowed,
                settings,
                (owner == CombatOwner::AutoSpam)
                    .then_some(spam_player_distance)
                    .flatten(),
                now,
            )?
        {
            owner = CombatOwner::None;
        } else {
            self.observe_rally(&ball, Instant::now());
        }

        let dispatch_started = Instant::now();
        ball = self.dispatch_owner(
            ball,
            owner,
            restore,
            contact_rescue,
            external2_mode,
            source_window,
            settings,
            auto_activity,
            spam_player_distance,
            now,
        );
        ball.timings.dispatch_us = dispatch_started.elapsed().as_micros() as u64;

        let (auto_spam_ball_window, auto_spam_target_window) = spam_windows
            .map(|(ball_window, target_window)| (Some(ball_window), Some(target_window)))
            .unwrap_or((None, None));
        self.finish_state(
            owner,
            activity,
            trigger.armed,
            ability_trigger.armed,
            auto_ready,
            trigger.pending_ms,
            ability_trigger.pending_ms,
            auto_spam_ball_window,
            auto_spam_target_window,
            source_decision,
            closest_player_distance,
            &ball,
            now,
        );
        self.input.observe_ball(&ball);
        Ok(CombatUpdate {
            ball,
            combat: self.state.clone(),
            anti_phantom_teleport: false,
        })
    }
}
