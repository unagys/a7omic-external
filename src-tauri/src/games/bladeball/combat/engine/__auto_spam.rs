use super::*;

fn next_cps_slot_ms(accumulator: &PulseAccumulator, rate: u16, now: Instant) -> Option<f32> {
    if rate == 0 {
        return None;
    }
    let Some(last_tick) = accumulator.last_tick else {
        return None;
    };
    if accumulator.rate != rate {
        return Some(1_000.0 / f32::from(rate));
    }
    let elapsed_nanos = now
        .checked_duration_since(last_tick)
        .unwrap_or_default()
        .as_nanos();
    let accrued = accumulator
        .debt_nanos
        .saturating_add(elapsed_nanos.saturating_mul(u128::from(rate)));
    if accrued >= 1_000_000_000 {
        return Some(0.0);
    }
    let remaining_nanos = (1_000_000_000 - accrued).div_ceil(u128::from(rate));
    Some(remaining_nanos as f32 / 1_000_000.0)
}

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spam_decision(
        &mut self,
        workspace: usize,
        ball: &mut BallTelemetryDto,
        closest_player_distance: Option<f32>,
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        recent_source_spam: bool,
        now: Instant,
    ) -> SourceSpamDecision {
        let modern_mode = settings.combat_logic_mode == CombatLogicMode::Modern;
        let external2_mode = settings.combat_logic_mode == CombatLogicMode::External2;
        let mut source_decision = if !modern_mode && !external2_mode && activity.auto_spam {
            self.source_spam.evaluate(
                workspace,
                ball,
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
        if external2_mode && activity.auto_spam {
            source_decision = self.cursor_spam(ball, closest_player_distance, settings, now);
            if !auto_spam_distance_ready(
                ball,
                closest_player_distance,
                auto_spam_windows(ball, settings),
            ) {
                source_decision.ready = false;
                source_decision.reason = "spam_out_of_range";
            }
            if source_decision.ready
                && source_decision.predictive_return
                && self
                    .slashes_fury
                    .release_preclick(self.cursor_clash.physical_return(
                        ball,
                        Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms)),
                    ))
            {
                ball.slashes_fury_active = false;
            }
            if source_decision.ready && ball.local_target && self.auto_parry.has_intent() {
                // a due primary must not wait for the next spam pulse.
                source_decision.ready = false;
                source_decision.reason = "primary_parry_ready";
            }
            if let Some((reason, _)) = auto_parry_guard(ball, guards.auto_parry) {
                source_decision.ready = false;
                source_decision.reason = reason;
            }
        } else {
            self.cursor_clash = CursorClash::default();
            self.state.cursor_clash_reason = "inactive".to_string();
        }
        source_decision
    }

    pub(crate) fn spam_departing(&self, ball: &BallTelemetryDto) -> bool {
        if self.last_auto_spam_dispatch_generation != Some(ball.pass_generation) {
            return false;
        }
        let (Some(relative), Some(velocity), Some(distance), Some(minimum)) = (
            ball.relative_position,
            ball.observed_ball_velocity,
            ball.distance,
            ball.pass_min_distance,
        ) else {
            return false;
        };
        let length =
            (relative.x * relative.x + relative.y * relative.y + relative.z * relative.z).sqrt();
        let player = ball.player_velocity.unwrap_or_default();
        let radial = (relative.x * (velocity.x - player.x)
            + relative.y * (velocity.y - player.y)
            + relative.z * (velocity.z - player.z))
            / length;
        radial.is_finite() && radial > 40.0 && distance > minimum + 1.0
    }

    pub(crate) fn dispatch_cps_spam(
        &mut self,
        mut ball: BallTelemetryDto,
        settings: &AppSettings,
        activity: FeatureActivity,
        now: Instant,
        source_window: Duration,
    ) -> BallTelemetryDto {
        let fury_spam = self.slashes_fury.charging();
        let target_valid = if fury_spam {
            slashes_fury_input_valid(&ball) && ball.slashes_fury_active
        } else {
            auto_parry_target_guard(&ball).is_none()
        };
        let active =
            activity.input_allowed && ball.local_alive && target_valid && !self.input.blocked();
        let rate = if fury_spam {
            settings
                .auto_spam
                .slashes_fury_rps
                .clamp(1, __SLASHES_FURY_RPS)
        } else {
            settings.auto_spam.rps
        };
        if !active {
            self.state.cursor_next_input_ms = None;
            return ball;
        }
        let preparry_pending = !fury_spam && self.cursor_clash.preparry_pending();
        let next_slot_ms = next_cps_slot_ms(&self.auto_spam, rate, now);
        let return_deadline_ms = self.cursor_clash.return_deadline_ms(now);
        let deadline_advance = preparry_pending
            && next_slot_ms
                .is_none_or(|next| return_deadline_ms.is_none_or(|deadline| next > deadline));
        let previous_schedule = (
            self.auto_spam.rate,
            self.auto_spam.last_tick,
            self.auto_spam.debt_nanos,
        );
        let fury_start_pulses = self.slashes_fury.start_burst_pulses();
        let fury_starting = fury_spam && fury_start_pulses > 0;
        let starting = active && rate > 0 && self.auto_spam.last_tick.is_none();
        let pulses = if deadline_advance {
            // one proven return may beat the base cps slot; cadence restarts here.
            self.auto_spam.rate = rate;
            self.auto_spam.last_tick = Some(now);
            self.auto_spam.debt_nanos = 0;
            1
        } else if fury_starting {
            self.auto_spam.rate = rate;
            self.auto_spam.last_tick = Some(now);
            self.auto_spam.debt_nanos = 0;
            fury_start_pulses
        } else if starting {
            let period = Duration::from_secs_f64(1.0 / f64::from(rate));
            let recent_parry = ball
                .input_receipt
                .filter(|receipt| receipt.sent > 0)
                .and_then(|receipt| receipt.completed_at)
                .filter(|completed| now.saturating_duration_since(*completed) < period);
            let recent_spam = self.auto_rate.samples.back().map(|(at, _)| *at);
            let recent_input = recent_parry
                .into_iter()
                .chain(recent_spam)
                .max()
                .filter(|at| now.saturating_duration_since(*at) < period);
            self.auto_spam.rate = rate;
            self.auto_spam.last_tick = Some(recent_input.unwrap_or(now));
            self.auto_spam.debt_nanos = 0;
            u32::from(recent_input.is_none())
        } else if fury_spam {
            self.auto_spam
                .tick_burst(active, rate, now, __SLASHES_FURY_START_BURST)
        } else {
            self.auto_spam.tick(active, rate, now)
        };
        let pulses = if fury_spam {
            self.slashes_fury.limit(pulses, now)
        } else {
            pulses
        };
        self.state.cursor_next_input_ms = next_cps_slot_ms(&self.auto_spam, rate, now);
        if pulses == 0 {
            return ball;
        }
        self.auto_parry.cancel_pending();
        let dispatch = self.dispatch_spam(
            CombatOwner::AutoSpam,
            pulses,
            settings.auto_spam.parry_type,
            settings.auto_parry.game_parry_key,
            true,
            ball.pass_generation,
            now,
            source_window,
        );
        if let Some((_, completed)) = dispatch {
            if fury_starting {
                self.slashes_fury.commit_start_burst(completed);
            }
            if !fury_spam {
                self.cursor_clash.record_input(now, deadline_advance);
                if preparry_pending {
                    self.auto_parry.commit_predicted_parry(
                        ball.pass_generation,
                        now,
                        Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms)),
                    );
                } else if self.auto_parry.fired_generation != Some(ball.pass_generation) {
                    self.auto_parry
                        .commit_external_parry(ball.pass_generation, now);
                }
                self.triggerbot.pending_at = None;
                self.ability_triggerbot.pending_at = None;
            }
            ball.decision = if fury_spam {
                "slashes_fury_spam"
            } else if deadline_advance {
                "cursor_preparry"
            } else {
                "cps_spam"
            }
            .to_string();
            ball.last_input_result = self.state.last_input_result.clone();
            self.state.cursor_preparry_sent = self.cursor_clash.preparry_sent();
            self.state.cursor_last_input_ms = Some(0.0);
            self.state.cursor_deadline_advanced = self.cursor_clash.deadline_advanced();
        } else if !fury_spam {
            // busy input did not spend the cps slot.
            self.auto_spam.rate = previous_schedule.0;
            self.auto_spam.last_tick = previous_schedule.1;
            self.auto_spam.debt_nanos = previous_schedule.2;
        }
        ball
    }

    #[cfg(test)]
    pub(crate) fn spam_turn(
        &self,
        decision: &mut SourceSpamDecision,
        ball: &BallTelemetryDto,
        closest: Option<f32>,
        settings: &AppSettings,
    ) {
        if self.state.owner == CombatOwner::AutoSpam {
            return;
        }
        let tuning = &settings.auto_spam.tuning;
        let windows = auto_spam_windows(ball, settings);
        let speed = [
            ball.stable_speed,
            ball.derived_speed,
            ball.speed,
            ball.command_speed,
        ]
        .into_iter()
        .flatten()
        .filter(|value| value.is_finite() && *value >= 0.0)
        .fold(0.0, f32::max);
        let tti_ready = ball
            .conservative_tti_ms
            .or(ball.time_to_impact_ms)
            .is_some()
            && [ball.conservative_tti_ms, ball.time_to_impact_ms]
                .into_iter()
                .flatten()
                .all(|time| time.is_finite() && time >= 0.0 && time <= tuning.clash_maximum_tti_ms);
        let cooldown_return =
            cooldown_clash_return_ready(ball, closest, windows, self.recent_parries.len(), tuning);
        let close_return = ball.pass_phase == "armed"
            && !ball.pulse_active
            && auto_spam_can_own(true, true, ball)
            && inbound_clash_ready(ball)
            && speed >= tuning.clash_minimum_speed
            && spatial_clash_ready(ball, closest, windows)
            && tti_ready;
        if cooldown_return {
            decision.ready = true;
            decision.reason = "cooldown_clash_return";
        } else if close_return {
            decision.ready = true;
            decision.reason = "clash_return";
        } else if decision.ready && !self.auto_parry.has_intent() {
            decision.ready = false;
            decision.reason = "spam_waiting_for_contact";
        }
        if let Some(reason) = self.auto_parry.auto_spam_suppression_for(cooldown_return) {
            decision.ready = false;
            decision.reason = reason;
        }
    }

    #[cfg(test)]
    pub(crate) fn dispatch_auto_spam(
        &mut self,
        mut ball: BallTelemetryDto,
        settings: &AppSettings,
        mut activity: FeatureActivity,
        closest_player_distance: Option<f32>,
        now: Instant,
        source_window: Duration,
    ) -> BallTelemetryDto {
        let terminal_rescue = terminal_spam_ready(&ball, now, &settings.auto_spam.tuning);
        let cooldown_return = cooldown_clash_return_ready(
            &ball,
            closest_player_distance,
            auto_spam_windows(&ball, settings),
            self.recent_parries.len(),
            &settings.auto_spam.tuning,
        );
        if !activity.input_allowed || self.input.blocked() {
            return ball;
        }
        if !terminal_rescue
            && (!auto_spam_can_own_with_cooldown(
                activity.auto_parry,
                activity.external2_mode,
                cooldown_return,
                &ball,
            ) || self
                .auto_parry
                .auto_spam_suppression_for(cooldown_return)
                .is_some())
        {
            return ball;
        }
        let period = manual_period(external_auto_spam_rps(settings.auto_spam.rps));
        if self
            .auto_rate
            .samples
            .back()
            .is_some_and(|(last, _)| now.saturating_duration_since(*last) < period)
        {
            if !terminal_rescue {
                self.auto_parry.defer_intent();
            }
            return ball;
        }
        if terminal_rescue {
            if self
                .dispatch_spam(
                    CombatOwner::AutoSpam,
                    1,
                    settings.auto_spam.parry_type,
                    settings.auto_parry.game_parry_key,
                    true,
                    ball.pass_generation,
                    now,
                    source_window,
                )
                .is_some()
            {
                ball.decision = "terminal_spam".to_string();
                ball.last_input_result = self.state.last_input_result.clone();
            }
            return ball;
        }
        if !self
            .auto_parry
            .prepare_generation(&mut ball, &settings.auto_parry, activity.humanizer)
        {
            return ball;
        }
        let mut parry = settings.auto_parry.clone();
        parry.parry_type = settings.auto_spam.parry_type;
        activity.auto_curve = false;
        activity.cooldown_protection = false;
        self.input
            .sync_config(parry.parry_type, parry.game_parry_key);
        let previous = self.auto_parry.last_action_sequence;
        // one held key press owns the pass across both automatic features.
        ball = self
            .auto_parry
            .dispatch_ready(ball, &parry, activity, &mut self.input, now);
        self.state.last_input_result = ball.last_input_result.clone();
        if self.auto_parry.last_action_sequence != previous
            && ball.input_receipt.is_some_and(|receipt| receipt.sent > 0)
        {
            self.auto_rate.record(now, 1);
            self.record_recent_parries(now, 1, source_window);
            self.last_auto_spam_dispatch_generation = Some(ball.pass_generation);
            self.state.last_action_source = Some(CombatOwner::AutoSpam);
            ball.decision = "clash_spam".to_string();
        }
        ball
    }
}
