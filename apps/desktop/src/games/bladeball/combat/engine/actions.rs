use super::*;

mod execution;
mod spam;

impl CombatEngine {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update_assist(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        settings: &AppSettings,
        activity: CombatActivity,
        players: &PlayerRosterSnapshot,
        rally: RallySnapshot,
        mut ball: BallTelemetryDto,
        closest_player_distance: Option<f32>,
        now: Instant,
    ) -> CombatUpdate {

        let mut owner = CombatOwner::None;

        if activity.assist {

            let model = self.auto_parry.tracked_player_model.unwrap_or_default();
            let alive =
                self.auto_parry.cache.player.as_ref().and_then(|player| player.alive_parent).unwrap_or_default();
            let ability = self.assist.observe((local_player, model), &mut ball, &settings.assist, rally.threat_id, now);
            self.assist.observe_detection(
                (local_player, model),
                workspace,
                alive,
                std::sync::Arc::clone(&players.players),
                &ball,
                &settings.assist,
                now,
            );
            if self.assist.singularity_parry(&ball)
                && let Ok(reservation) = self.action_ledger.reserve_primary(&rally, CombatOwner::AutoParry)
            {

                let observation = &self.auto_parry;
                let valid = || observation.live_snapshot(process, workspace, local_player, model)
                    .is_some_and(|(current, position)| {
                        crate::games::bladeball::assist::same_threat(&ball, &current, position)
                    });
                let result = self.assist.dispatch_parry(
                    process,
                    settings.auto_parry.game_parry_key,
                    &ball,
                    self.input.guard.as_ref(),
                    &valid,
                );
                self.action_ledger.finish_assist_parry(reservation, &result);
                match result {

                    Ok(Some(receipt)) if receipt.complete => {

                        owner = CombatOwner::AutoParry;
                        self.state.last_action_source = Some(owner);
                        self.state.last_input_result =
                            Some(format!("sent Singularity parry sequence {}", receipt.sequence));

                    }
                    Ok(None) => self.state.last_input_result = Some("Singularity parry cancelled".into()),
                    Ok(Some(_)) => self.state.last_input_result = Some("Singularity parry submission unknown".into()),
                    Err(error) => self.state.last_input_result = Some(error),

                }

            } else if let Some(key) = ability
                && let Ok(reservation) = self.action_ledger.reserve_assist(&rally)
            {

                let observation = &self.auto_parry;
                let valid = || observation.live_snapshot(process, workspace, local_player, model)
                    .is_some_and(|(current, position)| {
                        crate::games::bladeball::assist::same_threat(&ball, &current, position)
                    });
                let result = self.assist.dispatch(
                    process,
                    key,
                    settings.auto_parry.game_parry_key,
                    self.input.guard.as_ref(),
                    &valid,
                    Instant::now(),
                );
                self.action_ledger.finish_assist(reservation, &result);
                match result {

                    Ok(Some(receipt)) if receipt.complete => {

                        owner = CombatOwner::AssistAbility;
                        self.assist.submitted(&settings.assist);
                        self.state.last_action_source = Some(owner);
                        self.state.last_input_result = Some(format!("sent ability sequence {}", receipt.sequence));

                    }
                    Ok(None) => self.assist.cancel(),
                    Ok(Some(_)) => self.state.last_input_result = Some("ability submission unknown".into()),
                    Err(error) => self.state.last_input_result = Some(error),

                }

            }

        } else {
            self.assist.cancel();
        }

        self.state.assist = self.assist.state.clone();
        self.finish_state(
            owner,
            activity,
            false,
            false,
            false,
            None,
            None,
            None,
            None,
            SourceSpamDecision::default(),
            closest_player_distance,
            &ball,
            now,
        );

        self.state.auto_parry_armed = false;
        self.input.observe_ball(&ball);

        CombatUpdate {
            ball,
            combat: self.state.clone(),
            anti_phantom_teleport: false,
        }

    }

