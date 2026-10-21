use super::*;

mod selection;
mod dispatch;

use selection::{UpdateContext, UpdateSelection};

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        ping_ms: Option<f32>,
        game_fps: Option<f32>,
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        players: &PlayerRosterSnapshot,
        closest_player_distance: Option<f32>,
        input_allowed: bool,
        poll_interval_ms: f32,
        now: Instant,
    ) -> Result<CombatUpdate, String> {

        let manual_only = settings.assist.binding.enabled;
        let assist_active = manual_only && activity.assist && input_allowed;
        if self.assist_enabled != manual_only {

            self.clear_input();
            self.auto_parry.reset_tracking();
            self.assist_enabled = manual_only;

        }
        let activity = if manual_only {
            CombatActivity { assist: assist_active, ..Default::default() }
        } else {
            activity
        };
        let guards = if manual_only { CombatGuards::default() } else { guards };
        if !assist_active {
            self.assist.cancel();
        }

        self.state.owner_before_revalidation = CombatOwner::None;
        self.state.auto_spam_candidate = false;
        self.state.auto_spam_slot_armed = false;
        self.state.auto_spam_next_slot_ms = None;
        self.state.auto_parry_candidate = false;

        let config_changed = self.sync_config(settings, now);
        let mut auto_activity = Self::auto_activity(settings, activity, guards, closest_player_distance, input_allowed);
        auto_activity.assist = manual_only;

        if auto_activity.pulse_detection {

            let now_ms = unix_ms();
            auto_activity.pulse_model = players
                .players
                .iter()
                .filter(|player| {
                    player.address != local_player
                        && player.character_address != 0
                        && player.position.is_some()
                        && player.health.is_finite()
                        && player.health > 0.0
                        && now_ms.saturating_sub(player.updated_at_ms)
                            <= crate::games::bladeball::target::target_max_age_ms
                })
                .filter_map(|player| player.distance.filter(|distance| distance.is_finite()).map(|distance| (player, distance)))
                .min_by(|left, right| left.1.total_cmp(&right.1))
                .map(|(player, _)| player.character_address);

        }

        if let Some(reader) = &self.auto_parry.cache.parry_reader {
            reader.set_casters(
                workspace,
                self.auto_parry.cache.alive_folder,
                auto_activity.telekinesis_detection.then_some(&players.players),
            );
        }

        let parry_receipt_us = self
            .poll_camera_receipt(process, workspace, local_player, auto_activity, now)
            .saturating_add(self.poll_parry_receipt(process, workspace, local_player, activity, input_allowed, now))
            .saturating_add(self.poll_preparry_receipt(
                process,
                workspace,
                local_player,
                settings,
                activity,
                input_allowed,
                now,
            ));
        self.auto_parry.primary_pinned = self.pending_input();
        let mut ball = match self.auto_parry.evaluate(
            process,
            workspace,
            local_player,
            ping_ms,
            game_fps,
            &settings.auto_parry,
            auto_activity,
            poll_interval_ms,
            now,
        ) {

            Ok(ball) => ball,
            Err(error) => {

                self.input.observe_ball(&BallTelemetryDto::default());
                self.clear_input();
                self.triggerbot.interrupt(activity.triggerbot, input_allowed);
                self.ability_triggerbot.interrupt(activity.ability_triggerbot, input_allowed);
                return Err(error);

            }

        };

        if config_changed {

            self.triggerbot.prime(ball.ball_id.as_deref(), ball.local_target);
            self.ability_triggerbot.prime(ball.ball_id.as_deref(), ball.local_target);

        }

        if manual_only {

            ball.pass_generation =
                self.assist.track((local_player, self.auto_parry.tracked_player_model.unwrap_or_default()), &ball);
            ball.pass_phase = "tracking".into();

        }

        let rally = self.observe_rally(&ball, now);
        ball.timings.dispatch_us = parry_receipt_us.saturating_add(self.observe_pending_parry(
            &mut ball,
            settings,
            activity,
            guards,
            input_allowed,
        ));
        ball.timings.dispatch_us = ball.timings.dispatch_us.saturating_add(self.observe_pending_camera(&mut ball));
        if manual_only {
            return Ok(self.update_assist(
                process,
                workspace,
                local_player,
                settings,
                activity,
                players,
                rally,
                ball,
                closest_player_distance,
                now,
            ));
        }

        self.preparry.observe_lifecycle(&ball, self.auto_parry.tracked_player_model, &rally);
        self.preparry.bind_return(&mut self.action_ledger, &rally);
        let preparry_enabled = activity.auto_parry
            && settings.auto_parry.preparry_enabled
            && input_allowed
            && auto_parry_guard(&ball, guards.auto_parry).is_none()
            && !(slashes_fury_enabled(settings, activity) && ball.slashes_fury_active);
        ball.timings.dispatch_us =
            ball.timings.dispatch_us.saturating_add(self.observe_pending_preparry(&mut ball, preparry_enabled));

        self.kill_pre_parry.observe(
            settings.auto_parry.kill_pre_parry && activity.auto_parry,
            local_player,
            players,
            &ball,
            unix_ms(),
            now,
        );

        let operational = input_allowed && ball.local_alive;
        let source_window = Duration::from_millis(u64::from(settings.auto_spam.tuning.source_parry_window_ms));
        let fury_ready = self.slashes_fury.observe(slashes_fury_enabled(settings, activity), input_allowed, &ball, now);
        ball.slashes_fury_active = self.slashes_fury.blocks_auto_parry();
        if ball.slashes_fury_active {
            self.auto_parry.cancel_pending();
        }
        self.prime_fury_handoff(&ball);
        let selected_target_distance = self.cursor_target().and_then(|target| {
            players
                .players
                .iter()
                .find(|player| target.matches(player) && player.health > 0.0)
                .and_then(|player| player.distance)
        });
        let spam_player_distance = if settings.combat_logic_mode == CombatLogicMode::External2 {
            selected_target_distance
        } else {
            self.slashes_fury.spam_player_distance(selected_target_distance, closest_player_distance)
        };

        if !ball.local_alive {
            self.set_cursor_target(workspace, 0, None);
        }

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
            || ability_trigger_speed.is_some_and(|speed| speed >= settings.ability_triggerbot.minimum_speed))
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

        let phantom_camera_started = Instant::now();
        let camera_ready = self.prepare_phantom_camera(
            &mut ball,
            guards.auto_parry.anti_phantom && operational,
            settings.auto_parry.anti_phantom_mode,
            now,
        );
        ball.timings.dispatch_us =
            ball.timings.dispatch_us.saturating_add(phantom_camera_started.elapsed().as_micros() as u64);
        if camera_ready
            && let Some(mode) = self.next_anti_phantom(
                guards.auto_parry.anti_phantom,
                settings.auto_parry.anti_phantom_mode,
                &ball,
                operational,
            )
        {

            let dispatch_started = Instant::now();
            self.reset_rates();
            let anti_phantom_teleport = mode == AntiPhantomMode::Teleport;
            if anti_phantom_teleport {

                self.state.last_input_result = Some("anti phantom teleport pending".to_string());
                ball.decision = "phantom_teleport_pending".to_string();

            } else {
                self.start_single(
                    &mut ball,
                    CombatOwner::AutoParry,
                    ParryType::Keyboard,
                    anti_phantom_ability_key,
                    true,
                    None,
                    Duration::ZERO,
                    now,
                );
            }
            ball.timings.dispatch_us =
                ball.timings.dispatch_us.saturating_add(dispatch_started.elapsed().as_micros() as u64);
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
            return Ok(CombatUpdate { ball, combat: self.state.clone(), anti_phantom_teleport });

        }
        if !operational {

            self.retire_inactive_input(input_allowed);
            self.auto_parry.cancel_curve(now);
            if self.operational {
                self.input.clear();
            }
            if input_allowed {
                self.restore_camera(&mut ball, now);
            }
            self.preparry.cancel("input_blocked");
            self.kill_pre_parry.reset(if input_allowed {
                "local_inactive"
            } else {
                "input_blocked"
            });
            self.pending_spam = None;
            self.spam_context = None;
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

        let mut context = UpdateContext {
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
            ball,
            auto_activity,
            source_window,
            fury_ready,
            spam_player_distance,
            trigger,
            ability_trigger,
        };
        let selected = self.choose_update(&mut context);
        self.dispatch_update(context, selected)

    }
}
