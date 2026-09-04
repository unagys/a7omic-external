use super::{__action_status::Failure, *};
impl GameRuntime for Runtime {
    fn profile(&self) -> GameProfile {
        GameProfile::ViolenceDistrict
    }

    fn capabilities(&self) -> GameCapabilities {
        GameCapabilities {
            dynamic_world: true,
            ..Default::default()
        }
    }

    fn demand(&self, settings: &AppSettings) -> GameDemand {
        game_demand(self, settings)
    }

    fn player_enrichment(&self, _settings: &AppSettings) -> Option<PlayerEnrichment> {
        Some(enrich_players)
    }

    fn fastflags(&self, _settings: &AppSettings) -> FastFlagSettings {
        FastFlagSettings::default()
    }

    fn control(&mut self, settings: &AppSettings, _now: Instant) -> Result<(), String> {
        if !settings.violence_district.alerts.killer_nearby {
            self.alerts.clear_nearby();
        }
        if !settings.violence_district.alerts.generator_completed {
            self.alerts.clear_generators();
        }
        if !settings.violence_district.alerts.survivor_downed {
            self.alerts.clear_survivors();
        }
        Ok(())
    }

    fn player_roster_committed(
        &mut self,
        settings: &AppSettings,
        snapshot: &crate::services::players::PlayerRosterSnapshot,
    ) -> Result<(), String> {
        self.alerts
            .update_players(settings.violence_district.alerts, snapshot);
        self.latest_players = snapshot.clone();
        Ok(())
    }

    fn player_mods(&self, settings: &AppSettings) -> Option<PlayerModsSettings> {
        let player = settings.violence_district.player;
        let jump = match player.jump_mode {
            ViolenceDistrictJumpMode::Power
                if player.jump_power.is_finite()
                    && (0.0..=1_000.0).contains(&player.jump_power) =>
            {
                PlayerJump::Power(player.jump_power)
            }
            ViolenceDistrictJumpMode::Height
                if player.jump_height.is_finite()
                    && (0.0..=200.0).contains(&player.jump_height) =>
            {
                PlayerJump::Height(player.jump_height)
            }
            _ => PlayerJump::Disabled,
        };
        Some(PlayerModsSettings {
            walkspeed_enabled: player.walk_speed || player.no_slow || player.auto_sprint,
            walkspeed: if player.speed.is_finite() {
                player.speed.clamp(10.0, 150.0)
            } else {
                32.0
            },
            jump,
            clear_stun: player.no_stun && self.player_camera.stun_allowed(),
            fall_guard_enabled: player.no_fall_damage,
            camera_fov_enabled: player.fov_override,
            camera_fov_degrees: if player.fov.is_finite() {
                player.fov.clamp(50.0, 120.0)
            } else {
                70.0
            },
            ..Default::default()
        })
    }

    fn take_notice(&mut self) -> Option<GameNotificationRequest> {
        if let Some(notice) = self.actions.take_notice() {
            return Some(notice);
        }
        if let Some(token) = self.alerts.take_killer_nearby() {
            return Some(GameNotificationRequest {
                title: "Killer nearby",
                description: "A killer entered your alert range",
                kind: GameNotificationKind::Warning,
                source_key: token.key.into(),
                source_sequence: token.sequence,
                observed_at_ms: token.observed_at_ms,
            });
        }
        if let Some(token) = self.alerts.take_generator_completed() {
            return Some(GameNotificationRequest {
                title: "Generator completed",
                description: "A generator reached 100% repair progress",
                kind: GameNotificationKind::Success,
                source_key: token.key.into(),
                source_sequence: token.sequence,
                observed_at_ms: token.observed_at_ms,
            });
        }
        let token = self.alerts.take_survivor_downed()?;
        Some(GameNotificationRequest {
            title: "Survivor downed",
            description: "A survivor entered the downed state",
            kind: GameNotificationKind::Warning,
            source_key: token.key.into(),
            source_sequence: token.sequence,
            observed_at_ms: token.observed_at_ms,
        })
    }

    fn action_note(&self) -> Option<&str> {
        Some(self.action_notes.text())
    }

    fn world_committed(
        &mut self,
        settings: &AppSettings,
        snapshot: &WorldSnapshot,
        now_ms: u64,
    ) -> Result<(), String> {
        self.alerts
            .update(settings.violence_district.alerts, snapshot, now_ms);
        self.latest_world = Some(snapshot.clone());
        Ok(())
    }