    pub(crate) fn set_assist_refresh(&mut self, hz: f32) {

        self.assist.refresh_hz = hz;

    }

    pub(crate) fn assist_state(&self) -> &crate::games::bladeball::assist::AssistState {

        &self.assist.state

    }

    pub(crate) fn dribble_motion(&self) -> Vec<(crate::services::players::PlayerKey, usize)> {

        self.assist.dribble_motion()

    }

    pub(crate) fn set_local_caster(&self, player: Option<std::sync::Arc<crate::services::players::PlayerSnapshot>>) {

        if let Some(reader) = &self.auto_parry.cache.parry_reader {
            reader.set_local_caster(player);
        }

    }

    pub(crate) fn prime_fury_handoff(&mut self, ball: &BallTelemetryDto) {

        if self.slashes_fury.released_handoff() {

            // the first return belongs to timed parry or clash, not a target-edge click.
            self.triggerbot.prime(ball.ball_id.as_deref(), ball.local_target);
            self.ability_triggerbot.prime(ball.ball_id.as_deref(), ball.local_target);

        }

    }

    pub(crate) fn start_fury_reader(&mut self, process: crate::process::TargetProcess) -> Result<(), String> {

        let frames = process.try_clone_reader().map_err(|error| error.to_string())?;
        self.input.service.set_spam_frame(std::sync::Arc::new(move || {

            let pointer = frames.module_base.checked_add(crate::offsets::visual_engine::pointer())?;
            let engine = crate::process::read_value::<usize>(&frames, pointer).ok().filter(|engine| *engine != 0)?;
            let address = engine.checked_add(crate::offsets::visual_engine::frame_counter())?;
            let counter = crate::process::read_value::<u32>(&frames, address).ok()?;
            Some((engine, counter))

        }));

        self.assist.start(
            Box::new(process.try_clone_reader().map_err(|error| error.to_string())?),
            self.input.auth(),
            process.hwnd.0 as usize,
        )?;
        self.assist
            .start_signals(Box::new(process.try_clone_reader().map_err(|error| error.to_string())?))?;

        self.auto_parry.cache.parry_reader = Some(crate::games::bladeball::auto_parry::ParryReader::spawn(Box::new(
            process.try_clone_reader().map_err(|error| error.to_string())?,
        ))?);
        self.auto_parry.cache.slashes_fury_reader =
            Some(crate::games::bladeball::auto_parry::FuryReader::spawn(Box::new(process))?);

        Ok(())

    }

    pub(crate) fn set_input_guard(&mut self, revision: u64, guard: std::sync::Arc<dyn Fn() -> bool + Send + Sync>) {

        if self.input.revision.is_some_and(|previous| previous != revision) {
            self.clear_input();
        }

        self.input.revision = Some(revision);
        self.input.guard = Some(guard);

    }

    pub(crate) fn input_diagnostics(&mut self) -> crate::services::input::InputDiagnostics {

        self.input.diagnostics()

    }

    pub(crate) fn ball_connection(&self) -> BallConnection {

        self.input.connection()

    }

    pub fn clear_input(&mut self) {

        self.assist.cancel();
        self.retire_pending_input();
        self.input.clear();
        self.pending_spam = None;
        self.spam_context = None;
        self.action_ledger.revoke_policy("policy_revoked");
        self.preparry.cancel("policy_revoked");
        self.reset_rates();

        self.auto_parry.cancel_pending();
        self.auto_parry.pending_curve = None;
        self.auto_parry.pending_restore = None;

        self.operational = false;
        self.clash_rescue = ClashRescue::default();
        self.clash_until = None;
        self.recent_parries.clear();
        self.source_spam.reset();
        self.cursor_clash = CursorClash::default();
        self.cursor_turns.clear();
        self.kill_pre_parry.reset("input_cleared");
        self.slashes_fury.reset();

        self.state.cursor_target = None;
        self.state.cursor_target_distance = None;
        self.state.cursor_clash_reason = "inactive".to_string();
        self.ability_triggerbot = TriggerLatch::default();
        self.last_auto_spam_pass = None;
        self.anti_phantom_latched = false;
        self.anti_phantom_pending_generation = None;
        self.state.owner = CombatOwner::None;

    }

