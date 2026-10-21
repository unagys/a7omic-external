use super::*;
use super::auto_spam::next_cps_slot_ms;
use crate::games::bladeball::auto_parry::InputAckState;

impl CombatEngine {
    pub(super) fn spam_rate(&self, ball: &BallTelemetryDto, settings: &AppSettings, activity: FeatureActivity) -> u16 {

        let ceiling = settings.auto_spam.rps;
        if !activity.humanizer
            || ball.active_ball_count > 1
            || ball.deadline_forced
            || ball.current_contact
            || ball.predictive_return
            || self.pending_parry_spam(ball, settings)
        {
            return ceiling;
        }
        let Some((tti, lead)) = ball
            .physical_tti_ms
            .zip(ball.required_lead_ms)
            .filter(|(tti, lead)| {
                tti.is_finite() && lead.is_finite() && *tti > 0.0 && *lead > 0.0
            })
        else {
            return ceiling;
        };
        let minimum = settings.auto_parry.randomized_accuracy_min;
        let spread = settings.auto_parry.randomized_accuracy_max - minimum;
        let choice = self
            .auto_parry
            .humanizer_multiplier
            .filter(|value| value.is_finite())
            .filter(|_| spread > 0.0)
            .map_or(0.5, |value| ((value - minimum) / spread).clamp(0.0, 1.0));
        let relaxed = (12.0 + choice * 6.0).round() as u16;
        // keep one whole click interval before the physical deadline.
        if tti - lead <= 1_000.0 / f32::from(relaxed) {
            ceiling
        } else {
            relaxed.min(ceiling)
        }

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
        let pending_parry = self.pending_parry_spam(&ball, settings);

        if !fury_spam
            && !self.pending_spam_window(&ball, settings)
            && !self.cursor_clash.spacing_ready(
                &ball,
                self.state.cursor_target_distance,
                &settings.auto_spam.tuning,
                auto_spam_windows(&ball, settings).map_or(0.0, |(_, target)| target),
                now,
            )
        {

            self.auto_spam.tick(false, settings.auto_spam.rps, now);
            self.state.cursor_next_input_ms = None;
            ball.decision = "cursor_spacing_hold".to_string();
            return ball;

        }

        let close = (pending_parry && self.pending_spam_window(&ball, settings))
            || (auto_spam_distance_ready(&ball, self.state.cursor_target_distance, auto_spam_windows(&ball, settings))
                && (self.cursor_clash.preparry_pending()
                    || self
                        .cursor_clash
                        .outbound_preclick_position(
                            &ball,
                            self.state.cursor_target_distance,
                            &settings.auto_spam.tuning,
                            now,
                        )
                        .is_some()
                    || self.cursor_clash.close_spam(
                        &ball,
                        self.state.cursor_target_distance,
                        &settings.auto_spam.tuning,
                        auto_spam_windows(&ball, settings).map_or(0.0, |(_, target)| target),
                        now,
                    )));

        // missing character feedback is not rejection of an already submitted normal parry.
        if !fury_spam && !close && (pending_parry || self.parry_received(&ball)) {

            ball.decision = "spam_waiting_for_next_pass".to_string();
            return ball;

        }

        let target_valid = if fury_spam {
            slashes_fury_input_valid(&ball) && ball.slashes_fury_active
        } else {
            close || auto_parry_target_guard(&ball).is_none()
        };
        let active = activity.input_allowed && ball.local_alive && target_valid && !self.input.blocked();
        let rate = if fury_spam {
            slashes_fury_rate(settings.auto_spam.slashes_fury_rps, ball.game_fps)
        } else {
            self.spam_rate(&ball, settings, activity)
        };

        if !active {

            self.state.cursor_next_input_ms = None;
            return ball;

        }

        let predicted_preparry = self.cursor_clash.preparry_pending();
        let preparry_pending = !fury_spam
            && !pending_parry
            && !self.preparry.blocks()
            && (predicted_preparry || (close && self.cursor_clash.first_clash()));
        let next_slot_ms = next_cps_slot_ms(&self.auto_spam, rate, now);
        let deadline_advance = preparry_pending && next_slot_ms.is_none_or(|next| next > 0.0);
        let previous_schedule = (self.auto_spam.rate, self.auto_spam.last_tick, self.auto_spam.debt_nanos);
        let fury_start_pulses = self.slashes_fury.start_burst_pulses();
        let fury_starting = fury_spam && fury_start_pulses > 0;
        let starting = active && rate > 0 && self.auto_spam.last_tick.is_none();

        let pulses = if preparry_pending {

            // the first proven return owns one input before the spam cadence.
            self.auto_spam.rate = rate;
            self.auto_spam.last_tick = Some(now);
            self.auto_spam.debt_nanos = 0;
            1

        } else if fury_starting {

            self.input.release(ParryType::Keyboard, settings.auto_parry.game_parry_key);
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

        } else {
            // replaying missed clicks makes an input stall worse.
            if fury_spam {
                self.auto_spam.tick_burst(active, rate, now, self.slashes_fury.burst_limit())
            } else {

                if activity.humanizer && rate > self.auto_spam.rate && self.auto_spam.rate > 0 {

                    // deadline acceleration keeps elapsed time instead of starting another wait.
                    self.auto_spam.debt_nanos =
                        self.auto_spam.debt_nanos.saturating_mul(u128::from(rate)) / u128::from(self.auto_spam.rate);
                    self.auto_spam.rate = rate;

                }
                self.auto_spam.tick(active, rate, now)

            }
        };
        let pulses = if fury_spam {
            self.slashes_fury.limit(pulses, now)
        } else {
            pulses
        };
        self.state.cursor_next_input_ms = next_cps_slot_ms(&self.auto_spam, rate, now);
        if pulses == 0 {

            if fury_spam {
                ball.decision = "slashes_fury_waiting_for_slot".to_string();
            }
            return ball;

        }
        if fury_spam {
            self.auto_parry.cancel_pending();
        }
        // repeated spam does not wait for a new primary generation or its acknowledgement.
        let predicted_turn = predicted_preparry
            && preparry_pending
            && (self.auto_parry.fired_generation != Some(ball.pass_generation)
                || self.auto_parry.arm_outbound_overlap(&mut ball, now));
        let dispatch = self.dispatch_spam(
            CombatOwner::AutoSpam,
            pulses,
            ParryType::Keyboard,
            settings.auto_parry.game_parry_key,
            true,
            ball.pass_generation,
            now,
            source_window,
        );
        if let Some(pending) = self.pending_spam.as_mut() {
            pending.cps = Some((pending_parry, close, preparry_pending, deadline_advance, predicted_turn));
        }
        if let Some((sequence, completed)) = dispatch {

            if fury_spam {
                self.slashes_fury.record_input(completed, now);
            }
            if !fury_spam && pending_parry && close {
                // keep the close exchange alive without replacing the primary receipt.
                self.cursor_clash.record_input(now, deadline_advance);
            }
            if !fury_spam && !pending_parry {

                self.cursor_clash.record_input(now, deadline_advance);
                self.auto_parry.record_spam_parry(&mut ball, sequence, settings.auto_parry.game_parry_key, now);
                if predicted_turn {
                    self.auto_parry.commit_predicted_parry(
                        ball.pass_generation,
                        now,
                        Duration::from_millis(u64::from(settings.auto_spam.tuning.clash_latch_ms)),
                    );
                }
                self.triggerbot.pending_at = None;
                self.ability_triggerbot.pending_at = None;

            }
            ball.decision = if fury_spam {
                "slashes_fury_spam"
            } else if pending_parry && self.auto_parry.input_ack_state == InputAckState::PendingRescue {
                "pending_rescue_spam"
            } else if pending_parry {
                "pending_primary_spam"
            } else if preparry_pending {
                "cursor_preparry"
            } else {
                "cps_spam"
            }
            .to_string();
            ball.last_input_result = self.state.last_input_result.clone();
            self.state.cursor_preparry_sent = self.cursor_clash.preparry_sent();
            self.state.cursor_last_input_ms = Some(0.0);
            self.state.cursor_deadline_advanced = self.cursor_clash.deadline_advanced();

        } else if !fury_spam && self.pending_spam.is_none() {

            // busy input did not spend the cps slot.
            self.auto_spam.rate = previous_schedule.0;
            self.auto_spam.last_tick = previous_schedule.1;
            self.auto_spam.debt_nanos = previous_schedule.2;

        }
        ball

    }
}