    fn update_modifiers(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        input_allowed: bool,
        now: Instant,
    ) -> Result<(), String> {
        let recovering = self.input_pending;
        let recovery = if recovering {
            host.release_input()
                .and_then(|()| self.actions.cancel(host))
        } else {
            Ok(())
        };
        self.input_pending = recovery.is_err();
        let input_allowed = input_allowed && !recovering;
        if settings.violence_district.alerts.killer_nearby {
            self.alerts.update_nearby(
                settings.violence_district.alerts,
                host.local_snapshot().as_deref(),
                &host.player_roster(),
                crate::shared::time::unix_ms(),
            );
        }
        let previous_parry = self.last_parry;
        let parry_result =
            self.update_parry(host, settings.violence_district.combat, input_allowed, now);
        let parry_sent = self.last_parry.is_some() && self.last_parry != previous_parry;
        let input_allowed = input_allowed
            && !parry_sent
            && !parry_result.as_ref().is_err_and(Failure::input_failed);
        let action_result = self.actions.update(
            host,
            &settings.violence_district,
            self.latest_world.as_ref(),
            self.target_view.as_ref(),
            input_allowed,
            now,
        );
        let input_allowed =
            input_allowed && !action_result.as_ref().is_err_and(Failure::input_failed);
        let attack_result = self.update_attack(
            host,
            settings.violence_district.combat,
            input_allowed && !self.actions.busy(),
            now,
        );
        let input_allowed =
            input_allowed && !attack_result.as_ref().is_err_and(Failure::input_failed);
        let world_settings = settings.violence_district.world;
        let local = host.local_snapshot();
        let in_generator_range = generator_in_range(
            self.latest_world.as_ref(),
            world_settings.generator_range,
            local.as_deref(),
            crate::shared::time::unix_ms(),
        );
        let check_result = self.generator_skill_check.update(
            host,
            world_settings,
            in_generator_range,
            self.actions.context(Instant::now()),
            settings.violence_district.player.auto_wiggle,
            input_allowed && self.actions.qte_allowed(),
            now,
        );
        let visuals = &settings.violence_district.visuals;
        let avatar_settings = exact_scene_settings(visuals);
        if avatar_cards_enabled(visuals) {
            crate::shared::avatar_cache::request(
                self.latest_players
                    .players
                    .iter()
                    .filter(|player| match player_role::detect_player_role(player) {
                        player_role::ViolenceDistrictRole::Survivor => {
                            visuals.survivor_esp && visuals.survivor_avatar
                        }
                        player_role::ViolenceDistrictRole::Killer => {
                            visuals.killer_esp && visuals.killer_avatar
                        }
                        player_role::ViolenceDistrictRole::Unknown => false,
                    })
                    .filter_map(|player| player.user_id),
            );
        }
        if avatar_settings.enabled {
            if self.avatar_reader.is_none() {
                match host.clone_reader() {
                    Ok(reader) => {
                        self.avatar_reader = Some(reader);
                        self.avatar_error = None;
                    }
                    Err(error) => self.avatar_error = Some(error),
                }
            }
            let players =
                exact_scene_players(
                    &self.latest_players,
                    local.as_deref(),
                    &settings.violence_district.visuals,
                );

            if let Some(reader) = self.avatar_reader.as_ref() {
                self.avatar_scene
                    .prepare(reader, &players, None, &avatar_settings);
            }
        } else {
            self.avatar_error = None;
        }
        match self
            .player_camera
            .update(host, settings.violence_district.player, now)
        {
            Ok(true) => self.camera_error = None,
            Ok(false) => {}
            Err(error) => self.camera_error = Some(format!("Camera modifier paused: {error}")),
        }

        if visuals.generators
            || visuals.pallets
            || visuals.windows
            || visuals.exit_gates
            || visuals.hooks
            || visuals.hatch
            || (visuals.esp && (visuals.survivor_esp || visuals.killer_esp))
        {
            if let Some(world) = self.latest_world.as_ref()
                && self.world_depth_sequence != world.sequence
            {
                self.world_depth_ignored = world_overlay::occlusion_ignored_parts(world);
                self.world_depth_sequence = world.sequence;
            }
            match host.refresh_world_depth(Arc::clone(&self.world_depth_ignored), now) {
                Ok(depth) => {
                    self.world_depth = depth;
                    self.depth_error = None;
                }
                Err(error) => {
                    self.world_depth = Arc::from([]);
                    self.depth_error = Some(error);
                }
            }
        } else {
            self.depth_error = None;
            if !self.world_depth.is_empty() {
                self.world_depth = Arc::from([]);
            }
        }

        let requested = settings_from_app(settings);
        let changed = self.requested_visuals != Some(requested);
        let refresh_due = self
            .last_visual_attempt
            .is_none_or(|last| now.saturating_duration_since(last) >= __VISUAL_REFRESH_INTERVAL);
        if changed || refresh_due {
            self.requested_visuals = Some(requested);
            self.last_visual_attempt = Some(now);
            self.visual_error = if requested == ViolenceDistrictVisualPlanSettings::default() {
                self.visuals
                    .restore(host.process())
                    .err()
                    .map(|error| format!("Visual modifier restore pending: {error}"))
            } else {
                self.visuals
                    .update(host.process(), host.data_model(), requested)
                    .err()
                    .map(|error| format!("Visual modifier paused: {error}"))
            };
        }

        self.input_pending |= [
            parry_result.as_ref(),
            action_result.as_ref(),
            attack_result.as_ref(),
            check_result.as_ref(),
        ]
        .into_iter()
        .any(|result| result.is_err_and(Failure::input_failed));
        self.action_notes.update(
            [
                self.parry_note,
                self.attack_note,
                self.generator_skill_check.note(),
                __actions::any_action(&settings.violence_district).then(|| self.actions.note()),
            ],
            [parry_result, attack_result, check_result, action_result],
            [
                recovery.as_ref().err().map(String::as_str),
                self.avatar_error.as_deref(),
                self.camera_error.as_deref(),
                self.depth_error.as_deref(),
                self.visual_error.as_deref(),
                self.world_error.as_deref(),
            ],
        );
        match recovery {
            Err(error) => Err(format!("Input recovery failed: {error}")),
            Ok(()) => self.action_notes.result(),
        }
    }

