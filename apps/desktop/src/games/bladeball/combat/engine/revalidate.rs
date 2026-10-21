use super::*;

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::games::bladeball::combat) fn revalidate_parry(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        ball: &mut BallTelemetryDto,
        input_allowed: bool,
        settings: &AppSettings,
        opponent_distance: Option<f32>,
        now: Instant,
    ) -> Result<bool, String> {

        let revalidation_started = Instant::now();
        let focus_current = process.target_foreground().unwrap_or(input_allowed);
        let expected_ball_id = ball.ball_id.clone();

        let slashes_fury = self.slashes_fury.charging() && ball.slashes_fury_active;
        let pending_parry = self.pending_parry_spam(ball, settings);
        let target_window = auto_spam_windows(ball, settings).map_or(0.0, |(_, target)| target);
        let repeat = self.cursor_clash.continuing(ball, &settings.auto_spam.tuning, now)
            && self
                .cursor_clash
                .close_spam(ball, opponent_distance, &settings.auto_spam.tuning, target_window, now);
        let opponent_position =
            self.cursor_clash
                .outbound_preclick_position(ball, opponent_distance, &settings.auto_spam.tuning, now);

        let preclick = (!pending_parry
            && (self.cursor_clash.preclick_pending() || repeat || opponent_position.is_some()))
        .then(|| {

            let (ball_window, target_window) = auto_spam_windows(ball, settings)?;
            let tuning = &settings.auto_spam.tuning;
            let window_ms = f32::from(tuning.contact_rescue_window_ms.min(tuning.clash_latch_ms));
            let lead = ball
                .send_deadline_ms
                .or(ball.required_lead_ms)
                .filter(|lead| lead.is_finite() && *lead > 0.0)
                .unwrap_or(window_ms);
            let pair_preclick = opponent_distance? <= tuning.contact_rescue_distance
                && opponent_position.is_none()
                && self.cursor_clash.fresh_turn(now, lead.min(window_ms));
            Some(crate::games::bladeball::auto_parry::PreclickContext {
                target: self.state.cursor_target.as_ref()?.name.as_str(),
                opponent_position,
                minimum_speed: tuning.clash_minimum_speed,
                max_distance: ball_window,
                max_opponent_distance: if repeat {
                    target_window
                } else if opponent_position.is_some() {
                    target_window
                } else {
                    tuning.clash_player_distance.min(target_window)
                },
                opponent_distance: opponent_distance?,
                window_ms: if repeat {
                    f32::from(tuning.clash_latch_ms)
                } else if opponent_position.is_some() {
                    ball.required_lead_ms.unwrap_or(lead).min(f32::from(tuning.clash_latch_ms))
                } else {
                    lead.min(window_ms)
                },
                pair_preclick,
                turn_age_ms: if repeat {
                    self.cursor_clash
                        .close_spam_age_ms(now)
                        .into_iter()
                        .chain(self.cursor_clash.last_input_ms(now))
                        .reduce(f32::min)?
                } else {
                    self.cursor_clash.turn_age_ms(now).unwrap_or(0.0)
                },
                repeat,
            })

        })
        .flatten();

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
                    preclick,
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
