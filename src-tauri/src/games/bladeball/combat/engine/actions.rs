use super::*;

impl CombatEngine {
    pub(crate) fn prime_fury_handoff(&mut self, ball: &BallTelemetryDto) {
        if self.slashes_fury.released_handoff() {
            // the first return belongs to timed parry or clash, not a target-edge click.
            self.triggerbot
                .prime(ball.ball_id.as_deref(), ball.local_target);
            self.ability_triggerbot
                .prime(ball.ball_id.as_deref(), ball.local_target);
        }
    }

    pub(crate) fn start_fury_reader(
        &mut self,
        process: crate::process::TargetProcess,
    ) -> Result<(), String> {
        self.auto_parry.cache.slashes_fury_reader = Some(
            crate::games::bladeball::auto_parry::FuryReader::spawn(Box::new(process))?,
        );
        Ok(())
    }
    pub(crate) fn set_input_guard(
        &mut self,
        revision: u64,
        guard: std::sync::Arc<dyn Fn() -> bool + Send + Sync>,
    ) {
        if self
            .input
            .revision
            .is_some_and(|previous| previous != revision)
        {
            self.clear_input();
        }
        self.input.revision = Some(revision);
        self.input.guard = Some(guard);
    }

    pub(crate) fn input_diagnostics(
        &mut self,
    ) -> crate::games::bladeball::auto_parry::InputDiagnostics {
        self.input.diagnostics()
    }

    pub(crate) fn ball_connection(&self) -> BallConnection {
        self.input.connection()
    }

    pub fn clear_input(&mut self) {
        self.input.clear();
        self.action_ledger.revoke_policy("policy_revoked");
        self.preparry.cancel("policy_revoked");
        self.reset_rates();
        self.auto_parry.cancel_pending();
        self.operational = false;
        self.clash_rescue = ClashRescue::default();
        self.clash_until = None;
        self.recent_parries.clear();
        self.source_spam.reset();
        self.cursor_clash = CursorClash::default();
        self.kill_pre_parry.reset("input_cleared");
        self.slashes_fury.reset();
        self.state.cursor_target = None;
        self.state.cursor_target_distance = None;
        self.state.cursor_clash_reason = "inactive".to_string();
        self.ability_triggerbot = TriggerLatch::default();
        self.last_auto_spam_dispatch_generation = None;
        self.anti_phantom_latched = false;
        self.anti_phantom_pending_generation = None;
        self.state.owner = CombatOwner::None;
    }

    pub fn reset_profile(&mut self) {
        let auth = self.input.auth();
        self.clear_input();
        self.auto_parry.cache.clear_slashes_fury_counter();
        let reader = self.auto_parry.cache.slashes_fury_reader.take();
        *self = Self::with_auth(auth);
        self.auto_parry.cache.slashes_fury_reader = reader;
    }

    pub(in crate::games::bladeball::combat) fn observe_rally(
        &mut self,
        ball: &BallTelemetryDto,
        now: Instant,
    ) -> RallySnapshot {
        let snapshot = self.rally.observe(ball, now);
        self.state.rally_session_epoch = snapshot.session_epoch;
        self.state.rally_round_epoch = snapshot.round_epoch;
        self.state.rally_ball_lifecycle = snapshot.ball_lifecycle;
        self.state.rally_character_epoch = snapshot.character_epoch;
        self.state.rally_observation_revision = snapshot.observation_revision;
        self.state.rally_observation_quality = snapshot.observation_quality.as_str().to_string();
        self.state.rally_exchange_id = snapshot.exchange_id;
        self.state.rally_motion_epoch = snapshot.motion_epoch;
        self.state.rally_threat_id = snapshot.threat_id;
        self.state.rally_reason = snapshot.reason.to_string();
        self.state.multi_ball_status = snapshot.multi_ball_status.to_string();
        snapshot
    }

    pub(crate) fn dispatch_single(
        &mut self,
        owner: CombatOwner,
        parry_type: ParryType,
        key: u16,
        external2_mode: bool,
    ) -> SingleDispatchOutcome {
        self.input.sync_config(parry_type, key);
        let action = self.input.send_input(InputRequest::Parry {
            press: InputPress::NoHold,
            mode: input_mode(external2_mode),
            parry_type,
            key,
        });
        match action {
            Ok(InputDispatchReceipt::Parry(receipt)) => {
                self.state.last_input_result = Some(format_single(receipt));
                if receipt.sent == 0 {
                    return SingleDispatchOutcome::Busy;
                }
                self.state.last_action_source = Some(owner);
                SingleDispatchOutcome::Submitted(receipt)
            }
            Ok(InputDispatchReceipt::Cancelled) => {
                self.state.last_input_result = Some("input cancelled before send".to_string());
                SingleDispatchOutcome::Cancelled
            }
            Ok(_) => {
                let error = "input dispatcher returned the wrong receipt".to_string();
                self.state.last_input_result = Some(error.clone());
                SingleDispatchOutcome::Rejected(error)
            }
            Err(error) => {
                self.state.last_input_result = Some(error.clone());
                SingleDispatchOutcome::Rejected(error)
            }
        }
    }

