use super::*;

impl CombatEngine {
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
        self.single_result(Some(owner), action)

    }

    pub(in crate::games::bladeball::combat) fn single_result(
        &mut self,
        owner: Option<CombatOwner>,
        action: Result<InputDispatchReceipt, String>,
    ) -> SingleDispatchOutcome {

        match action {

            Ok(InputDispatchReceipt::Parry(receipt)) => {

                self.state.last_input_result = Some(format_single(receipt));
                if receipt.sent == 0 {
                    return SingleDispatchOutcome::Busy;
                }
                if let Some(owner) = owner {
                    self.state.last_action_source = Some(owner);
                }
                SingleDispatchOutcome::Submitted(receipt)

            }
            Ok(InputDispatchReceipt::Busy) => SingleDispatchOutcome::Busy,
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

    pub(in crate::games::bladeball::combat) fn finish_anti_phantom(
        &mut self,
        ball: &mut BallTelemetryDto,
        outcome: SingleDispatchOutcome,
    ) {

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
        .into();

    }

    pub(crate) fn record_anti_phantom_teleport(&mut self, result: Result<(), String>) -> CombatStateDto {

        match result {

            Ok(()) => {

                self.commit_anti_phantom_intent();
                self.state.last_action_source = Some(CombatOwner::AutoParry);
                self.state.last_input_result = Some("anti phantom teleport applied".to_string());

            }
            Err(error) => {

                self.anti_phantom_latched = false;
                self.anti_phantom_pending_generation = None;
                self.state.last_input_result = Some(format!("anti phantom teleport failed: {error}"));

            }

        }

        self.state.clone()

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
        self.state.combat_logic_mode = self.config.map(|config| config.logic_mode).unwrap_or_default();

        self.state.source_targeted_ball_counter = source_decision.targeted_ball_counter;
        self.state.source_auto_spam_reason = if source_decision.reason.is_empty() {
            "inactive".to_string()
        } else {
            source_decision.reason.to_string()
        };
        self.state.source_auto_spam_physical_return = source_decision.physical_return;
        self.state.source_auto_spam_preparry = source_decision.preparry;
        self.state.source_auto_spam_close_spam = source_decision.close_spam;
        self.state.source_auto_spam_clash_ready = source_decision.clash_ready;
        self.state.source_auto_spam_dynamic_distance = source_decision.dynamic_distance;
        self.state.source_auto_spam_ping_scale = source_decision.ping_scale;

        self.state.closest_player_distance = closest_player_distance;
        self.state.active_special_signal = active_special_signal(ball).map(str::to_string);
        self.state.manual_spam_actual_rps = self.manual_rate.value(now);
        self.state.auto_spam_actual_rps = self.auto_rate.value(now);
        self.state.manual_spam_dropped_pulses = self.manual_spam.dropped();
        self.state.auto_spam_dropped_pulses = self.auto_spam.dropped;

        let (ledger_state, ledger_reason, action_id, ledger_owner, policy_epoch) = self.action_ledger.status();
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
            self.random_u16(settings.triggerbot.min_reaction_time_ms, settings.triggerbot.max_reaction_time_ms)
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
            self.rng_state = unix_ms() ^ (u64::from(std::process::id())).rotate_left(21) ^ 0x6a09_e667_f3bc_c909;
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

    pub(crate) fn record_recent_parries(&mut self, now: Instant, count: u32, source_window: Duration) {

        self.prune_recent_parries(now, source_window);
        for _ in 0..count {

            if self.recent_parries.len() >= 8 {
                break;
            }
            self.recent_parries.push_back(now);

        }

    }
}
