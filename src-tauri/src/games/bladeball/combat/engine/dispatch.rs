use super::*;

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dispatch_owner(
        &mut self,
        mut ball: BallTelemetryDto,
        owner: CombatOwner,
        restore: Option<(i32, i32)>,
        contact_rescue: bool,
        external2_mode: bool,
        source_window: Duration,
        settings: &AppSettings,
        auto_activity: FeatureActivity,
        closest_player_distance: Option<f32>,
        now: Instant,
    ) -> BallTelemetryDto {
        let auto_parry_ready = self.auto_parry.has_intent();
        let automatic_target_valid = automatic_target_guard(&ball).is_none();
        let manual_pulses = self.manual_spam.tick(
            owner == CombatOwner::ManualSpam && !self.input.blocked(),
            settings.manual_spam.target_cps,
            now,
        );
        let auto_pulses = if owner == CombatOwner::AutoSpam
            && automatic_target_valid
            && contact_rescue
            && self.clash_rescue.completed_generation != Some(ball.pass_generation)
            && !self.input.blocked()
        {
            self.auto_spam.pause();
            1
        } else {
            self.auto_spam.tick(
                owner == CombatOwner::AutoSpam && automatic_target_valid && !self.input.blocked(),
                external_auto_spam_rps(settings.auto_spam.rps),
                now,
            )
        };

        match owner {
            CombatOwner::ManualSpam => {
                self.dispatch_spam(
                    CombatOwner::ManualSpam,
                    manual_pulses,
                    settings.manual_spam.parry_type,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                    ball.pass_generation,
                    now,
                    source_window,
                );
            }
            CombatOwner::AutoSpam => {
                let sequence = self.dispatch_spam(
                    CombatOwner::AutoSpam,
                    auto_pulses,
                    settings.auto_spam.parry_type,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                    ball.pass_generation,
                    now,
                    source_window,
                );
                if let Some(sequence) = sequence {
                    ball.decision = "clash_spam".to_string();
                    ball.action_sequence = Some(sequence);
                    ball.last_input_result = self.state.last_input_result.clone();
                }
                if contact_rescue
                    && self.last_auto_spam_dispatch_generation == Some(ball.pass_generation)
                {
                    self.clash_rescue.completed_generation = Some(ball.pass_generation);
                }
            }
            CombatOwner::Triggerbot => {
                self.dispatch_single(
                    CombatOwner::Triggerbot,
                    settings.triggerbot.parry_type,
                    settings.auto_parry.game_parry_key,
                    external2_mode,
                );
            }
            CombatOwner::AbilityTriggerbot => {
                let (parry_type, key) = ability_trigger_input();
                self.dispatch_single(
                    CombatOwner::AbilityTriggerbot,
                    parry_type,
                    key,
                    external2_mode,
                );
            }
            CombatOwner::AutoParry => {
                if let Some((x, y)) = restore
                    && let Err(error) = self.input.send_input(InputRequest::MoveMouse { x, y })
                {
                    self.state.last_input_result = Some(error);
                }
                if let Some(decision) = automatic_target_guard(&ball) {
                    self.auto_parry.cancel_pending();
                    ball.decision = decision.to_string();
                } else if auto_parry_ready {
                    self.input.sync_config(
                        settings.auto_parry.parry_type,
                        settings.auto_parry.game_parry_key,
                    );
                    ball = self.auto_parry.dispatch_ready(
                        ball,
                        &settings.auto_parry,
                        auto_activity,
                        &mut self.input,
                        now,
                    );
                    self.state.last_input_result = ball.last_input_result.clone();
                    if matches!(
                        ball.decision.as_str(),
                        "fired" | "input_unconfirmed" | "input_retry_fired"
                    ) {
                        self.record_recent_parries(now, 1, source_window);
                        self.clash_rescue = ClashRescue {
                            generation: Some(ball.pass_generation),
                            action_at: Some(now),
                            seeded: clash_rescue_seed_with_tuning(
                                &ball,
                                closest_player_distance,
                                &settings.auto_spam.tuning,
                            ),
                            completed_generation: None,
                        };
                        self.state.last_action_source = Some(CombatOwner::AutoParry);
                    }
                }
            }
            CombatOwner::None => {}
        }
        ball
    }
}
