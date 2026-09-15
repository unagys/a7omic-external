use super::*;

impl CombatEngine {
    pub(crate) fn ball_connection(&self) -> BallConnection {
        self.input.connection()
    }

    pub fn clear_input(&mut self) {
        self.input.clear();
        self.reset_rates();
        self.auto_parry.cancel_pending();
        self.operational = false;
        self.clash_rescue = ClashRescue::default();
        self.clash_until = None;
        self.recent_parries.clear();
        self.source_spam.reset();
        self.ability_triggerbot = TriggerLatch::default();
        self.last_auto_spam_dispatch_generation = None;
        self.anti_phantom_latched = false;
        self.state.owner = CombatOwner::None;
    }

    pub fn reset_profile(&mut self) {
        let auth = self.input.auth();
        self.clear_input();
        *self = Self::with_auth(auth);
    }

    pub(crate) fn dispatch_single(
        &mut self,
        owner: CombatOwner,
        parry_type: ParryType,
        key: u16,
        external2_mode: bool,
    ) -> bool {
        self.input.sync_config(parry_type, key);
        let action = self
            .input
            .send_input(InputRequest::Parry {
                mode: input_mode(external2_mode),
                parry_type,
                key,
            })
            .and_then(|receipt| match receipt {
                InputDispatchReceipt::Parry(receipt) => Ok(receipt),
                _ => Err("input dispatcher returned the wrong receipt".to_string()),
            });
        match action {
            Ok(receipt) => {
                self.state.last_action_source = Some(owner);
                self.state.last_input_result = Some(format_single(receipt));
                true
            }
            Err(error) => {
                self.state.last_input_result = Some(error);
                false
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
            return None;
        }
        if self.anti_phantom_latched || !operational {
            return None;
        }
        if mode == AntiPhantomMode::Teleport && (!ball.real_ball || ball.position.is_none()) {
            return None;
        }

        self.anti_phantom_latched = true;
        Some(mode)
    }

    pub(crate) fn record_anti_phantom_teleport(
        &mut self,
        result: Result<(), String>,
    ) -> CombatStateDto {
        match result {
            Ok(()) => {
                self.state.last_action_source = Some(CombatOwner::AutoParry);
                self.state.last_input_result = Some("anti phantom teleport applied".to_string());
            }
            Err(error) => {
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
    ) -> Option<u64> {
        if pulses == 0 {
            return None;
        }
        self.input.sync_config(parry_type, key);
        let action = self
            .input
            .send_input(InputRequest::Spam {
                mode: input_mode(external2_mode),
                parry_type,
                key,
                pulses,
            })
            .and_then(|receipt| match receipt {
                InputDispatchReceipt::Spam(receipt) => Ok(receipt),
                _ => Err("input dispatcher returned the wrong receipt".to_string()),
            });
        match action {
            Ok(receipt) => {
                let sequence = receipt.sequence;
                let completed = receipt.completed_pulses;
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
                (completed > 0).then_some(sequence)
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
        self.state.activity = activity;
        self.state.detector_state = detector_state(ball, self.input.blocked()).to_string();
        self.state.triggerbot_armed = triggerbot_armed;
        self.state.ability_triggerbot_armed = ability_triggerbot_armed;
        self.state.auto_spam_armed = auto_spam_armed;
        self.state.auto_parry_armed = self.auto_parry.has_intent() || ball.pass_phase == "armed";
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
