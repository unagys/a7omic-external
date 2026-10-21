use super::*;

pub(super) struct UpdateContext<'a> {
    pub(super) process: &'a dyn ProcessIo,
    pub(super) workspace: usize,
    pub(super) local_player: usize,
    pub(super) settings: &'a AppSettings,
    pub(super) activity: CombatActivity,
    pub(super) guards: CombatGuards,
    pub(super) players: &'a PlayerRosterSnapshot,
    pub(super) closest_player_distance: Option<f32>,
    pub(super) input_allowed: bool,
    pub(super) now: Instant,
    pub(super) ball: BallTelemetryDto,
    pub(super) auto_activity: FeatureActivity,
    pub(super) source_window: Duration,
    pub(super) fury_ready: bool,
    pub(super) spam_player_distance: Option<f32>,
    pub(super) trigger: TriggerResult,
    pub(super) ability_trigger: TriggerResult,
}

pub(super) struct UpdateSelection {
    pub(super) contact_rescue: bool,
    pub(super) external2_mode: bool,
    pub(super) spam_windows: Option<(f32, f32)>,
    pub(super) source_decision: SourceSpamDecision,
    pub(super) auto_ready: bool,
    pub(super) auto_parry_ready: bool,
    pub(super) owner: CombatOwner,
    pub(super) speculative: bool,
}

impl CombatEngine {
    pub(super) fn choose_update(&mut self, context: &mut UpdateContext<'_>) -> UpdateSelection {

        let UpdateContext {
            workspace,
            settings,
            activity,
            guards,
            players,
            now,
            auto_activity,
            source_window,
            fury_ready,
            spam_player_distance,
            trigger,
            ability_trigger,
            ..
        } = *context;
        let mut ball = &mut context.ball;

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
            self.clash_until = Some(now + Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms)));
        } else if !modern_mode {
            self.clash_until = None;
        }
        let clash_latched = modern_mode && self.clash_until.is_some_and(|until| now <= until);
        if modern_mode {
            ball.clash_ready = auto_spam_ready(&ball, spam_player_distance, spam_windows, live_clash || clash_latched);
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
        let recent_source_spam =
            source_auto_spam_ready(&ball, spam_player_distance, spam_windows, self.recent_parries.len());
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

                let target_guard = if source_decision.close_spam {
                    // the validated pair owns both legs of an active spam exchange.
                    None
                } else if source_decision.predictive_return {
                    auto_parry_target_guard(&ball)
                } else {
                    automatic_target_guard(&ball)
                };
                auto_block.is_none() && source_decision.ready && ball.local_alive && target_guard.is_none()

            } else if !modern_mode {
                auto_block.is_none()
                    && source_decision.ready
                    && auto_spam_can_own_with_cooldown(activity.auto_parry, external2_mode, false, &ball)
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
        self.state.auto_spam_candidate = auto_spam_ready_to_own;
        self.state.auto_spam_slot_armed = self.auto_spam.last_tick.is_some();
        self.state.auto_spam_next_slot_ms = auto_spam_ready_to_own
            .then(|| {

                let rate = if fury_ready {
                    settings.auto_spam.slashes_fury_rps
                } else {
                    settings.auto_spam.rps
                };
                super::auto_spam::next_cps_slot_ms(&self.auto_spam, rate, now)

            })
            .flatten();
        self.state.auto_parry_candidate = auto_parry_ready;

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

        let spam_slot_due = self.state.auto_spam_next_slot_ms.is_some_and(|next| next <= 0.0)
            || (external2_mode && self.auto_spam.last_tick.is_none() && settings.auto_spam.rps > 0);
        let auto_ready = fury_ready
            || (auto_spam_ready_to_own
                && !ball.cooldown_rescue_retry
                && (!auto_parry_ready || !ball.local_target || spam_slot_due)
                && (external2_mode || !auto_spam_yields_to_cooldown_rescue(external2_mode, auto_parry_ready, &ball)));
        let auto_parry_owned = auto_parry_ready;
        let ability_triggerbot_owned = ability_trigger.fire;
        let triggerbot_owned = trigger.fire && (!auto_parry_owned || settings.triggerbot.auto_turn_off_auto_parry);
        let lead_ms = self.auto_parry.preparry_lead(&ball, &settings.auto_parry, auto_activity);
        let preparry_ready = if self.pending_preparry.is_some() {
            false
        } else if activity.auto_parry
            && settings.auto_parry.preparry_enabled
            && !self.input.blocked()
            && auto_parry_guard(&ball, guards.auto_parry).is_none()
        {
            self.preparry.observe(&ball, players, self.auto_parry.tracked_player_model, lead_ms, unix_ms(), now)
        } else {

            self.preparry.cancel("disabled_or_guarded");
            false

        };
        let mut owner = choose_owner(
            manual_ready,
            auto_ready,
            ability_triggerbot_owned,
            triggerbot_owned,
            kill_pre_parry_ready,
            auto_parry_owned,
            preparry_ready && !fury_ready,
        );

        if self.preparry.blocks()
            && matches!(owner, CombatOwner::AutoParry | CombatOwner::Triggerbot | CombatOwner::KillPreParry)
        {

            self.auto_parry.cancel_pending();
            owner = CombatOwner::None;
            ball.decision = "preparry_already_submitted".to_string();

        } else if owner != CombatOwner::AutoParry || !preparry_ready {
            self.preparry.pending = None;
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
        if speculative {
            self.auto_parry.cancel_curve(now);
        }
        self.state.owner_before_revalidation = owner;

        UpdateSelection {
            contact_rescue,
            external2_mode,
            spam_windows,
            source_decision,
            auto_ready,
            auto_parry_ready,
            owner,
            speculative,
        }

    }
}