    pub fn reset_profile(&mut self) {

        let auth = self.input.auth();
        let frames = self.input.service.spam_frame();
        self.clear_input();
        self.auto_parry.cache.clear_slashes_fury_counter();

        let reader = self.auto_parry.cache.slashes_fury_reader.take();
        let parry_reader = self.auto_parry.cache.parry_reader.take();
        let mut assist = std::mem::take(&mut self.assist);
        assist.reset();

        *self = Self::with_auth(auth);
        if let Some(frames) = frames {
            self.input.service.set_spam_frame(frames);
        }
        self.assist = assist;
        self.auto_parry.cache.slashes_fury_reader = reader;
        self.auto_parry.cache.parry_reader = parry_reader;

    }
}

impl CombatEngine {
    #[cfg(test)]
    pub(in crate::games::bladeball) fn with_input(
        input: Box<dyn InputSink>,
        auto_parry: AutoParryEngine,
        now: Instant,
    ) -> Self {

        Self::new(InputDispatcher::with_sink(input, now), auto_parry)

    }

    pub(crate) fn with_auth(auth: AuthService) -> Self {

        Self::new(InputDispatcher::with_auth(auth), AutoParryEngine::default())

    }

    pub(super) fn sync_config(&mut self, settings: &AppSettings, now: Instant) -> bool {

        if let Some(error) = self.input.begin_tick(now) {
            self.state.last_input_result = Some(error);
        }
        let next_config = CombatConfig::from_settings(settings);
        let config_changed = self.config.is_some_and(|current| current != next_config);
        let logic_mode_changed = self.config.is_some_and(|current| current.logic_mode != next_config.logic_mode);
        if config_changed {

            self.retire_pending_input();
            self.input.invalidate_config();
            self.pending_spam = None;
            self.spam_context = None;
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
            self.cursor_turns.clear();
            self.last_auto_spam_pass = None;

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
            assist: activity.assist,
            cue_advance_ms: settings.assist.cue_advance_ms,
            auto_parry: activity.auto_parry,
            humanizer: activity.humanizer,
            auto_curve: activity.auto_curve,
            slashes_fury: slashes_fury_enabled(settings, activity),
            external2_mode: settings.combat_logic_mode == CombatLogicMode::External2,
            randomized_curve_multiplier: guards.auto_parry.randomized_curve_multiplier,
            cooldown_protection: guards.auto_parry.cooldown_protection,
            aerodynamic_slash_detection: guards.auto_parry.aerodynamic_slash_detection,
            freeze_detection: guards.auto_parry.freeze_detection,
            telekinesis_detection: guards.auto_parry.telekinesis_detection,
            bounty_detection: guards.auto_parry.bounty_detection,
            martyrdom_detection: guards.auto_parry.martyrdom_detection,
            anti_phantom: guards.auto_parry.anti_phantom,
            singularity_detection: guards.auto_parry.singularity_check
                || guards.triggerbot.singularity_detection
                || guards.ability_triggerbot.singularity_detection
                || guards.auto_spam.singularity_check,
            pulse_detection: activity.auto_spam || guards.auto_spam.pulse_detection,
            pulse_model: None,
            closest_player_distance,
            scan_special_signals: guards.auto_parry.singularity_check
                || guards.auto_parry.freeze_detection
                || guards.auto_parry.telekinesis_detection
                || guards.auto_parry.bounty_detection
                || guards.auto_parry.martyrdom_detection
                || guards.auto_parry.aerodynamic_slash_detection
                || guards.auto_parry.anti_phantom
                || guards.triggerbot.singularity_detection
                || guards.ability_triggerbot.singularity_detection
                || guards.auto_spam.singularity_check
                || activity.auto_spam
                || guards.auto_spam.pulse_detection,
            input_allowed,
        }

    }
}
