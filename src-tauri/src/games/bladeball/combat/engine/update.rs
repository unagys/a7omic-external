use super::*;

impl CombatEngine {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        Self {
            input: InputDispatcher::with_auth(auth),
            ..Self::default()
        }
    }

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
        closest_player_distance: Option<f32>,
        input_allowed: bool,
        poll_interval_ms: f32,
        now: Instant,
    ) -> Result<CombatUpdate, String> {
        if let Some(error) = self.input.begin_tick(now) {
            self.state.last_input_result = Some(error);
        }
        let next_config = CombatConfig::from_settings(settings);
        let config_changed = self.config.is_some_and(|current| current != next_config);
        let logic_mode_changed = self
            .config
            .is_some_and(|current| current.logic_mode != next_config.logic_mode);
        if config_changed {
            self.input.invalidate_config();
            self.reset_rates();
            self.auto_parry.cancel_pending();
        }
        if logic_mode_changed {
            self.clash_rescue = ClashRescue::default();
            self.clash_until = None;
            self.recent_parries.clear();
            self.source_spam.reset();
            self.last_auto_spam_dispatch_generation = None;
        }
        self.config = Some(next_config);
        let auto_activity = FeatureActivity {
            auto_parry: activity.auto_parry,
            humanizer: activity.humanizer,
            auto_curve: activity.auto_curve,
            external2_mode: settings.combat_logic_mode == CombatLogicMode::External2,
            randomized_curve_multiplier: guards.auto_parry.randomized_curve_multiplier,
            cooldown_protection: guards.auto_parry.cooldown_protection,
            aerodynamic_slash_detection: guards.auto_parry.aerodynamic_slash_detection,
            anti_phantom: guards.auto_parry.anti_phantom,
            closest_player_distance,
            scan_special_signals: guards.auto_parry.singularity_check
                || guards.auto_parry.dribble_detection
                || guards.auto_parry.bounty_detection
                || guards.auto_parry.aerodynamic_slash_detection
                || guards.auto_parry.telekinesis_detection
                || guards.auto_parry.freeze_detection
                || guards.auto_parry.martyrdom_detection
                || guards.auto_parry.anti_phantom
                || guards.triggerbot.singularity_detection
                || guards.triggerbot.dribble_detection
                || guards.ability_triggerbot.singularity_detection
                || guards.auto_spam.singularity_check
                || guards.auto_spam.dribble_detection
                || guards.auto_spam.pulse_detection,
            input_allowed,
        };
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

        let operational = input_allowed && ball.local_alive;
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
            if self.auto_parry.has_intent() {
                self.auto_parry.suppress_intent();
            }
            let anti_phantom_teleport = mode == AntiPhantomMode::Teleport;
            if anti_phantom_teleport {
                self.state.last_input_result = Some("anti phantom teleport pending".to_string());
                ball.decision = "phantom_teleport_pending".to_string();
            } else {
                let sent = self.dispatch_single(
                    CombatOwner::AutoParry,
                    ParryType::Keyboard,
                    __ANTI_PHANTOM_ABILITY_KEY,
                    true,
                );
                ball.decision = if sent {
                    "phantom_q_sent"
                } else {
                    "phantom_q_failed"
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
        let source_window =
            Duration::from_millis(u64::from(settings.auto_spam.tuning.source_parry_window_ms));
        self.prune_recent_parries(now, source_window);
        let modern_mode = settings.combat_logic_mode == CombatLogicMode::Modern;
        let external2_mode = settings.combat_logic_mode == CombatLogicMode::External2;
        let spam_windows = auto_spam_windows(&ball, settings);
        let auto_block = auto_spam_guard(&ball, guards.auto_spam);
        let physical_clash = ball.clash_ready;
        let live_clash = modern_mode
            && clash_signal_ready_with_tuning(
                &ball,
                closest_player_distance,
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
                closest_player_distance,
                spam_windows,
                live_clash || clash_latched,
            );
        }
        let contact_rescue = modern_mode
            && clash_rescue_ready_with_tuning(
                self.clash_rescue,
                &ball,
                closest_player_distance,
                physical_clash,
                now,
                &settings.auto_spam.tuning,
            );
        let recent_source_spam = source_auto_spam_ready(
            &ball,
            closest_player_distance,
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
        let mut source_decision = if !modern_mode && activity.auto_spam {
            self.source_spam.evaluate(
                process,
                workspace,
                &ball,
                closest_player_distance,
                &settings.auto_spam,
                guards.auto_spam.singularity_check && ball.singularity_active,
                now,
            )
        } else {
            SourceSpamDecision::default()
        };
        if !source_decision.ready
            && source_spam_ready(source_decision.ready, recent_source_spam, external2_mode)
        {
            source_decision.ready = true;
            source_decision.reason = "recent_parries";
        }
        let auto_spam_suppression = if external2_mode && activity.auto_spam {
            self.auto_parry.auto_spam_suppression()
        } else {
            None
        };
        if let Some(reason) = auto_spam_suppression {
            source_decision.ready = false;
            source_decision.reason = reason;
        }
        let auto_ready = activity.auto_spam
            && auto_spam_suppression.is_none()
            && if !modern_mode {
                auto_block.is_none()
                    && source_decision.ready
                    && auto_spam_can_own(activity.auto_parry, &ball)
            } else {
                auto_block.is_none() && modern_source_spam && post_ready && !same_generation_parry
            };
        if self.auto_parry.has_intent() {
            if let Some(decision) = automatic_target_guard(&ball) {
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
        let auto_parry_owned = auto_parry_ready;
        let ability_triggerbot_owned = ability_trigger.fire;
        let triggerbot_owned =
            trigger.fire && (!auto_parry_owned || settings.triggerbot.auto_turn_off_auto_parry);
        let mut owner = choose_owner(
            manual_ready,
            auto_ready,
            ability_triggerbot_owned,
            triggerbot_owned,
            auto_parry_owned,
        );
        let restore = if matches!(owner, CombatOwner::None | CombatOwner::AutoParry) {
            self.auto_parry.take_restore(now)
        } else {
            None
        };
        if owner == CombatOwner::None && restore.is_some() {
            owner = CombatOwner::AutoParry;
        }

        if owner != CombatOwner::AutoParry && auto_parry_ready {
            self.auto_parry.suppress_intent();
            ball.decision = "suppressed".to_string();
        }

        if owner == CombatOwner::AutoParry && auto_parry_ready {
            let focus_current = process.target_foreground().unwrap_or(input_allowed);
            let expected_ball_id = ball.ball_id.clone();
            let context_current = focus_current
                && input_allowed
                && self.auto_parry.revalidate_dispatch(
                    process,
                    workspace,
                    local_player,
                    expected_ball_id.as_deref(),
                    now,
                )?;
            if !context_current {
                self.auto_parry.cancel_pending();
                ball.decision = if focus_current {
                    "dispatch_context_changed"
                } else {
                    "focus_changed"
                }
                .to_string();
                owner = CombatOwner::None;
            }
        }

        ball = self.dispatch_owner(
            ball,
            owner,
            restore,
            contact_rescue,
            external2_mode,
            source_window,
            settings,
            auto_activity,
            closest_player_distance,
            now,
        );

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