    pub(crate) fn next_anti_phantom(
        &mut self,
        enabled: bool,
        mode: AntiPhantomMode,
        ball: &BallTelemetryDto,
        operational: bool,
    ) -> Option<AntiPhantomMode> {
        if !enabled || !ball.phantom_active {
            self.anti_phantom_latched = false;
            self.anti_phantom_pending_generation = None;
            return None;
        }
        if self.anti_phantom_latched || !operational {
            return None;
        }
        if mode == AntiPhantomMode::Teleport && (!ball.real_ball || ball.position.is_none()) {
            return None;
        }

        self.anti_phantom_latched = true;
        self.anti_phantom_pending_generation = Some(ball.pass_generation);
        Some(mode)
    }

    pub(crate) fn commit_anti_phantom_intent(&mut self) {
        let pending = self.anti_phantom_pending_generation.take();
        if pending == Some(self.auto_parry.pass_generation) {
            self.auto_parry.suppress_intent();
        }
    }

    pub(crate) fn record_anti_phantom_teleport(
        &mut self,
        result: Result<(), String>,
    ) -> CombatStateDto {
        match result {
            Ok(()) => {
                self.commit_anti_phantom_intent();
                self.state.last_action_source = Some(CombatOwner::AutoParry);
                self.state.last_input_result = Some("anti phantom teleport applied".to_string());
            }
            Err(error) => {
                self.anti_phantom_latched = false;
                self.anti_phantom_pending_generation = None;
                self.state.last_input_result =
                    Some(format!("anti phantom teleport failed: {error}"));
            }
        }

        self.state.clone()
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
        self.input.sync_config(parry_type, key);
        let fury_spam = owner == CombatOwner::AutoSpam && self.slashes_fury.charging();
        let action = self
            .input
            .send_input(InputRequest::Spam {
                mode: input_mode(external2_mode),
                parry_type,
                key,
                pulses,
                alternate_devices: false,
                press: InputPress::NoHold,
            })
            .and_then(|receipt| match receipt {
                InputDispatchReceipt::Spam(receipt) => Ok(receipt),
                InputDispatchReceipt::Cancelled => Err("input cancelled before send".to_string()),
                _ => Err("input dispatcher returned the wrong receipt".to_string()),
            });
        match action {
            Ok(receipt) => {
                let sequence = receipt.sequence;
                let completed = receipt.completed_pulses;
                if fury_spam {
                    self.slashes_fury.record_input(
                        completed + u32::from(!receipt.sent_events.is_multiple_of(2)),
                    );
                }
                let missing = receipt
                    .requested_pulses
                    .saturating_sub(receipt.completed_pulses);
                match owner {
                    CombatOwner::ManualSpam => {
                        self.manual_spam.drop_pulses(missing);
                        self.manual_rate.record(now, receipt.completed_pulses);
                    }
                    CombatOwner::AutoSpam => {
                        self.auto_spam.drop_pulses(missing);
                        self.auto_rate.record(now, receipt.completed_pulses);
                        if receipt.completed_pulses > 0 {
                            self.last_auto_spam_dispatch_generation = Some(generation);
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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_state(
        &mut self,
        owner: CombatOwner,
        activity: CombatActivity,
        triggerbot_armed: bool,
        ability_triggerbot_armed: bool,
        auto_spam_armed: bool,
        triggerbot_pending_ms: Option<u64>,
        ability_triggerbot_pending_ms: Option<u64>,
        auto_spam_ball_window: Option<f32>,
        auto_spam_target_window: Option<f32>,
        source_decision: SourceSpamDecision,
        closest_player_distance: Option<f32>,
        ball: &BallTelemetryDto,
        now: Instant,
    ) {
        self.state.owner = owner;
        self.state.observed_ball_target = ball.target.clone();
        self.state.activity = activity;
        self.state.detector_state = detector_state(ball, self.input.blocked()).to_string();
        self.state.triggerbot_armed = triggerbot_armed;
        self.state.ability_triggerbot_armed = ability_triggerbot_armed;
        self.state.auto_spam_armed = auto_spam_armed;
        self.state.auto_parry_armed = self.auto_parry.has_intent() || ball.pass_phase == "armed";
        self.state.kill_pre_parry_armed = self.kill_pre_parry.armed();
        self.state.kill_pre_parry_reason = self.kill_pre_parry.reason().to_string();
        self.state.kill_pre_parry_victim = self.kill_pre_parry.victim().map(str::to_string);
        self.preparry.publish(&mut self.state);
        self.state.triggerbot_pending_ms = triggerbot_pending_ms;
        self.state.ability_triggerbot_pending_ms = ability_triggerbot_pending_ms;
        self.state.auto_spam_ball_window = auto_spam_ball_window;
        self.state.auto_spam_target_window = auto_spam_target_window;
        self.state.combat_logic_mode = self
            .config
            .map(|config| config.logic_mode)
            .unwrap_or_default();
        self.state.source_targeted_ball_counter = source_decision.targeted_ball_counter;
        self.state.source_auto_spam_reason = if source_decision.reason.is_empty() {
            "inactive".to_string()
        } else {
            source_decision.reason.to_string()
        };
        self.state.source_auto_spam_dynamic_distance = source_decision.dynamic_distance;
        self.state.source_auto_spam_ping_scale = source_decision.ping_scale;
        self.state.closest_player_distance = closest_player_distance;
        self.state.active_special_signal = active_special_signal(ball).map(str::to_string);
        self.state.manual_spam_actual_rps = self.manual_rate.value(now);
        self.state.auto_spam_actual_rps = self.auto_rate.value(now);
        self.state.manual_spam_dropped_pulses = self.manual_spam.dropped();
        self.state.auto_spam_dropped_pulses = self.auto_spam.dropped;
        let (ledger_state, ledger_reason, action_id, ledger_owner, policy_epoch) =
            self.action_ledger.status();
        self.state.primary_action_id = action_id;
        self.state.primary_ledger_owner = ledger_owner;
        self.state.primary_ledger_state = ledger_state.to_string();
        self.state.primary_ledger_reason = ledger_reason.to_string();
        self.state.policy_epoch = policy_epoch;
        self.state.updated_at_ms = unix_ms();
    }

    pub(crate) fn reset_rates(&mut self) {
        self.manual_spam.pause();
        self.auto_spam.pause();
        self.manual_rate.clear();
        self.auto_rate.clear();
    }

    pub(crate) fn trigger_delay(&mut self, settings: &AppSettings) -> Duration {
        let milliseconds = if settings.triggerbot.randomized_reaction_time {
            self.random_u16(
                settings.triggerbot.min_reaction_time_ms,
                settings.triggerbot.max_reaction_time_ms,
            )
        } else {
            settings.triggerbot.reaction_time_ms
        };
        Duration::from_millis(u64::from(milliseconds))
    }

    pub(crate) fn ability_trigger_delay(&mut self, settings: &AppSettings) -> Duration {
        let milliseconds = if settings.ability_triggerbot.randomized_reaction_time {
            self.random_u16(
                settings.ability_triggerbot.min_reaction_time_ms,
                settings.ability_triggerbot.max_reaction_time_ms,
            )
        } else {
            settings.ability_triggerbot.reaction_time_ms
        };
        Duration::from_millis(u64::from(milliseconds))
    }

    pub(crate) fn random_u16(&mut self, minimum: u16, maximum: u16) -> u16 {
        if minimum >= maximum {
            return minimum;
        }
        if self.rng_state == 0 {
            self.rng_state =
                unix_ms() ^ (u64::from(std::process::id())).rotate_left(21) ^ 0x6a09_e667_f3bc_c909;
        }
        self.rng_state ^= self.rng_state << 13;
        self.rng_state ^= self.rng_state >> 7;
        self.rng_state ^= self.rng_state << 17;
        let span = u64::from(maximum - minimum) + 1;
        minimum + (self.rng_state % span) as u16
    }

    pub(crate) fn prune_recent_parries(&mut self, now: Instant, source_window: Duration) {
        while self
            .recent_parries
            .front()
            .is_some_and(|parry| now.saturating_duration_since(*parry) >= source_window)
        {
            self.recent_parries.pop_front();
        }
    }

    pub(crate) fn record_recent_parries(
        &mut self,
        now: Instant,
        count: u32,
        source_window: Duration,
    ) {
        self.prune_recent_parries(now, source_window);
        for _ in 0..count {
            if self.recent_parries.len() >= 8 {
                break;
            }
            self.recent_parries.push_back(now);
        }
    }
}

impl CombatEngine {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        Self {
            input: InputDispatcher::with_auth(auth),
            ..Self::default()
        }
    }

    pub(super) fn sync_config(&mut self, settings: &AppSettings, now: Instant) -> bool {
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
            self.action_ledger.revoke_policy("config_changed");
            self.preparry.cancel("config_changed");
            self.reset_rates();
            self.auto_parry.cancel_pending();
            self.kill_pre_parry.reset("config_changed");
            self.slashes_fury.reset();
        }
        if logic_mode_changed {
            self.clash_rescue = ClashRescue::default();
            self.clash_until = None;
            self.recent_parries.clear();
            self.source_spam.reset();
            self.cursor_clash = CursorClash::default();
            self.last_auto_spam_dispatch_generation = None;
        }
        self.config = Some(next_config);
        config_changed
    }
}

impl CombatEngine {
    pub(crate) fn auto_activity(
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        closest_player_distance: Option<f32>,
        input_allowed: bool,
    ) -> FeatureActivity {
        FeatureActivity {
            auto_parry: activity.auto_parry,
            humanizer: activity.humanizer,
            auto_curve: activity.auto_curve
                && settings.combat_logic_mode != CombatLogicMode::External2,
            slashes_fury: slashes_fury_enabled(settings, activity),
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
        }
    }
}
