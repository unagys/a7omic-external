use super::*;

impl CombatEngine {
    pub(crate) fn set_diagnostic_capture(&mut self, enabled: bool) {

        self.auto_parry.diagnostic_capture = enabled;
        if !enabled {
            self.auto_parry.diagnostic_balls.clear();
        }

    }

    pub(crate) fn diagnostic_balls(&self) -> &[BallTelemetryDto] {

        &self.auto_parry.diagnostic_balls

    }

    pub(super) fn dispatch_update(
        &mut self,
        context: UpdateContext<'_>,
        selected: UpdateSelection,
    ) -> Result<CombatUpdate, String> {

        let UpdateContext {
            process,
            workspace,
            local_player,
            settings,
            activity,
            guards,
            players,
            closest_player_distance,
            input_allowed,
            now,
            mut ball,
            auto_activity,
            source_window,
            fury_ready,
            spam_player_distance,
            trigger,
            ability_trigger,
        } = context;
        let UpdateSelection {
            contact_rescue,
            external2_mode,
            spam_windows,
            source_decision,
            auto_ready,
            auto_parry_ready,
            mut owner,
            speculative,
        } = selected;

        if let Some(pending_owner) = self
            .pending_single
            .as_ref()
            .map(|pending| pending.owner)
            .or_else(|| self.pending_parry.as_ref().map(|_| CombatOwner::AutoParry))
            .or_else(|| self.pending_preparry.as_ref().map(|_| CombatOwner::AutoParry))
            .or_else(|| self.pending_camera.as_ref().map(|_| CombatOwner::None))
        {

            let dispatch_started = Instant::now();
            if self.pending_single.is_some() {
                self.poll_pending_single(&mut ball, settings, activity, guards, input_allowed, now);
            } else if self.pending_parry.is_some() {
                ball.decision = if self.pending_parry.as_ref().is_some_and(|pending| pending.revoked) {
                    "input_cancellation_pending"
                } else {
                    "auto_parry_input_pending"
                }
                .into();
            } else if self.pending_preparry.is_some() {
                ball.decision = "preparry_input_pending".into();
            } else {
                ball.decision = "camera_input_pending".into();
            }
            if !self.pending_input() {
                self.restore_camera(&mut ball, now);
            }
            ball.timings.dispatch_us =
                ball.timings.dispatch_us.saturating_add(dispatch_started.elapsed().as_micros() as u64);
            self.finish_state(
                pending_owner,
                activity,
                trigger.armed,
                ability_trigger.armed,
                auto_ready,
                trigger.pending_ms,
                ability_trigger.pending_ms,
                spam_windows.map(|windows| windows.0),
                spam_windows.map(|windows| windows.1),
                source_decision,
                closest_player_distance,
                &ball,
                now,
            );
            self.input.observe_ball(&ball);
            return Ok(CombatUpdate {
                ball,
                combat: self.state.clone(),
                anti_phantom_teleport: false,
            });

        }
        if speculative && !self.revalidate_preparry(process, workspace, local_player, &ball, players, now)? {

            self.preparry.cancel("dispatch_context_changed");
            owner = CombatOwner::None;

        }

        let slashes_fury_dispatch = owner == CombatOwner::AutoSpam && fury_ready;
        let fury_rate = slashes_fury_rate(settings.auto_spam.slashes_fury_rps, ball.game_fps);
        // a future cps slot cannot send, but due clicks still reread the dispatch context.
        let fury_waiting_for_slot = slashes_fury_dispatch
            && self.slashes_fury.charging()
            && ball.slashes_fury_active
            && input_allowed
            && ball.local_alive
            && slashes_fury_input_valid(&ball)
            && !self.input.blocked()
            && (external2_mode || !contact_rescue)
            && self.slashes_fury.start_burst_pulses() == 0
            && self.spam_pass(&ball)
            && self.auto_spam.rate == fury_rate
            && super::auto_spam::next_cps_slot_ms(&self.auto_spam, fury_rate, now)
                .is_some_and(|remaining| remaining > 0.0)
            && process.target_foreground().unwrap_or(input_allowed);
        if !speculative
            && !fury_waiting_for_slot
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
                (owner == CombatOwner::AutoSpam).then_some(spam_player_distance).flatten(),
                now,
            )?
        {
            owner = CombatOwner::None;
        } else {
            self.observe_rally(&ball, Instant::now());
        }

        let dispatch_started = Instant::now();
        if owner != CombatOwner::AutoParry {

            let curve_target = self.cursor_target().and_then(|target| {
                (unix_ms().saturating_sub(target.sampled_at_ms)
                    <= crate::games::bladeball::target::target_max_age_ms)
                    .then(|| {
                        target
                            .curve_side()
                            .map(|side| (target.player_address, target.generation, side))
                    })
                    .flatten()
            });
            let curve_eligible = owner == CombatOwner::None
                && auto_activity.auto_parry
                && auto_activity.auto_curve
                && !(external2_mode
                    && auto_activity.cooldown_protection
                    && ball.block_cooldown_known
                    && ball.block_cooldown_active)
                && !self.input.blocked()
                && !self.preparry.blocks()
                && automatic_target_guard(&ball).is_none()
                && auto_parry_guard(&ball, guards.auto_parry).is_none()
                && ball.physical_turn_hold != Some(true)
                && ball.curve_hold != Some(true)
                && ball.closing_speed.is_some_and(|speed| speed.is_finite() && speed >= 40.0)
                && ball.observation_age_ms.is_some_and(|age| age.is_finite() && age <= 50.0);
            self.start_curve(&mut ball, &settings.auto_parry, curve_target, curve_eligible, now);

        }
        ball = self.dispatch_owner(
            ball,
            owner,
            None,
            contact_rescue,
            external2_mode,
            source_window,
            settings,
            auto_activity,
            spam_player_distance,
            now,
        );
        if !self.pending_input() {
            self.restore_camera(&mut ball, now);
        }
        ball.timings.dispatch_us =
            ball.timings.dispatch_us.saturating_add(dispatch_started.elapsed().as_micros() as u64);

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