    fn pause_input(
        &mut self,
        host: &mut dyn GameModifierHost,
        settings: &AppSettings,
        now: Instant,
    ) -> Result<(), String> {
        self.target_view = None;
        let settings = &settings.violence_district;
        let parry = self.update_parry(host, settings.combat, false, now);
        let attack = self.update_attack(host, settings.combat, false, now);
        let check = self.generator_skill_check.update(
            host,
            settings.world,
            false,
            None,
            settings.player.auto_wiggle,
            false,
            now,
        );
        let actions = self.actions.pause(host).map_err(Failure::Input);
        self.input_pending |= actions.is_err();
        self.action_notes.update(
            [
                self.parry_note,
                self.attack_note,
                self.generator_skill_check.note(),
                __actions::any_action(settings).then(|| self.actions.note()),
            ],
            [parry, attack, check, actions],
            [
                None,
                self.avatar_error.as_deref(),
                self.camera_error.as_deref(),
                self.depth_error.as_deref(),
                self.visual_error.as_deref(),
                self.world_error.as_deref(),
            ],
        );
        self.action_notes.result()
    }

    fn restore_modifiers(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
        let action_restore = self.actions.reset(host);
        self.input_pending |= action_restore.is_err();
        let input_restore = if self.input_pending {
            host.release_input()
        } else {
            Ok(())
        };
        self.input_pending = action_restore.is_err() || input_restore.is_err();
        self.alerts.clear();
        self.avatar_reader = None;
        self.avatar_error = None;
        self.avatar_scene = ExactSceneCache::default();
        self.latest_players = PlayerRosterSnapshot::default();
        self.last_attack = None;
        self.last_attack_attempt = None;
        self.last_parry = None;
        self.action_notes = __action_status::Notes::default();
        self.attack_note = None;
        self.parry_note = None;
        self.parry.reset();
        self.parry_local = None;
        self.parry_observer = None;
        self.target_view = None;
        self.generator_skill_check.reset();
        self.latest_world = None;
        self.world_error = None;
        self.world_observer = None;
        self.world_scene = world_overlay::SceneCache::default();
        self.world_depth = Arc::from([]);
        self.depth_error = None;
        self.world_depth_ignored = Arc::from([]);
        self.world_depth_sequence = 0;
        let results = [
            action_restore,
            input_restore,
            self.player_camera.restore(host.process()),
            self.visuals.restore(host.process()),
        ];
        self.requested_visuals = None;
        self.last_visual_attempt = None;
        self.camera_error = None;
        self.visual_error = None;
        results
            .into_iter()
            .find_map(Result::err)
            .map_or(Ok(()), Err)
    }

    fn render(
        &mut self,
        host: &mut dyn GameFrameHost,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        self.render_frame(host, settings, bounds)
    }

    fn observe_world(
        &mut self,
        host: &mut dyn GameModifierHost,
        now: Instant,
    ) -> Result<Option<WorldObservation>, String> {
        if self
            .world_observer
            .as_ref()
            .is_some_and(WorldObserver::stopped)
        {
            self.world_observer = None;
        }
        if self.world_observer.is_none() {
            match host.clone_reader().and_then(WorldObserver::spawn) {
                Ok(observer) => self.world_observer = Some(observer),
                Err(error) => {
                    self.world_error = Some(error.clone());
                    return Err(error);
                }
            }
        }
        match self
            .world_observer
            .as_mut()
            .and_then(|observer| observer.refresh(host, now))
        {
            Some(Ok(observation)) => {
                self.world_error =
                    (!observation.issues.is_empty()).then(|| observation.issues.join("; "));
                Ok(Some(observation))
            }
            Some(Err(error)) => {
                self.world_error = Some(error.clone());
                Err(error)
            }
            None => Ok(None),
        }
    }
}
