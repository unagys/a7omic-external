mod __runtime {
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
            __radar::clear();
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
                walkspeed_enabled: player.walk_speed || player.no_slow,
                walkspeed_floor: player.no_slow && !player.walk_speed,
                walkspeed: if player.speed.is_finite() {
                    player.speed.clamp(10.0, 150.0)
                } else {
                    32.0
                },
                jump,
                clear_stun: player.no_stun && self.player_camera.stun_allowed(),
                // local health rollback is not vd fall prevention.
                fall_guard_enabled: false,
                camera_fov_enabled: player.fov_override,
                camera_fov_degrees: if player.fov.is_finite() {
                    player.fov.clamp(50.0, 120.0)
                } else {
                    70.0
                },
                ..Default::default()
            })
        }

        fn has_notice(&self) -> bool {
            self.actions.has_notice() || self.alerts.has_notice()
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
            Some(if self.action_text.is_empty() {
                self.action_notes.text()
            } else {
                &self.action_text
            })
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
            let focused = input_allowed;
            let recovering = self.input_pending;
            let recovery = if recovering {
                host.release_input()
                    .and_then(|()| self.flashlight.reset(host, now))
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
            let crouch_result =
                self.crouch
                    .update(host, settings.violence_district.player, input_allowed, now);
            let input_allowed = input_allowed
                && !self.crouch.busy()
                && !crouch_result.as_ref().is_err_and(Failure::input_failed);
            let flashlight_result = self.flashlight.update(
                host,
                settings.violence_district.combat,
                self.target_view.as_ref(),
                input_allowed,
                now,
            );
            let input_allowed = input_allowed
                && !self.flashlight.busy()
                && !flashlight_result.as_ref().is_err_and(Failure::input_failed);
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
                input_allowed && self.actions.idle_input(Instant::now()),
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
            let sprint_result = self.sprint.update(
                host,
                settings.violence_district.player,
                input_allowed
                    && self.actions.idle_input(Instant::now())
                    && !parry_sent
                    && !check_result.as_ref().is_err_and(Failure::input_failed),
                self.actions.sprint_state(Instant::now()),
            );
            let visuals = &settings.violence_district.visuals;
            let external = external_config(settings.violence_district.external);
            let cure_geometry = external.cure && self.external.cure_observed();
            let target_range = if settings.violence_district.aim.mode
                != crate::settings::ViolenceDistrictAimMode::Off
            {
                Some(1000.0)
            } else {
                (settings.violence_district.silent_aim.binding.enabled && visuals.silent_target_esp)
                    .then_some(settings.violence_district.silent_aim.targeting.range)
            };
            let mut avatar_settings = exact_scene_settings(visuals);
            if let Some(range) = target_range {
                avatar_settings.enabled = true;
                avatar_settings.max_distance = avatar_settings.max_distance.max(range);
            }
            if avatar_cards_enabled(visuals) {
                crate::shared::avatar_cache::request(
                    self.latest_players
                        .players
                        .iter()
                        .filter(|player| {
                            match player_role::detect_player_role(player) {
                                player_role::ViolenceDistrictRole::Survivor => {
                                    visuals.survivor_esp && visuals.survivor_avatar
                                }
                                player_role::ViolenceDistrictRole::Killer => {
                                    visuals.killer_esp && visuals.killer_avatar
                                }
                                player_role::ViolenceDistrictRole::Unknown => false,
                            }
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
                let players = outline_players(
                    &self.latest_players,
                    local.as_deref(),
                    &settings.violence_district.visuals,
                    None,
                    target_range,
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
                || target_range.is_some()
                || external.chase
                || cure_geometry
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
                        self.character_depth = host.character_world_depth(now);
                        self.radar_geometry = if external.chase || cure_geometry {
                            host.world_geometry(now)
                        } else {
                            None
                        };
                        self.depth_error = None;
                    }
                    Err(error) => {
                        self.world_depth = Arc::from([]);
                        self.character_depth = Arc::from([]);
                        self.radar_geometry = None;
                        self.depth_error = Some(error);
                    }
                }
            } else {
                self.depth_error = None;
                self.character_depth = Arc::from([]);
                self.radar_geometry = None;
                if !self.world_depth.is_empty() {
                    self.world_depth = Arc::from([]);
                }
            }

            self.external.update(
                host,
                external,
                local.clone(),
                &self.latest_players,
                self.latest_world.as_ref(),
                Arc::clone(&self.world_depth),
                self.radar_geometry
                    .as_ref()
                    .map(|geometry| geometry.observed_at),
                now,
                crate::shared::time::unix_ms(),
            );
            self.external.update_killers(
                host,
                external,
                self.target_view.as_ref(),
                focused,
                crate::shared::time::unix_ms(),
            );

            let requested = settings_from_app(settings);
            let changed = self.requested_visuals != Some(requested);
            let refresh_due = self.last_visual_attempt.is_none_or(|last| {
                now.saturating_duration_since(last) >= __visual_refresh_interval
            });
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
                crouch_result.as_ref(),
                flashlight_result.as_ref(),
                action_result.as_ref(),
                attack_result.as_ref(),
                check_result.as_ref(),
            ]
            .into_iter()
            .any(|result| result.is_err_and(Failure::input_failed));
            self.input_pending |= sprint_result.is_err();
            self.action_notes.update(
                [
                    self.parry_note,
                    self.crouch.note(),
                    self.attack_note,
                    self.generator_skill_check.note(),
                    __actions::any_action(&settings.violence_district).then(|| self.actions.note()),
                ],
                [
                    parry_result,
                    crouch_result,
                    attack_result,
                    check_result,
                    action_result,
                ],
                [
                    recovery
                        .as_ref()
                        .err()
                        .or(sprint_result.as_ref().err())
                        .map(String::as_str),
                    self.avatar_error.as_deref(),
                    self.camera_error.as_deref(),
                    self.depth_error.as_deref(),
                    self.visual_error.as_deref(),
                    self.world_error.as_deref(),
                    self.sprint.note(),
                ],
            );
            self.refresh_action_text(
                settings.violence_district.combat.flashlight_assist,
                &flashlight_result,
                external,
            );
            match recovery {
                Err(error) => Err(format!("Input recovery failed: {error}")),
                Ok(()) => {
                    sprint_result?;
                    if let Err(Failure::Input(error)) = flashlight_result {
                        return Err(format!("Flashlight input failed: {error}"));
                    }
                    self.action_notes.result()
                }
            }
        }

        fn pause_input(
            &mut self,
            host: &mut dyn GameModifierHost,
            settings: &AppSettings,
            now: Instant,
        ) -> Result<(), String> {
            self.target_view = None;
            self.external.pause_killers();
            let sprint = self.sprint.release(host);
            let settings = &settings.violence_district;
            let parry = self.update_parry(host, settings.combat, false, now);
            let crouch = self.crouch.update(host, settings.player, false, now);
            let flashlight = self
                .flashlight
                .update(host, settings.combat, None, false, now);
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
            let actions = self.actions.pause(host).and(sprint).map_err(Failure::Input);
            self.input_pending |= actions.is_err()
                || flashlight.as_ref().is_err_and(Failure::input_failed)
                || crouch.as_ref().is_err_and(Failure::input_failed);
            self.action_notes.update(
                [
                    self.parry_note,
                    self.crouch.note(),
                    self.attack_note,
                    self.generator_skill_check.note(),
                    __actions::any_action(settings).then(|| self.actions.note()),
                ],
                [parry, crouch, attack, check, actions],
                [
                    None,
                    self.avatar_error.as_deref(),
                    self.camera_error.as_deref(),
                    self.depth_error.as_deref(),
                    self.visual_error.as_deref(),
                    self.world_error.as_deref(),
                    settings
                        .player
                        .auto_sprint
                        .then_some("Paused: game input is not focused or is disabled"),
                ],
            );
            self.refresh_action_text(
                settings.combat.flashlight_assist,
                &flashlight,
                external_config(settings.external),
            );
            if let Err(Failure::Input(error)) = flashlight {
                return Err(format!("Flashlight input failed: {error}"));
            }
            self.action_notes.result()
        }

        fn restore_modifiers(&mut self, host: &mut dyn GameModifierHost) -> Result<(), String> {
            let crouch_restore = self.crouch.reset(host);
            let flashlight_restore = self.flashlight.reset(host, Instant::now());
            let sprint_restore = self.sprint.release(host);
            let action_restore = self.actions.reset(host);
            self.input_pending |=
                action_restore.is_err() || sprint_restore.is_err() || crouch_restore.is_err();
            self.input_pending |= flashlight_restore.is_err();
            let input_restore = if self.input_pending {
                host.release_input()
            } else {
                Ok(())
            };
            self.input_pending = crouch_restore.is_err()
                || sprint_restore.is_err()
                || flashlight_restore.is_err()
                || action_restore.is_err()
                || input_restore.is_err();
            self.alerts.clear();
            self.avatar_reader = None;
            self.avatar_error = None;
            self.avatar_scene = ExactSceneCache::default();
            self.latest_players = PlayerRosterSnapshot::default();
            self.last_attack = None;
            self.last_attack_attempt = None;
            self.last_parry = None;
            self.action_notes = __action_status::Notes::default();
            self.action_text.clear();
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
            self.character_depth = Arc::from([]);
            self.radar_geometry = None;
            __radar::clear();
            self.muted_visuals = None;
            self.depth_error = None;
            self.world_depth_ignored = Arc::from([]);
            self.world_depth_sequence = 0;
            self.external.clear();
            let results = [
                crouch_restore,
                flashlight_restore,
                sprint_restore,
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
}

mod __runtime_render {
    use super::*;
    use crate::shared::frame::ExactMeshStyle;

    impl Runtime {
        pub(super) fn render_frame(
            &mut self,
            host: &mut dyn GameFrameHost,
            settings: &AppSettings,
            bounds: WindowBounds,
        ) -> Result<RenderFrame, String> {
            self.target_view = None;
            let Some(source) = host.frame_source(GameProfile::ViolenceDistrict, bounds)? else {
                return Ok(RenderFrame {
                    width: bounds.width,
                    height: bounds.height,
                    ..Default::default()
                });
            };
            if source.profile != GameProfile::ViolenceDistrict
                || source.roster_sequence == 0
                || source.roster.sequence != source.roster_sequence
                || source.bounds != bounds
            {
                return Ok(RenderFrame {
                    width: bounds.width,
                    height: bounds.height,
                    ..Default::default()
                });
            }

            let now_ms = crate::shared::time::unix_ms();
            let external = settings.violence_district.external;
            let radar_chase = if external.chase_assist {
                source
                    .local_player
                    .as_deref()
                    .zip(self.latest_world.as_ref())
                    .and_then(|(local, world)| {
                        self.external
                            .chase(local, &source.roster, world, &self.world_depth, now_ms)
                    })
            } else {
                None
            };
            let sampled_at = Instant::now();
            let original = &settings.violence_district.visuals;
            let hud_busy = original.fade_during_interactions
                && source
                    .local_player
                    .as_deref()
                    .is_some_and(|local| self.actions.hud_busy(local, sampled_at));
            let visuals = if hud_busy {
                if self
                    .muted_visuals
                    .as_ref()
                    .is_none_or(|(cached, _)| cached != original)
                {
                    let mut muted = original.clone();
                    muted.esp_opacity *= 0.2;
                    self.muted_visuals = Some((original.clone(), muted));
                }
                &self
                    .muted_visuals
                    .as_ref()
                    .expect("muted visuals were cached")
                    .1
            } else {
                original
            };
            let (view, markers) =
                __esp_presets::collect(&source, self.latest_world.as_ref(), visuals, now_ms);
            let detailed =
                visuals.esp_preset == crate::settings::ViolenceDistrictEspPreset::Detailed;
            self.world_scene.view = view;
            let mut frame = player_esp::build_frame(
                &source.roster,
                source.view_projection,
                source.bounds,
                visuals,
                now_ms,
                (__silent::aiming(source.local_player.as_deref(), now_ms)
                    && __silent::passive(source.local_player.as_deref(), now_ms) == Some(false))
                .then_some(__silent::__passive_cooldown_color),
            );
            if !detailed {
                frame.commands.extend(__esp_labels::draw(
                    &markers,
                    view,
                    visuals,
                    bounds.width,
                    bounds.height,
                    now_ms,
                ));
            }
            if external.scp_esp {
                __npc::draw(
                    &mut frame.commands,
                    self.external.npcs(),
                    source
                        .local_player
                        .as_ref()
                        .map_or(0, |local| local.character_address),
                    source.view_projection,
                    bounds,
                    now_ms,
                );
            }
            if external.chase_assist
                && let Some(local) = source.local_player.as_deref()
                && let Some(recommendation) = radar_chase
            {
                __external_render::chase(
                    &mut frame,
                    &recommendation,
                    local,
                    self.external.mechanic().chased,
                    self.external.mechanic().source_data_model,
                    source.view_projection,
                    bounds,
                    now_ms,
                );
            }
            if external.ability_hazard_esp {
                __ability_hazard::draw(
                    &mut frame.commands,
                    self.external.hazards(),
                    source.view_projection,
                    bounds,
                    now_ms,
                );
            }
            if external.cure_predictor
                && let Some((local, world)) = source
                    .local_player
                    .as_deref()
                    .zip(self.latest_world.as_ref())
                && let Some((prediction, request, geometry)) =
                    self.external.cure(local, world, &self.world_depth, now_ms)
            {
                __external_render::cure(
                    &mut frame,
                    prediction,
                    request,
                    geometry,
                    source.view_projection,
                    bounds,
                    now_ms,
                );
            }
            if (external.stalker_assist || external.hidden_assist)
                && let Some(local) = source.local_player.as_deref()
            {
                let (stalker, hidden) = self.external.killer_targets(local, &source.roster, now_ms);
                if external.stalker_assist
                    && let Some(target) = stalker
                {
                    __external_render::killer_target(
                        &mut frame,
                        target,
                        source.view_projection,
                        bounds,
                    );
                }
                if external.hidden_assist
                    && let Some(output) = hidden
                {
                    match output {
                        __killer_assists::HiddenOutput::Mark(target) => {
                            __external_render::killer_target(
                                &mut frame,
                                target,
                                source.view_projection,
                                bounds,
                            );
                        }
                        __killer_assists::HiddenOutput::Leap { .. } => {
                            __external_render::hidden_landing(
                                &mut frame,
                                output,
                                source.view_projection,
                                bounds,
                                now_ms,
                            );
                        }
                    }
                }
            }
            if external.round_status
                && let Some(local) = source.local_player.as_deref()
                && local.character_address == self.external.mechanic().source_character
                && player_role::detect_player_role(local)
                    == player_role::ViolenceDistrictRole::Survivor
                && let Some(label) = self.external.round_label(now_ms)
            {
                __external_render::round(&mut frame, label, bounds);
            }
            let silent_target = if settings.violence_district.silent_aim.binding.enabled
                && __silent::aiming(source.local_player.as_deref(), now_ms)
            {
                host.draw_silent_overlay(&mut frame, &settings.violence_district.silent_aim)
            } else {
                None
            }
            .filter(|_| visuals.silent_target_esp);
            let aim_target =
                host.draw_district_aim(&mut frame, &source, settings.violence_district.aim);
            let selected_target = aim_target.map(|target| target.key).or(silent_target);
            if settings.violence_district.silent_aim.binding.enabled {
                __silent::draw_passive(&mut frame, source.local_player.as_deref(), now_ms);
            }
            draw_crosshair(&mut frame, bounds, &settings.universal.utilities.crosshair);
            let combat = settings.violence_district.combat;
            __attack_range::draw(&mut frame.commands, &source, combat, now_ms);
            if combat.target_indicator
                && selected_target.is_none()
                && let Some(local) = source.local_player.as_deref()
            {
                let target = if combat.auto_attack
                    && player_role::detect_player_role(local)
                        == player_role::ViolenceDistrictRole::Killer
                {
                    __attack::select(local, &source.roster, &source, combat, now_ms)
                } else {
                    __targeting::select(
                        local,
                        &source.roster,
                        source.view_projection,
                        source.bounds,
                        combat,
                        now_ms,
                    )
                };
                if let Some(target) = target {
                    __targeting::draw(&mut frame.commands, &target);
                }
            }
            let mut avatar_settings = exact_scene_settings(visuals);
            if selected_target.is_some() {
                avatar_settings.enabled = true;
                avatar_settings.max_distance =
                    avatar_settings.max_distance.max(if aim_target.is_some() {
                        1000.0
                    } else {
                        settings.violence_district.silent_aim.targeting.range
                    });
            }
            if avatar_settings.enabled {
                let players = outline_players(
                    &source.roster,
                    source.local_player.as_deref(),
                    visuals,
                    selected_target,
                    selected_target.map(|_| {
                        if aim_target.is_some() {
                            1000.0
                        } else {
                            settings.violence_district.silent_aim.targeting.range
                        }
                    }),
                );
                let alpha = (visuals.esp_opacity.clamp(0.0, 100.0) * 2.55).round() as u8;
                let colors = players
                    .iter()
                    .map(|player| {
                        let role = player_role::detect_player_role(player);
                        if let Some(target) = aim_target.filter(|target| target.key == player.key) {
                            return (player.key, target.color, ExactMeshStyle::Silhouette);
                        }
                        let selected = silent_target == Some(player.key);
                        let color = if selected {
                            &visuals.silent_target_color
                        } else {
                            match role {
                                self::player_role::ViolenceDistrictRole::Survivor
                                    if visuals.downed_indicator
                                        && player.life_state == PlayerLifeState::Downed =>
                                {
                                    &visuals.downed_survivor_color
                                }
                                self::player_role::ViolenceDistrictRole::Survivor => {
                                    &visuals.survivor_color
                                }
                                self::player_role::ViolenceDistrictRole::Killer => {
                                    &visuals.killer_color
                                }
                                self::player_role::ViolenceDistrictRole::Unknown => unreachable!(),
                            }
                        };

                        let fade = __visibility::distance_opacity(
                            player.distance,
                            __visibility::player_limit(visuals),
                            visuals.fade_by_distance,
                        );
                        (
                            player.key,
                            with_alpha(
                                parse_color(color),
                                if selected {
                                    255
                                } else {
                                    (f32::from(alpha)
                                        * fade
                                        * view.player_opacity(player, visuals, now_ms))
                                    .round() as u8
                                },
                            ),
                            if visuals.character_wallcheck {
                                ExactMeshStyle::Silhouette
                            } else {
                                ExactMeshStyle::Outline
                            },
                        )
                    })
                    .collect::<Vec<_>>();

                frame.exact_scene = self.avatar_scene.build_outlines(
                    &players,
                    source.view_projection,
                    &avatar_settings,
                    &colors,
                );
                if let Some(scene) = frame.exact_scene.as_mut() {
                    scene.depth_meshes = Arc::clone(&self.character_depth);
                }
                if aim_target.is_none()
                    && let Some(player) = players
                        .iter()
                        .find(|player| silent_target == Some(player.key))
                {
                    __silent::draw_target(
                        &mut frame,
                        player,
                        source.view_projection,
                        bounds,
                        parse_color(&visuals.silent_target_color),
                    );
                }
            }
            if let Some(world) = self.latest_world.as_ref() {
                frame.world_scene = world_overlay::build_scene(
                    &mut self.world_scene,
                    world,
                    source.view_projection,
                    Arc::clone(&self.world_depth),
                    visuals,
                    now_ms,
                );
                if detailed {
                    frame.commands.extend(world_overlay::build_commands(
                        world,
                        source.view_projection,
                        source.bounds,
                        visuals,
                        now_ms,
                    ));
                }
            }
            if combat.auto_attack
                || combat.auto_parry
                || combat.flashlight_assist
                || combat.lunge_assist
                || combat.target_indicator
                || external.stalker_assist
                || external.hidden_assist
            {
                self.target_view = Some((source, sampled_at));
            }
            Ok(frame)
        }
    }
}

#[cfg(test)]
mod violence_district_tests {
    use std::sync::Arc;
    use std::time::Instant;

    use crate::games::game_runtime::{GameNotificationKind, GameRuntime};
    use crate::process::WindowBounds;
    use crate::services::players::{
        PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
    };
    use crate::services::world::{
        PalletState, WorldEntityKey, WorldEntityKind, WorldEntitySnapshot, WorldMeshEdge,
        WorldMeshGeometry, WorldMeshTriangle, WorldPartGeometry, WorldSnapshot,
    };
    use crate::settings::{
        AppSettings, PlayerJump, ViolenceDistrictAlertPatch, ViolenceDistrictAlertSettings,
        ViolenceDistrictBoxMode, ViolenceDistrictJumpMode, ViolenceDistrictPatch,
        ViolenceDistrictSettings, ViolenceDistrictVisualPatch,
    };
    use crate::shared::frame::{DrawCommand, MeshVertex, RenderFrame, TextFont};
    use crate::shared::render::draw_crosshair;
    use crate::shared::shared_math::{Mat3, Mat4, Vec2, Vec3};

    use super::alerts::AlertState;
    use super::player_camera::{camera_plan, clear_stun_allowed};
    use super::player_esp::build_frame as build_player_frame;
    use super::player_role::{ViolenceDistrictRole, detect_player_role};
    use super::player_state::ViolenceDistrictPlayerState;
    use super::world_overlay::{
        SceneCache, build_commands as build_world_commands, build_scene as build_world_scene,
        occlusion_ignored_parts,
    };

    fn build_frame(
        roster: &PlayerRosterSnapshot,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &crate::settings::ViolenceDistrictVisualSettings,
        now_ms: u64,
    ) -> RenderFrame {
        build_player_frame(roster, matrix, bounds, settings, now_ms, None)
    }

    fn player(team_name: Option<&str>) -> PlayerSnapshot {
        PlayerSnapshot {
            team_name: team_name.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn violence_district_uses_the_shared_touching_crosshair() {
        let bounds = WindowBounds {
            width: 800,
            height: 600,
            ..Default::default()
        };
        let mut settings = crate::settings::UniversalCrosshairSettings {
            enabled: true,
            color: "#FFFFFF".to_string(),
            size: 4.0,
            gap: 0.0,
            thickness: 1.0,
            ..Default::default()
        };
        let mut frame = RenderFrame::default();

        draw_crosshair(&mut frame, bounds, &settings);

        assert_eq!(frame.commands.len(), 4);
        assert!(frame.commands.iter().all(|command| matches!(
            command,
            DrawCommand::Line { color: [255, 255, 255, 255], thickness, .. }
                if *thickness == 1.0
        )));
        assert!(frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::Line { start, end, .. }
                if *start == (Vec2 { x: 396.0, y: 300.0 })
                    && *end == (Vec2 { x: 400.0, y: 300.0 })
        )));
        assert!(frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::Line { start, end, .. }
                if *start == (Vec2 { x: 400.0, y: 300.0 })
                    && *end == (Vec2 { x: 404.0, y: 300.0 })
        )));
        settings.enabled = false;
        frame.commands.clear();
        draw_crosshair(&mut frame, bounds, &settings);
        assert!(frame.commands.is_empty());
    }

    fn world_geometry(position: Vec3) -> Arc<[WorldPartGeometry]> {
        let vertices: Arc<[Vec3]> = Arc::from([
            Vec3 {
                x: -1.0,
                y: -1.0,
                z: -1.0,
            },
            Vec3 {
                x: 1.0,
                y: -1.0,
                z: -1.0,
            },
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: -1.0,
            },
            Vec3 {
                x: -1.0,
                y: 1.0,
                z: -1.0,
            },
            Vec3 {
                x: -1.0,
                y: -1.0,
                z: 1.0,
            },
            Vec3 {
                x: 1.0,
                y: -1.0,
                z: 1.0,
            },
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
            Vec3 {
                x: -1.0,
                y: 1.0,
                z: 1.0,
            },
        ]);
        let triangles: Arc<[WorldMeshTriangle]> = Arc::from([
            WorldMeshTriangle {
                vertices: [0, 1, 2],
            },
            WorldMeshTriangle {
                vertices: [0, 2, 3],
            },
            WorldMeshTriangle {
                vertices: [4, 6, 5],
            },
            WorldMeshTriangle {
                vertices: [4, 7, 6],
            },
            WorldMeshTriangle {
                vertices: [0, 4, 5],
            },
            WorldMeshTriangle {
                vertices: [0, 5, 1],
            },
            WorldMeshTriangle {
                vertices: [1, 5, 6],
            },
            WorldMeshTriangle {
                vertices: [1, 6, 2],
            },
            WorldMeshTriangle {
                vertices: [2, 6, 7],
            },
            WorldMeshTriangle {
                vertices: [2, 7, 3],
            },
            WorldMeshTriangle {
                vertices: [3, 7, 4],
            },
            WorldMeshTriangle {
                vertices: [3, 4, 0],
            },
        ]);
        let edges = Arc::from(
            [
                ([0, 1], [0, 4]),
                ([1, 2], [0, 6]),
                ([2, 3], [1, 8]),
                ([3, 0], [1, 10]),
                ([4, 5], [2, 4]),
                ([5, 6], [2, 7]),
                ([6, 7], [3, 9]),
                ([7, 4], [3, 11]),
                ([0, 4], [5, 10]),
                ([1, 5], [4, 6]),
                ([2, 6], [7, 8]),
                ([3, 7], [9, 11]),
            ]
            .map(|(vertices, faces)| WorldMeshEdge {
                vertices,
                faces,
                face_count: 2,
                crease: true,
            }),
        );
        let render_vertices = Arc::from(
            vertices
                .iter()
                .map(|vertex| MeshVertex {
                    position: [vertex.x, vertex.y, vertex.z],
                    normal: [0.0, 1.0, 0.0],
                    joints: [0; 4],
                    weights: [0.0; 4],
                })
                .collect::<Vec<_>>(),
        );
        let render_indices = Arc::from(
            triangles
                .iter()
                .flat_map(|triangle| triangle.vertices)
                .collect::<Vec<_>>(),
        );

        Arc::from([WorldPartGeometry {
            address: 0x2000,
            position,
            rotation: Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            size: Vec3 {
                x: 4.0,
                y: 4.0,
                z: 4.0,
            },
            authored_scale: None,
            mesh_id: Some(1),
            mesh: Some(Arc::new(WorldMeshGeometry {
                vertices,
                triangles,
                edges,
                render_vertices,
                render_indices,
                center: Vec3::default(),
                extent: Vec3 {
                    x: 2.0,
                    y: 2.0,
                    z: 2.0,
                },
            })),
        }])
    }

    fn detailed_world_geometry(position: Vec3) -> Arc<[WorldPartGeometry]> {
        let mut geometry = world_geometry(position).to_vec();
        let part = &mut geometry[0];
        let mesh = Arc::make_mut(part.mesh.as_mut().unwrap());
        let mut vertices = mesh.vertices.to_vec();
        let mut triangles = mesh.triangles.to_vec();
        let mut edges = mesh.edges.to_vec();

        vertices.push(Vec3 {
            x: 0.0,
            y: 1.6,
            z: 0.0,
        });
        for (start, end) in [(0, 1), (1, 5), (5, 4), (4, 0)] {
            let face = triangles.len() as u32;

            triangles.push(WorldMeshTriangle {
                vertices: [start, end, 8],
            });
            edges.push(WorldMeshEdge {
                vertices: [end, 8],
                faces: [face, face],
                face_count: 1,
                crease: true,
            });
        }
        mesh.vertices = Arc::from(vertices);
        mesh.triangles = Arc::from(triangles);
        mesh.edges = Arc::from(edges);
        mesh.render_vertices = Arc::from(
            mesh.vertices
                .iter()
                .map(|vertex| MeshVertex {
                    position: [vertex.x, vertex.y, vertex.z],
                    normal: [0.0, 1.0, 0.0],
                    joints: [0; 4],
                    weights: [0.0; 4],
                })
                .collect::<Vec<_>>(),
        );
        mesh.render_indices = Arc::from(
            mesh.triangles
                .iter()
                .flat_map(|triangle| triangle.vertices)
                .collect::<Vec<_>>(),
        );

        Arc::from(geometry)
    }

    fn generator_world(
        sequence: u64,
        updated_at_ms: u64,
        generation: u64,
        progress: Option<f32>,
    ) -> WorldSnapshot {
        WorldSnapshot {
            sequence,
            updated_at_ms,
            entities: Arc::from([WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x1000,
                    generation,
                },
                kind: WorldEntityKind::Generator,
                name: "Generator".to_string(),
                position: Vec3::default(),
                distance: 0.0,
                geometry: detailed_world_geometry(Vec3::default()),
                occlusion_parts: Arc::from([0x2000, 0x2fff]),
                generator_activity: Default::default(),
                generator_progress: progress,
                pallet_state: None,
            }]),
        }
    }

    #[test]
    fn generator_range_requires_a_nearby_valid_generator() {
        let mut generator = generator_world(1, 1_000, 1, Some(0.63)).entities[0].clone();
        generator.distance = 12.0;
        let world = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([generator]),
        };

        let local = PlayerSnapshot {
            position: Some(Vec3 {
                x: -12.0,
                y: 0.0,
                z: 0.0,
            }),
            updated_at_ms: 1_000,
            ..Default::default()
        };
        assert!(!super::generator_in_range(
            Some(&world),
            11.0,
            Some(&local),
            1_000
        ));
        assert!(super::generator_in_range(
            Some(&world),
            12.0,
            Some(&local),
            1_000
        ));
        assert!(!super::generator_in_range(
            Some(&world),
            f32::NAN,
            Some(&local),
            1_000
        ));
        assert!(!super::generator_in_range(None, 50.0, Some(&local), 1_000));
    }

    #[test]
    fn generator_range_uses_current_motion_and_rejects_completed_or_stale_generators() {
        let mut world = generator_world(1, 1_000, 1, Some(0.63));
        Arc::make_mut(&mut world.entities)[0].distance = 100.0;
        let mut local = PlayerSnapshot {
            position: Some(Vec3::default()),
            updated_at_ms: 1_000,
            ..Default::default()
        };
        assert!(super::generator_in_range(
            Some(&world),
            12.0,
            Some(&local),
            1_000
        ));
        local.position = Some(Vec3 {
            x: 30.0,
            y: 0.0,
            z: 0.0,
        });
        Arc::make_mut(&mut world.entities)[0].distance = 0.0;
        assert!(!super::generator_in_range(
            Some(&world),
            12.0,
            Some(&local),
            1_000
        ));
        local.position = Some(Vec3::default());
        Arc::make_mut(&mut world.entities)[0].generator_progress = Some(1.0);
        assert!(!super::generator_in_range(
            Some(&world),
            12.0,
            Some(&local),
            1_000
        ));
        Arc::make_mut(&mut world.entities)[0].generator_progress = None;
        assert!(super::generator_in_range(
            Some(&world),
            12.0,
            Some(&local),
            1_000
        ));
        assert!(!super::generator_in_range(
            Some(&world),
            12.0,
            Some(&local),
            1_101
        ));
        local.updated_at_ms = 2_001;
        assert!(!super::generator_in_range(
            Some(&world),
            12.0,
            Some(&local),
            2_001
        ));
    }

    #[test]
    fn world_depth_ignore_list_includes_non_visual_parts_owned_by_generator() {
        let world = generator_world(1, 1_000, 1, Some(0.63));

        assert_eq!(occlusion_ignored_parts(&world).as_ref(), &[0x2000, 0x2fff]);
    }

    #[test]
    fn detects_only_known_violence_district_teams() {
        assert_eq!(
            detect_player_role(&player(Some("Survivors"))),
            ViolenceDistrictRole::Survivor
        );
        assert_eq!(
            detect_player_role(&player(Some("Killer"))),
            ViolenceDistrictRole::Killer
        );
        assert_eq!(
            detect_player_role(&player(Some(" survivors "))),
            ViolenceDistrictRole::Survivor
        );
        assert_eq!(
            detect_player_role(&player(Some("KILLER"))),
            ViolenceDistrictRole::Killer
        );
        assert_eq!(
            detect_player_role(&player(Some("Lobby"))),
            ViolenceDistrictRole::Unknown
        );
        assert_eq!(
            detect_player_role(&player(Some("Survivor"))),
            ViolenceDistrictRole::Unknown
        );
        assert_eq!(
            detect_player_role(&player(None)),
            ViolenceDistrictRole::Unknown
        );
    }

    #[test]
    fn camera_fov_defaults_to_game_control() {
        let settings = AppSettings::default();
        let modifiers = super::Runtime::default().player_mods(&settings).unwrap();

        assert!(!modifiers.camera_fov_enabled);
    }

    #[test]
    fn gameplay_automation_owns_input_and_uses_full_rate_control() {
        let mut settings = AppSettings::default();
        let runtime = super::Runtime::default();

        let idle = runtime.demand(&settings);
        assert!(!idle.input_busy);
        assert!(!idle.full_rate_control);

        settings.violence_district.player.third_person = true;
        let camera = runtime.demand(&settings);
        assert!(!camera.input_busy);
        assert!(camera.full_rate_control);
        settings.violence_district.player.third_person = false;
        settings.violence_district.player.no_camera_shake = true;
        assert!(runtime.demand(&settings).full_rate_control);
        settings.violence_district.player.no_camera_shake = false;

        settings.violence_district.world.auto_self_heal = true;
        let actions = runtime.demand(&settings);
        assert!(actions.input_busy);
        assert!(actions.full_rate_control);

        settings.violence_district.world.auto_self_heal = false;
        settings.violence_district.combat.auto_parry = true;
        let combat = runtime.demand(&settings);
        assert!(combat.input_busy);
        assert!(combat.full_rate_control);

        settings.violence_district.silent_aim.binding.enabled = true;
        let silent = runtime.demand(&settings);
        assert!(silent.silent_aim_only);
        assert!(!silent.universal_tools);
        assert!(silent.input_busy);
        assert!(silent.full_rate_control);
        assert!(silent.full_skeleton);
    }

    #[test]
    fn supported_player_modifiers_have_exact_contracts() {
        let mut settings = AppSettings::default();
        settings.violence_district.player.walk_speed = true;
        settings.violence_district.player.speed = 48.0;
        settings.violence_district.player.jump_mode = ViolenceDistrictJumpMode::Power;
        settings.violence_district.player.jump_power = 64.0;
        settings.violence_district.player.jump_height = 9.5;
        settings.violence_district.player.fov_override = true;
        settings.violence_district.player.fov = 82.0;

        let modifiers = super::Runtime::default().player_mods(&settings).unwrap();

        assert!(modifiers.walkspeed_enabled);
        assert_eq!(modifiers.walkspeed, 48.0);
        assert_eq!(modifiers.jump, PlayerJump::Power(64.0));
        assert!(modifiers.camera_fov_enabled);
        assert_eq!(modifiers.camera_fov_degrees, 82.0);

        settings.violence_district.player.jump_mode = ViolenceDistrictJumpMode::Height;
        let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
        assert_eq!(modifiers.jump, PlayerJump::Height(9.5));

        settings.violence_district.player.jump_mode = ViolenceDistrictJumpMode::Disabled;
        let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
        assert_eq!(modifiers.jump, PlayerJump::Disabled);

        settings.violence_district.player.third_person = true;
        settings.violence_district.player.no_camera_shake = true;
        let camera = camera_plan(settings.violence_district.player);
        assert_eq!(camera.min_zoom, Some(8.0));
        assert_eq!(camera.max_zoom, Some(30.0));
        assert_eq!(camera.camera_mode, Some(0));
        assert_eq!(camera.camera_offset, Some(Vec3::default()));

        settings.violence_district.player.walk_speed = false;
        settings.violence_district.player.no_slow = true;
        let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
        assert!(modifiers.walkspeed_enabled);
        assert!(modifiers.walkspeed_floor);
        settings.violence_district.player.no_slow = false;
        settings.violence_district.player.auto_sprint = true;
        let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
        assert!(!modifiers.walkspeed_enabled);

        settings.violence_district.player.no_stun = true;
        settings.violence_district.player.no_fall_damage = true;
        let modifiers = super::Runtime::default().player_mods(&settings).unwrap();
        assert!(!modifiers.clear_stun);
        assert!(!modifiers.fall_guard_enabled);
        assert!(clear_stun_allowed(true, ViolenceDistrictPlayerState::Alive));
        assert!(clear_stun_allowed(
            true,
            ViolenceDistrictPlayerState::Injured
        ));
        assert!(!clear_stun_allowed(
            true,
            ViolenceDistrictPlayerState::Downed
        ));
        assert!(!clear_stun_allowed(
            true,
            ViolenceDistrictPlayerState::Unknown
        ));
        assert!(!clear_stun_allowed(
            true,
            ViolenceDistrictPlayerState::Carried
        ));
        assert!(!clear_stun_allowed(
            true,
            ViolenceDistrictPlayerState::Hooked
        ));
        assert!(!clear_stun_allowed(
            false,
            ViolenceDistrictPlayerState::Unknown
        ));
    }

    #[test]
    fn player_esp_settings_apply_atomically() {
        let mut settings = AppSettings::default();
        assert_eq!(
            settings.violence_district.visuals.box_mode,
            ViolenceDistrictBoxMode::Full
        );
        assert!(settings.violence_district.visuals.text_outline);
        assert_eq!(settings.violence_district.visuals.skeleton_thickness, 1.5);

        settings
            .apply(crate::settings::SettingsPatch {
                violence_district: Some(ViolenceDistrictPatch {
                    visuals: Some(ViolenceDistrictVisualPatch {
                        esp: Some(true),
                        survivor_esp: Some(true),
                        survivor_avatar: Some(false),
                        survivor_display_name: Some(false),
                        killer_avatar: Some(false),
                        killer_display_name: Some(false),
                        facing_direction: Some(true),
                        box_enabled: Some(true),
                        box_mode: Some(ViolenceDistrictBoxMode::Corner),
                        player_distance: Some(true),
                        health_bar: Some(true),
                        skeleton: Some(true),
                        skeleton_thickness: Some(2.5),
                        tracer: Some(true),
                        downed_indicator: Some(true),
                        player_max_distance: Some(1_250.0),
                        survivor_color: Some("#57c786".to_string()),
                        downed_survivor_color: Some("#e5ac55".to_string()),
                        box_thickness: Some(2.0),
                        tracer_thickness: Some(2.5),
                        text_size: Some(16.0),
                        text_outline: Some(false),
                        esp_opacity: Some(80.0),
                        generators: Some(true),
                        pallets: Some(true),
                        windows: Some(true),
                        exit_gates: Some(true),
                        hooks: Some(true),
                        hatch: Some(true),
                        world_distance: Some(true),
                        generator_progress: Some(true),
                        generator_color: Some("#e5ac55".to_string()),
                        pallet_color: Some("#35d7b3".to_string()),
                        window_color: Some("#f2f2f2".to_string()),
                        exit_gate_color: Some("#478af7".to_string()),
                        hook_color: Some("#e66b61".to_string()),
                        hatch_color: Some("#a77bff".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();

        let visuals = &settings.violence_district.visuals;
        assert!(visuals.esp && visuals.survivor_esp && visuals.facing_direction);
        assert!(!visuals.survivor_avatar && !visuals.survivor_display_name);
        assert!(!visuals.killer_avatar && !visuals.killer_display_name);
        assert!(visuals.box_enabled && visuals.player_distance);
        assert_eq!(visuals.box_mode, ViolenceDistrictBoxMode::Corner);
        assert!(visuals.health_bar && visuals.skeleton && visuals.tracer);
        assert!(visuals.downed_indicator);
        assert!(super::Runtime::default().demand(&settings).full_skeleton);
        assert_eq!(visuals.skeleton_thickness, 2.5);
        assert_eq!(visuals.tracer_thickness, 2.5);
        assert_eq!(visuals.player_max_distance, 1_250.0);
        assert_eq!(visuals.survivor_color, "#57C786");
        assert_eq!(visuals.downed_survivor_color, "#E5AC55");
        assert_eq!(visuals.box_thickness, 2.0);
        assert_eq!(visuals.text_size, 16.0);
        assert!(!visuals.text_outline);
        assert_eq!(visuals.esp_opacity, 80.0);
        assert!(
            visuals.generators
                && visuals.pallets
                && visuals.windows
                && visuals.exit_gates
                && visuals.hooks
                && visuals.hatch
                && visuals.world_distance
                && visuals.generator_progress
        );
        assert_eq!(visuals.generator_color, "#E5AC55");
        assert_eq!(visuals.pallet_color, "#35D7B3");
        assert_eq!(visuals.window_color, "#F2F2F2");
        assert_eq!(visuals.exit_gate_color, "#478AF7");
        assert_eq!(visuals.hook_color, "#E66B61");
        assert_eq!(visuals.hatch_color, "#A77BFF");

        let before = visuals.clone();
        let error = settings
            .apply(crate::settings::SettingsPatch {
                violence_district: Some(ViolenceDistrictPatch {
                    visuals: Some(ViolenceDistrictVisualPatch {
                        generators: Some(false),
                        generator_color: Some("not-a-color".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap_err();
        assert!(error.contains("#RRGGBB"));
        assert_eq!(settings.violence_district.visuals, before);

        let error = settings
            .apply(crate::settings::SettingsPatch {
                violence_district: Some(ViolenceDistrictPatch {
                    visuals: Some(ViolenceDistrictVisualPatch {
                        tracer: Some(false),
                        skeleton_thickness: Some(f32::NAN),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap_err();
        assert!(error.contains("skeleton thickness"));
        assert_eq!(settings.violence_district.visuals, before);
    }

    #[test]
    fn killer_identity_defaults_keep_distance_and_preserve_an_explicit_facing_opt_out() {
        let defaults = crate::settings::ViolenceDistrictVisualSettings::default();
        assert!(
            defaults.killer_avatar
                && defaults.killer_display_name
                && defaults.player_distance
                && defaults.facing_direction
        );
        let saved: crate::settings::ViolenceDistrictVisualSettings =
            serde_json::from_str(r#"{"facing_direction":false,"survivor_avatar":false}"#).unwrap();
        assert!(saved.killer_avatar && saved.killer_display_name && saved.player_distance);
        assert!(!saved.facing_direction && !saved.survivor_avatar);
        let restored: crate::settings::ViolenceDistrictVisualSettings =
            serde_json::from_value(serde_json::to_value(&saved).unwrap()).unwrap();
        assert_eq!(restored, saved);
    }

    #[test]
    fn visual_distance_settings_roundtrip_and_reject_invalid_patches_atomically() {
        let mut settings: ViolenceDistrictSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.visuals.distance_culling, 1_500.0);
        assert!(!settings.visuals.fade_by_distance);
        settings
        .apply(
            serde_json::from_value(serde_json::json!({
                "visuals": { "distance_culling": 800.0, "fade_by_distance": true, "character_wallcheck": true, "fade_during_interactions": false }
            }))
            .unwrap(),
        )
        .unwrap();
        settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(settings.visuals.distance_culling, 800.0);
        assert!(settings.visuals.fade_by_distance);
        assert!(settings.visuals.character_wallcheck);
        assert!(!settings.visuals.fade_during_interactions);

        let before = settings.clone();
        for distance in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 99.0, 5_001.0] {
            assert!(
                settings
                    .apply(ViolenceDistrictPatch {
                        visuals: Some(ViolenceDistrictVisualPatch {
                            distance_culling: Some(distance),
                            fade_by_distance: Some(false),
                            ..Default::default()
                        }),
                        ..Default::default()
                    })
                    .is_err()
            );
            assert_eq!(settings, before);
        }
    }

    fn distance_roster(team: Option<&str>) -> PlayerRosterSnapshot {
        let mut subject = player(team);
        subject.key = PlayerKey {
            player_address: 0x7717,
            generation: 1,
        };
        subject.character_address = 0x8818;
        subject.user_id = Some(77_172);
        subject.name = "DistanceFixture".to_string();
        subject.distance = 500.0;
        subject.health = 60.0;
        subject.max_health = 100.0;
        subject.sequence = 7;
        subject.updated_at_ms = 1_000;
        subject.position = Some(Vec3::default());
        subject.parts.insert(
            "Head".to_string(),
            Vec3 {
                y: 0.5,
                ..Default::default()
            },
        );
        subject
            .parts
            .insert("HumanoidRootPart".to_string(), Vec3::default());
        subject.part_sizes.insert(
            "Head".to_string(),
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        );
        subject.part_sizes.insert(
            "HumanoidRootPart".to_string(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 1.0,
            },
        );
        subject.part_rotations.insert(
            "HumanoidRootPart".to_string(),
            Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
        );
        PlayerRosterSnapshot {
            sequence: 7,
            updated_at_ms: 1_000,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([subject]),
            ..Default::default()
        }
    }

    fn distance_view() -> (Mat4, WindowBounds) {
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.05;
        matrix.data[5] = 0.05;
        matrix.data[6] = 0.03;
        matrix.data[10] = 0.1;
        matrix.data[15] = 1.0;
        (
            matrix,
            WindowBounds {
                width: 800,
                height: 500,
                ..Default::default()
            },
        )
    }

    #[test]
    fn player_distance_fade_preserves_layout_and_fades_avatar_and_text() {
        let mut roster = distance_roster(None);
        let (matrix, bounds) = distance_view();
        let mut settings = crate::settings::ViolenceDistrictVisualSettings {
            esp: true,
            name: true,
            health_bar: true,
            player_distance: true,
            esp_opacity: 80.0,
            player_max_distance: 1_000.0,
            distance_culling: 1_000.0,
            ..Default::default()
        };
        crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
            key: 77_172,
            width: 1,
            height: 1,
            pixels: Arc::from([255, 255, 255, 255]),
        });
        let baseline = build_frame(&roster, matrix, bounds, &settings, 1_000);
        let avatar = |frame: &crate::shared::frame::RenderFrame| {
            frame
                .commands
                .iter()
                .find_map(|command| match command {
                    DrawCommand::AvatarCircle {
                        center,
                        radius,
                        alpha,
                        image: Some(image),
                        fallback_color,
                    } if image.key == 77_172 => Some((*center, *radius, *alpha, *fallback_color)),
                    _ => None,
                })
                .expect("the shared avatar command must render")
        };
        let original = avatar(&baseline);
        assert_eq!(original.2, 204);

        settings.fade_by_distance = true;
        let faded = build_frame(&roster, matrix, bounds, &settings, 1_000);
        let half = avatar(&faded);
        assert_eq!(faded.commands.len(), baseline.commands.len());
        assert_eq!((half.0, half.1), (original.0, original.1));
        assert_eq!(half.2, 102);
        assert_eq!(half.3, [245, 245, 245, 72]);
        assert!(faded.commands.iter().any(|command| matches!(
            command,
            DrawCommand::FilledRoundedRect {
                color: [8, 9, 10, 93],
                ..
            }
        )));
        assert!(faded.commands.iter().any(|command| matches!(command,
        DrawCommand::TextLine { segments, .. }
            if segments.iter().any(|segment| segment.text == "DistanceFixture" && segment.color == [245, 245, 245, 102])
    )));

        Arc::make_mut(&mut roster.players)[0].distance = 0.0;
        assert_eq!(
            avatar(&build_frame(&roster, matrix, bounds, &settings, 1_000)).2,
            204
        );
        for distance in [1_000.0, 1_001.0, -1.0, f32::NAN, f32::INFINITY] {
            Arc::make_mut(&mut roster.players)[0].distance = distance;
            assert!(
                build_frame(&roster, matrix, bounds, &settings, 1_000)
                    .commands
                    .is_empty()
            );
        }
        settings.fade_by_distance = false;
        Arc::make_mut(&mut roster.players)[0].distance = 1_000.0;
        assert_eq!(
            avatar(&build_frame(&roster, matrix, bounds, &settings, 1_000)).2,
            204
        );
        Arc::make_mut(&mut roster.players)[0].distance = 1_001.0;
        assert!(
            build_frame(&roster, matrix, bounds, &settings, 1_000)
                .commands
                .is_empty()
        );
    }

    #[test]
    fn survivor_facing_and_exact_mesh_selection_share_the_stricter_draw_limit() {
        let (matrix, bounds) = distance_view();
        for team in ["Survivors", "Killer"] {
            let mut roster = distance_roster(Some(team));
            Arc::make_mut(&mut roster.players)[0].distance = 300.0;
            for (player_max_distance, distance_culling) in [(600.0, 1_000.0), (1_000.0, 600.0)] {
                let settings = crate::settings::ViolenceDistrictVisualSettings {
                    esp: true,
                    survivor_esp: true,
                    killer_esp: true,
                    facing_direction: true,
                    health_bar: true,
                    esp_opacity: 80.0,
                    fade_by_distance: true,
                    player_max_distance,
                    distance_culling,
                    ..Default::default()
                };
                Arc::make_mut(&mut roster.players)[0].distance = 300.0;
                let frame = build_frame(&roster, matrix, bounds, &settings, 1_000);
                assert!(
                frame.commands.iter().any(|command| matches!(
                    command,
                    DrawCommand::TextLine { segments, .. } if segments.iter().any(|segment| segment.color[3] == 102)
                )),
                "{team} must fade at half of the effective limit"
            );
                assert_eq!(super::exact_scene_settings(&settings).max_distance, 600.0);
                assert_eq!(
                    super::exact_scene_players(&roster, None, &settings).len(),
                    1
                );
                Arc::make_mut(&mut roster.players)[0].distance = 600.0;
                assert!(
                    build_frame(&roster, matrix, bounds, &settings, 1_000)
                        .commands
                        .is_empty()
                );
                assert!(super::exact_scene_players(&roster, None, &settings).is_empty());
            }
        }
    }

    #[test]
    fn character_outlines_include_both_roles_and_respect_role_toggles() {
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            esp: true,
            survivor_esp: true,
            killer_esp: true,
            player_max_distance: 1_000.0,
            distance_culling: 1_000.0,
            ..Default::default()
        };
        let survivor = distance_roster(Some("Survivors"));
        let killer = distance_roster(Some("Killer"));

        assert_eq!(
            super::exact_scene_players(&survivor, None, &settings).len(),
            1
        );
        assert_eq!(
            super::exact_scene_players(&killer, None, &settings).len(),
            1
        );
        let local = killer.players[0].clone();
        assert!(super::exact_scene_players(&killer, Some(&local), &settings).is_empty());
        let mut near_camera = killer.clone();
        Arc::make_mut(&mut near_camera.players)[0].distance = 0.0;
        assert!(super::exact_scene_players(&near_camera, None, &settings).is_empty());
        assert_eq!(
            super::exact_scene_settings(&settings).not_visible_color,
            settings.killer_color
        );

        let mut survivor_only = settings.clone();
        survivor_only.killer_esp = false;
        assert!(super::exact_scene_settings(&survivor_only).enabled);
        assert!(super::exact_scene_players(&killer, None, &survivor_only).is_empty());
        assert_eq!(
            super::exact_scene_players(&survivor, None, &survivor_only).len(),
            1
        );
        survivor_only.survivor_esp = false;
        assert!(!super::exact_scene_settings(&survivor_only).enabled);
    }

    #[test]
    fn survivor_avatar_cards_do_not_depend_on_the_killer_outline() {
        let visuals = crate::settings::ViolenceDistrictVisualSettings {
            esp: true,
            survivor_esp: true,
            survivor_avatar: true,
            killer_esp: false,
            killer_avatar: false,
            ..Default::default()
        };

        assert!(super::avatar_cards_enabled(&visuals));
        assert!(super::exact_scene_settings(&visuals).enabled);
    }

    #[test]
    fn silent_target_outline_uses_the_selected_generation_when_regular_esp_is_off() {
        let visuals = crate::settings::ViolenceDistrictVisualSettings::default();
        let roster = distance_roster(Some("Killer"));
        let key = roster.players[0].key;
        assert!(super::outline_players(&roster, None, &visuals, None, None).is_empty());
        assert_eq!(
            super::outline_players(&roster, None, &visuals, Some(key), Some(600.0)).len(),
            1
        );
        assert!(
            super::outline_players(
                &roster,
                None,
                &visuals,
                Some(PlayerKey {
                    generation: key.generation + 1,
                    ..key
                }),
                Some(600.0)
            )
            .is_empty()
        );
        assert!(super::outline_players(&roster, None, &visuals, Some(key), Some(400.0)).is_empty());
        assert!(
            super::outline_players(
                &roster,
                Some(&roster.players[0]),
                &visuals,
                Some(key),
                Some(600.0)
            )
            .is_empty()
        );
        let mut settings = ViolenceDistrictSettings::default();
        settings
            .apply(
                serde_json::from_value(serde_json::json!({
                    "visuals": { "silent_target_esp": false, "silent_target_color": "#aabbcc" }
                }))
                .unwrap(),
            )
            .unwrap();
        let restored: ViolenceDistrictSettings =
            serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
        assert!(!restored.visuals.silent_target_esp);
        assert_eq!(restored.visuals.silent_target_color, "#AABBCC");
    }

    #[test]
    fn world_distance_controls_update_labels_meshes_and_cached_scenes_together() {
        let (matrix, bounds) = distance_view();
        for kind in [
            WorldEntityKind::Generator,
            WorldEntityKind::Pallet,
            WorldEntityKind::Window,
            WorldEntityKind::ExitGate,
            WorldEntityKind::Hook,
            WorldEntityKind::Hatch,
        ] {
            let mut world = generator_world(1, 1_000, 1, Some(0.63));
            let entity = &mut Arc::make_mut(&mut world.entities)[0];
            entity.kind = kind;
            entity.distance = 500.0;
            entity.pallet_state = Some(PalletState::Available);
            if kind == WorldEntityKind::Window {
                Arc::make_mut(&mut entity.geometry)[0].size.z = 0.2;
            }
            let mut settings = crate::settings::ViolenceDistrictVisualSettings {
                generators: true,
                pallets: true,
                windows: true,
                exit_gates: true,
                hooks: true,
                hatch: true,
                generator_progress: true,
                world_distance: true,
                esp_opacity: 80.0,
                distance_culling: 1_000.0,
                fade_by_distance: true,
                ..Default::default()
            };
            let mut cache = SceneCache::default();
            let scene =
                build_world_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
                    .expect("each enabled kind must retain its native mesh");
            let peak_alpha = |scene: &crate::shared::frame::WorldScene| {
                scene
                    .batches
                    .iter()
                    .flat_map(|batch| batch.instances.iter())
                    .map(|instance| instance.outline_color[3])
                    .max()
                    .unwrap()
            };
            let faded_alpha = if kind == WorldEntityKind::Generator {
                73
            } else {
                102
            };
            assert_eq!(peak_alpha(&scene), faded_alpha, "{kind:?}");
            let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);
            assert!(!commands.is_empty(), "{kind:?}");
            assert!(
                commands.iter().any(|command| match command {
                    DrawCommand::TextLine { segments, .. } =>
                        segments.iter().any(|segment| segment.color[3] == 102),
                    DrawCommand::Line { color, .. } => color[3] == 102,
                    _ => false,
                }),
                "{kind:?} labels and geometry must use the same fade"
            );
            let cached =
                build_world_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
                    .unwrap();
            assert_eq!(cached.generation, scene.generation);
            assert!(Arc::ptr_eq(&cached.batches, &scene.batches));

            settings.distance_culling = 400.0;
            assert!(build_world_commands(&world, matrix, bounds, &settings, 1_000).is_empty());
            assert!(
                build_world_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
                    .is_none()
            );
            settings.distance_culling = 1_000.0;
            settings.fade_by_distance = false;
            let restored =
                build_world_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
                    .unwrap();
            assert_ne!(restored.generation, scene.generation);
            let restored_alpha = if kind == WorldEntityKind::Generator {
                147
            } else {
                204
            };
            assert_eq!(peak_alpha(&restored), restored_alpha);
            for distance in [1_001.0, -1.0, f32::NAN, f32::INFINITY] {
                Arc::make_mut(&mut world.entities)[0].distance = distance;
                assert!(build_world_commands(&world, matrix, bounds, &settings, 1_000).is_empty());
                assert!(
                    build_world_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
                        .is_none()
                );
            }
        }
    }

    #[test]
    fn generator_action_range_does_not_depend_on_visual_visibility() {
        let (matrix, bounds) = distance_view();
        let mut world = generator_world(1, 1_000, 1, Some(0.63));
        Arc::make_mut(&mut world.entities)[0].distance = 500.0;
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            distance_culling: 100.0,
            ..Default::default()
        };
        assert!(build_world_commands(&world, matrix, bounds, &settings, 1_000).is_empty());
        assert_eq!(world.entities.len(), 1);
        let mut local = PlayerSnapshot {
            position: Some(Vec3 {
                x: -500.0,
                y: 0.0,
                z: 0.0,
            }),
            updated_at_ms: 1_000,
            ..Default::default()
        };
        assert!(!super::generator_in_range(
            Some(&world),
            600.0,
            Some(&local),
            1_000
        ));

        Arc::make_mut(&mut world.entities)[0].distance = 40.0;
        local.position = Some(Vec3 {
            x: -40.0,
            y: 0.0,
            z: 0.0,
        });
        for generators in [true, false] {
            let settings = crate::settings::ViolenceDistrictVisualSettings {
                generators,
                ..settings.clone()
            };
            assert_eq!(
                build_world_commands(&world, matrix, bounds, &settings, 1_000).is_empty(),
                !generators
            );
            assert!(super::generator_in_range(
                Some(&world),
                45.0,
                Some(&local),
                1_000
            ));
            assert!(!super::generator_in_range(
                Some(&world),
                35.0,
                Some(&local),
                1_000
            ));
        }
    }

    #[test]
    fn player_esp_builds_role_filtered_commands_from_one_fresh_roster() {
        let mut survivor = player(Some("Survivors"));
        survivor.key.player_address = 1;
        survivor.key.generation = 1;
        survivor.character_address = 11;
        survivor.user_id = Some(42);
        survivor.name = "Ada".to_string();
        (survivor.distance, survivor.health, survivor.max_health) = (24.0, 60.0, 100.0);
        survivor.sequence = 7;
        survivor.updated_at_ms = 1_000;
        survivor.state_updated_at_ms = 1_000;
        survivor.parts.insert(
            "Head".to_string(),
            Vec3 {
                x: -0.5,
                y: 0.5,
                z: 0.0,
            },
        );
        survivor.parts.extend([
            ("HumanoidRootPart".to_string(), Vec3::default()),
            ("Torso".to_string(), Vec3::default()),
            ("Left Arm".to_string(), Vec3::default()),
            ("Right Arm".to_string(), Vec3::default()),
            ("Left Leg".to_string(), Vec3::default()),
            ("Right Leg".to_string(), Vec3::default()),
        ]);
        survivor.part_sizes.insert(
            "Head".to_string(),
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        );
        survivor.part_sizes.insert(
            "HumanoidRootPart".to_string(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 1.0,
            },
        );
        let mut killer = survivor.clone();
        killer.key.player_address = 2;
        killer.character_address = 22;
        killer.user_id = Some(43);
        killer.name = "Kane".to_string();
        killer.team_name = Some("Killer".to_string());
        killer.distance = 30.0;
        killer.parts.get_mut("Head").unwrap().x = 0.5;
        let roster = PlayerRosterSnapshot {
            sequence: 7,
            updated_at_ms: 1_000,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([survivor, killer]),
            ..Default::default()
        };
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.2;
        matrix.data[5] = 0.1;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let mut settings = crate::settings::ViolenceDistrictVisualSettings {
            esp: true,
            survivor_esp: true,
            killer_esp: true,
            box_enabled: true,
            box_mode: ViolenceDistrictBoxMode::Corner,
            name: true,
            player_distance: true,
            role: true,
            health_bar: true,
            skeleton: true,
            skeleton_thickness: 2.5,
            box_thickness: 2.0,
            text_size: 16.0,
            esp_opacity: 80.0,
            ..Default::default()
        };
        crate::shared::avatar_cache::insert_test(crate::shared::frame::AvatarImage {
            key: 42,
            width: 1,
            height: 1,
            pixels: Arc::from([255, 255, 255, 255]),
        });

        let frame = build_frame(&roster, matrix, bounds, &settings, 1_000);
        assert!(
            !frame
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::Rect { .. }))
        );
        let corner_lines = frame
            .commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Line {
                    color, thickness, ..
                } if *thickness == 2.0 => Some(*color),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(corner_lines.len(), 16);
        assert_eq!(
            corner_lines
                .iter()
                .filter(|color| **color == [85, 230, 234, 204])
                .count(),
            8
        );
        assert_eq!(
            corner_lines
                .iter()
                .filter(|color| **color == [230, 107, 97, 204])
                .count(),
            8
        );
        assert_eq!(
            frame
                .commands
                .iter()
                .filter(|command| matches!(
                    command,
                    DrawCommand::Line {
                        color: [7, 13, 16, 152],
                        ..
                    }
                ))
                .count(),
            28
        );
        assert_eq!(
            frame
                .commands
                .iter()
                .filter(|command| matches!(
                    command,
                    DrawCommand::Line {
                        color: [85, 230, 234, 204],
                        ..
                    }
                ))
                .count(),
            13
        );
        assert!(frame.commands.iter().any(|command| matches!(
        command,
        DrawCommand::TextLine { segments, font: TextFont::InterMedium, centered: true, outline: true, .. }
            if segments.len() == 1 && segments[0].text == "7m"
    )));

        let mut downed_roster = roster.clone();
        Arc::make_mut(&mut downed_roster.players)
            .first_mut()
            .expect("survivor snapshot")
            .life_state = PlayerLifeState::Downed;
        settings.downed_indicator = true;
        settings.downed_survivor_color = "#E5AC55".to_string();
        let downed_frame = build_frame(&downed_roster, matrix, bounds, &settings, 1_000);
        assert!(downed_frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::Line { color, .. } if *color == [229, 172, 85, 204]
        )));
        settings.downed_indicator = false;

        assert!(frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::AvatarCircle {
                image: Some(image),
                ..
            } if image.key == 42
        )));
        for visible in ["Ada", "Survivor", "Kane", "Killer"] {
            assert!(frame.commands.iter().any(|command| matches!(
                command,
                DrawCommand::TextLine { segments, .. }
                    if segments.iter().any(|segment| segment.text == visible)
            )));
        }

        settings.killer_esp = false;
        settings.box_mode = ViolenceDistrictBoxMode::Full;
        settings.tracer = true;
        settings.text_outline = false;
        let frame = build_frame(&roster, matrix, bounds, &settings, 1_000);
        assert!(frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::Line { color, thickness, .. }
                if (*color, *thickness) == ([85, 230, 234, 204], 2.5)
        )));
        assert!(frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::Line { start, end, color, thickness }
                if *start == Vec2 { x: 400.0, y: 500.0 }
                    && *end == Vec2 { x: 400.0, y: 275.0 }
                    && (*color, *thickness) == ([85, 230, 234, 204], 1.5)
        )));
        assert!(
            !frame
                .commands
                .iter()
                .any(|command| matches!(command, DrawCommand::TextLine { outline: true, .. }))
        );

        let mut incomplete = roster.clone();
        Arc::make_mut(&mut incomplete.players)
            .first_mut()
            .expect("survivor snapshot")
            .parts
            .remove("Left Arm");
        let frame = build_frame(&incomplete, matrix, bounds, &settings, 1_000);
        assert!(!frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::Line { thickness, .. } if *thickness == settings.skeleton_thickness
        )));

        let mut unreadable = roster.clone();
        let survivor = Arc::make_mut(&mut unreadable.players)
            .first_mut()
            .expect("survivor snapshot");
        survivor.health = f32::NAN;
        survivor.max_health = f32::NAN;
        let frame = build_frame(&unreadable, matrix, bounds, &settings, 1_000);
        assert!(!frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::FilledRoundedRect {
                color: [53, 215, 179, 204],
                ..
            }
        )));
    }

    #[test]
    fn facing_direction_is_dashed_killer_only_and_fails_closed_without_rotation() {
        fn line_width(commands: &[DrawCommand]) -> f32 {
            let mut minimum = f32::INFINITY;
            let mut maximum = f32::NEG_INFINITY;

            for command in commands {
                if let DrawCommand::Line { start, end, .. } = command {
                    minimum = minimum.min(start.x).min(end.x);
                    maximum = maximum.max(start.x).max(end.x);
                }
            }

            maximum - minimum
        }

        let mut subject = player(Some("Survivors"));
        subject.key.player_address = 1;
        subject.character_address = 11;
        subject.distance = 20.0;
        subject.sequence = 7;
        subject.updated_at_ms = 1_000;
        subject.position = Some(Vec3::default());
        subject
            .parts
            .insert("HumanoidRootPart".to_string(), Vec3::default());
        subject.part_sizes.insert(
            "HumanoidRootPart".to_string(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 1.0,
            },
        );
        subject.part_rotations.insert(
            "HumanoidRootPart".to_string(),
            Mat3 {
                data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
        );
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.05;
        matrix.data[6] = 0.05;
        matrix.data[15] = 1.0;
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            esp: true,
            facing_direction: true,
            health_bar: false,
            name: false,
            survivor_avatar: false,
            survivor_display_name: false,
            killer_avatar: false,
            killer_display_name: false,
            player_distance: false,
            ..Default::default()
        };
        let roster = |player: PlayerSnapshot| PlayerRosterSnapshot {
            sequence: 7,
            updated_at_ms: 1_000,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([player]),
            ..Default::default()
        };

        assert!(
            build_frame(&roster(subject.clone()), matrix, bounds, &settings, 1_000)
                .commands
                .is_empty()
        );

        subject.team_name = Some("Killer".to_string());
        let frame = build_frame(&roster(subject.clone()), matrix, bounds, &settings, 1_000);
        assert!(frame.commands.len() > 12);
        assert!(frame.commands.iter().all(|command| matches!(
            command,
            DrawCommand::Line {
                color: [225, 230, 233, 155],
                thickness: 1.0,
                ..
            }
        )));
        let disabled = crate::settings::ViolenceDistrictVisualSettings {
            facing_direction: false,
            ..settings.clone()
        };
        assert!(
            build_frame(&roster(subject.clone()), matrix, bounds, &disabled, 1_000)
                .commands
                .is_empty()
        );
        let mut perspective = matrix;

        perspective.data[14] = 0.04;
        let perspective_frame = build_frame(
            &roster(subject.clone()),
            perspective,
            bounds,
            &settings,
            1_000,
        );
        assert!(
            (line_width(&frame.commands) - line_width(&perspective_frame.commands)).abs() > 0.5
        );

        subject.part_rotations.clear();
        assert!(
            build_frame(&roster(subject), matrix, bounds, &settings, 1_000)
                .commands
                .is_empty()
        );
    }

    #[test]
    fn player_esp_stale_roster_emits_no_commands() {
        let roster = PlayerRosterSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            status: PlayerRosterStatus::Ready,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            esp: true,
            survivor_esp: true,
            ..Default::default()
        };
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };

        let frame = build_frame(&roster, Mat4::default(), bounds, &settings, 2_001);

        assert_eq!((frame.width, frame.height), (800, 500));
        assert!(frame.commands.is_empty());
    }

    #[test]
    fn player_esp_keeps_players_visible_while_role_is_unavailable() {
        let mut unknown = player(None);
        unknown.key.player_address = 1;
        unknown.character_address = 11;
        unknown.name = "WaitingForTeam".to_string();
        unknown.distance = 24.0;
        unknown.health = 100.0;
        unknown.max_health = 100.0;
        unknown.sequence = 7;
        unknown.updated_at_ms = 1_000;
        unknown.parts.insert(
            "Head".to_string(),
            Vec3 {
                y: 0.5,
                ..Default::default()
            },
        );
        unknown
            .parts
            .insert("HumanoidRootPart".to_string(), Vec3::default());
        unknown.part_sizes.insert(
            "Head".to_string(),
            Vec3 {
                x: 1.0,
                y: 1.0,
                z: 1.0,
            },
        );
        unknown.part_sizes.insert(
            "HumanoidRootPart".to_string(),
            Vec3 {
                x: 2.0,
                y: 2.0,
                z: 1.0,
            },
        );
        let roster = PlayerRosterSnapshot {
            sequence: 7,
            updated_at_ms: 1_000,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([unknown]),
            ..Default::default()
        };
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.2;
        matrix.data[5] = 0.1;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            esp: true,
            survivor_esp: true,
            name: true,
            ..Default::default()
        };

        let frame = build_frame(
            &roster,
            matrix,
            WindowBounds {
                width: 800,
                height: 500,
                ..Default::default()
            },
            &settings,
            1_000,
        );

        assert!(frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, .. } if segments[0].text == "WaitingForTeam"
        )));
    }

    #[test]
    fn world_overlay_emits_only_enabled_fresh_canonical_entities() {
        let world = WorldSnapshot {
            sequence: 4,
            updated_at_ms: 1_000,
            entities: Arc::from([
                WorldEntitySnapshot {
                    key: WorldEntityKey {
                        address: 0x1000,
                        generation: 2,
                    },
                    kind: WorldEntityKind::Generator,
                    name: "Generator".to_string(),
                    position: Vec3::default(),
                    distance: 24.0,
                    geometry: world_geometry(Vec3::default()),
                    occlusion_parts: Arc::from([]),
                    generator_activity: Default::default(),
                    generator_progress: Some(0.25),
                    pallet_state: None,
                },
                WorldEntitySnapshot {
                    key: WorldEntityKey {
                        address: 0x2000,
                        generation: 2,
                    },
                    kind: WorldEntityKind::Pallet,
                    name: "Pallet".to_string(),
                    position: Vec3 {
                        x: 3.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    distance: 12.0,
                    geometry: world_geometry(Vec3 {
                        x: 3.0,
                        y: 0.0,
                        z: 0.0,
                    }),
                    occlusion_parts: Arc::from([]),
                    generator_activity: Default::default(),
                    generator_progress: None,
                    pallet_state: Some(PalletState::Available),
                },
            ]),
        };
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.2;
        matrix.data[5] = 0.2;
        matrix.data[15] = 1.0;
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            pallets: true,
            world_distance: true,
            generator_progress: true,
            text_size: 16.0,
            text_outline: false,
            esp_opacity: 80.0,
            ..Default::default()
        };

        let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);
        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, size, outline, .. }
                if segments[0].text == "Generator"
                    && segments[0].color == [71, 138, 247, 204]
                    && *size == 14.0
                    && !*outline
        )));
        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, size, outline, .. }
                if segments[0].text == "25%"
                    && segments[0].color == [71, 138, 247, 204]
                    && (*size - 18.2).abs() < 0.01
                    && !*outline
        )));
        assert!(!commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, .. } if segments[0].text.contains("studs")
        )));
        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, DrawCommand::Circle { .. }))
        );
        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, font: TextFont::InterMedium, .. }
                if segments[0].text == "3m" && segments[0].color == [87, 199, 134, 204]
        )));
        assert!(!build_world_commands(&world, matrix, bounds, &settings, 2_000).is_empty());
        assert!(build_world_commands(&world, matrix, bounds, &settings, 2_001).is_empty());
        assert!(build_world_commands(&world, matrix, bounds, &settings, 31_001).is_empty());
    }

    #[test]
    fn generator_overlay_anchors_a_scaled_progress_rail_to_the_model_right() {
        let world = generator_world(1, 1_000, 1, Some(0.63));
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.03;
        matrix.data[5] = 0.03;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            generator_progress: true,
            text_size: 16.0,
            text_outline: false,
            ..Default::default()
        };

        let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);
        let title = commands.iter().find_map(|command| match command {
            DrawCommand::TextLine {
                position,
                segments,
                font,
                ..
            } if segments[0].text == "Generator" => Some((*position, *font)),
            _ => None,
        });
        let percentage = commands.iter().find_map(|command| match command {
            DrawCommand::TextLine {
                position,
                segments,
                font,
                ..
            } if segments[0].text == "63%" => Some((*position, *font)),
            _ => None,
        });
        let (title, title_font) = title.expect("generator title must render");
        let (percentage, percentage_font) = percentage.expect("generator percentage must render");
        assert_eq!(title_font, TextFont::InterMedium);
        assert_eq!(percentage_font, TextFont::InterMedium);
        assert!(percentage.x > title.x);
        assert!(percentage.y > title.y);
        let rail = commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Rect {
                    min,
                    max,
                    thickness,
                    ..
                } => Some((*min, *max, *thickness)),
                _ => None,
            })
            .expect("generator progress rail must render");
        assert!(rail.0.x > title.x);
        assert!((8.0..=96.0).contains(&(rail.1.y - rail.0.y)));
        assert_eq!(rail.2, 1.0);
        assert!(commands.iter().any(|command| matches!(command,
            DrawCommand::FilledRoundedRect { min, max, .. } if min.y < max.y
        )));
        let chevron = commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Line {
                    start,
                    end,
                    thickness,
                    ..
                } => Some((*start, *end, *thickness)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(chevron.len(), 2);
        assert_eq!(chevron[0].0.x, title.x - 5.0);
        assert_eq!(chevron[1].1.x, title.x + 5.0);
        assert!(chevron[0].0.y > title.y);
        assert_eq!(chevron[0].2, 1.5);

        let mut no_progress = settings.clone();
        no_progress.generator_progress = false;
        let hidden_progress = build_world_commands(&world, matrix, bounds, &no_progress, 1_000);
        assert_eq!(hidden_progress.len(), 3);
        assert!(!hidden_progress.iter().any(|command| matches!(command,
            DrawCommand::TextLine { segments, .. } if segments[0].text.contains('%')
        )));

        let mut close_matrix = matrix;
        close_matrix.data[0] = 0.09;
        close_matrix.data[5] = 0.09;
        let close_commands = build_world_commands(&world, close_matrix, bounds, &settings, 1_000);
        let close_percentage = close_commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::TextLine {
                    position,
                    segments,
                    size,
                    ..
                } if segments[0].text == "63%" => Some((*position, *size)),
                _ => None,
            })
            .expect("close generator percentage must render");
        let close_rail_height = close_commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::Rect { min, max, .. } => Some(max.y - min.y),
                _ => None,
            })
            .expect("close generator progress rail must render");

        assert!(close_percentage.0.x > percentage.x);
        assert!((close_percentage.1 - 18.2).abs() < 0.01);
        assert!(close_rail_height > rail.1.y - rail.0.y);
    }

    #[test]
    fn generator_label_never_invents_progress() {
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let mut matrix = Mat4::default();
        matrix.data[0] = 0.03;
        matrix.data[5] = 0.03;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            generator_progress: true,
            ..Default::default()
        };
        for (progress, expected) in [
            (None, None),
            (Some(f32::NAN), None),
            (Some(f32::INFINITY), None),
            (Some(-0.1), None),
            (Some(1.1), None),
            (Some(0.0), Some("0%")),
            (Some(1.0), Some("100%")),
        ] {
            let world = generator_world(1, 1_000, 1, progress);
            let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);
            let percentage = commands.iter().find_map(|command| match command {
                DrawCommand::TextLine { segments, .. } if segments[0].text.contains('%') => {
                    Some(segments[0].text.as_str())
                }
                _ => None,
            });
            assert_eq!(percentage, expected);
        }
    }

    #[test]
    fn generator_scene_keeps_the_exact_mesh_with_a_muted_rim_and_faint_occluded_fill() {
        let world = generator_world(1, 1_000, 1, Some(0.63));
        let mut matrix = Mat4::default();

        matrix.data[0] = 0.03;
        matrix.data[5] = 0.03;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            character_wallcheck: true,
            generators: true,
            generator_progress: false,
            esp_opacity: 100.0,
            ..Default::default()
        };
        let scene = build_world_scene(
            &mut SceneCache::default(),
            &world,
            matrix,
            Arc::from([]),
            &settings,
            1_000,
        )
        .expect("generator world scene must render");
        let instance = scene
            .batches
            .iter()
            .flat_map(|batch| batch.instances.iter())
            .next()
            .expect("generator mesh instance must exist");

        assert_eq!(instance.outline_color, [91, 112, 147, 184]);
        assert_eq!(instance.fill_color, [91, 112, 147, 20]);
        let mesh = world.entities[0].geometry[0].mesh.as_ref().unwrap();
        assert!(Arc::ptr_eq(
            &scene.batches[0].vertices,
            &mesh.render_vertices
        ));
        assert!(Arc::ptr_eq(&scene.batches[0].indices, &mesh.render_indices));
    }

    #[test]
    fn pallet_overlay_uses_live_state_color_and_outline_shape() {
        let mut matrix = Mat4::default();

        matrix.data[0] = 1.0;
        matrix.data[5] = 1.0;
        matrix.data[15] = 1.0;
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            pallets: true,
            world_distance: true,
            text_size: 16.0,
            text_outline: false,
            esp_opacity: 100.0,
            ..Default::default()
        };
        let pallet = |address, state, distance| {
            let x = match state {
                PalletState::Available => -0.4,
                PalletState::Dropped | PalletState::Destroyed => 0.4,
            };
            WorldEntitySnapshot {
                key: WorldEntityKey {
                    address,
                    generation: 1,
                },
                kind: WorldEntityKind::Pallet,
                name: "Pallet".to_string(),
                position: Vec3 { x, y: 0.0, z: 0.0 },
                distance,
                geometry: world_geometry(Vec3 { x, y: 0.0, z: 0.0 }),
                occlusion_parts: Arc::from([]),
                generator_activity: Default::default(),
                generator_progress: None,
                pallet_state: Some(state),
            }
        };
        let world = WorldSnapshot {
            sequence: 5,
            updated_at_ms: 1_000,
            entities: Arc::from([
                pallet(0x3000, PalletState::Available, 64.0),
                pallet(0x4000, PalletState::Dropped, 80.0),
            ]),
        };

        let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);

        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, .. }
                if segments[0].text == "18m" && segments[0].color == [87, 199, 134, 255]
        )));
        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, .. }
                if segments[0].text == "22m" && segments[0].color == [230, 107, 97, 255]
        )));
        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, DrawCommand::Circle { .. }))
        );
    }

    #[test]
    fn hook_overlay_matches_the_reference_outline_marker() {
        let mut matrix = Mat4::default();

        matrix.data[0] = 1.0;
        matrix.data[5] = 1.0;
        matrix.data[15] = 1.0;
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            character_wallcheck: true,
            hooks: true,
            world_distance: true,
            text_size: 14.0,
            text_outline: false,
            ..Default::default()
        };
        let world = WorldSnapshot {
            sequence: 6,
            updated_at_ms: 1_000,
            entities: Arc::from([WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x5000,
                    generation: 1,
                },
                kind: WorldEntityKind::Hook,
                name: "Hook".to_string(),
                position: Vec3::default(),
                distance: 107.0,
                geometry: world_geometry(Vec3::default()),
                occlusion_parts: Arc::from([]),
                generator_activity: Default::default(),
                generator_progress: None,
                pallet_state: None,
            }]),
        };

        let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);

        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::Circle { color, thickness, .. }
                if *color == [152, 103, 232, 255] && (*thickness - 1.7).abs() < 0.01
        )));
        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::FilledMesh { color, .. } if *color == [245, 245, 248, 255]
        )));
        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::Polygon { color, filled: true, .. } if *color == [152, 103, 232, 255]
        )));
        assert!(commands.iter().any(|command| matches!(
            command,
            DrawCommand::TextLine { segments, font: TextFont::InterMedium, .. }
                if segments[0].text == "30m" && segments[0].color == [218, 218, 224, 255]
        )));

        let mut cache = SceneCache::default();
        let scene = build_world_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
            .expect("hook mesh scene must render");
        let instance = &scene.batches[0].instances[0];

        assert_eq!(instance.outline_color, [152, 103, 232, 255]);
        assert_eq!(instance.fill_color[3], 31);
    }

    #[test]
    fn world_object_outlines_follow_camera_perspective_instead_of_fixed_screen_icons() {
        fn mesh_width(scene: &crate::shared::frame::WorldScene, bounds: WindowBounds) -> f32 {
            let mut minimum = f32::INFINITY;
            let mut maximum = f32::NEG_INFINITY;

            for batch in scene.batches.iter() {
                for instance in batch.instances.iter() {
                    let model = instance.model.data;
                    for vertex in batch.vertices.iter() {
                        let [x, y, z] = vertex.position;
                        let world = Vec3 {
                            x: model[0] * x + model[1] * y + model[2] * z + model[3],
                            y: model[4] * x + model[5] * y + model[6] * z + model[7],
                            z: model[8] * x + model[9] * y + model[10] * z + model[11],
                        };
                        let point = crate::shared::shared_math::world_to_screen(
                            world,
                            scene.view_projection,
                            bounds.width as f32,
                            bounds.height as f32,
                        )
                        .expect("fixture vertex must remain in front of the camera");
                        minimum = minimum.min(point.x);
                        maximum = maximum.max(point.x);
                    }
                }
            }

            maximum - minimum
        }

        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            pallets: true,
            world_distance: false,
            generator_progress: false,
            ..Default::default()
        };
        let entity = |kind, pallet_state| WorldEntitySnapshot {
            key: WorldEntityKey {
                address: 0x5000,
                generation: 1,
            },
            kind,
            name: "WorldObject".to_string(),
            position: Vec3::default(),
            distance: 20.0,
            geometry: world_geometry(Vec3::default()),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: None,
            pallet_state,
        };
        let mut flat = Mat4::default();

        flat.data[0] = 0.03;
        flat.data[5] = 0.03;
        flat.data[10] = 1.0;
        flat.data[15] = 1.0;
        let mut perspective = flat;

        perspective.data[14] = 0.04;

        for object in [
            entity(WorldEntityKind::Generator, None),
            entity(WorldEntityKind::Pallet, Some(PalletState::Available)),
        ] {
            let world = WorldSnapshot {
                sequence: 1,
                updated_at_ms: 1_000,
                entities: Arc::from([object]),
            };
            let mut cache = SceneCache::default();
            let flat_scene =
                build_world_scene(&mut cache, &world, flat, Arc::from([]), &settings, 1_000)
                    .unwrap();
            let perspective_scene = build_world_scene(
                &mut cache,
                &world,
                perspective,
                Arc::from([]),
                &settings,
                1_000,
            )
            .unwrap();

            assert_eq!(flat_scene.view_projection.data, flat.data);
            assert_eq!(perspective_scene.view_projection.data, perspective.data);
            assert!(Arc::ptr_eq(&flat_scene.batches, &perspective_scene.batches));
            assert!((mesh_width(&flat_scene, bounds) - 48.0).abs() < 0.001);
            assert!((mesh_width(&perspective_scene, bounds) - 48.0 / 0.92).abs() < 0.001);
            for matrix in [flat, perspective] {
                assert!(
                    !build_world_commands(&world, matrix, bounds, &settings, 1_000)
                        .iter()
                        .any(|command| matches!(
                            command,
                            DrawCommand::Circle { .. } | DrawCommand::FilledMesh { .. }
                        ))
                );
            }
        }
    }

    #[test]
    fn window_esp_uses_a_glowing_hollow_frame_and_center_arrow() {
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            character_wallcheck: true,
            windows: true,
            world_distance: true,
            window_color: "#55AEDD".to_string(),
            ..Default::default()
        };
        let world = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x5000,
                    generation: 1,
                },
                kind: WorldEntityKind::Window,
                name: "Window".to_string(),
                position: Vec3::default(),
                distance: 50.0,
                geometry: Arc::from([WorldPartGeometry {
                    address: 0x5100,
                    position: Vec3::default(),
                    rotation: Mat3 {
                        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    },
                    size: Vec3 {
                        x: 6.0,
                        y: 6.0,
                        z: 0.2,
                    },
                    authored_scale: None,
                    mesh_id: None,
                    mesh: None,
                }]),
                occlusion_parts: Arc::from([0x5100]),
                generator_activity: Default::default(),
                generator_progress: None,
                pallet_state: None,
            }]),
        };
        let mut matrix = Mat4::default();

        matrix.data[0] = 0.1;
        matrix.data[5] = 0.1;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);
        let arrow_lines = commands
            .iter()
            .filter(|command| matches!(command, DrawCommand::Line { .. }))
            .count();
        let core_lines = commands
        .iter()
        .filter(|command| matches!(command, DrawCommand::Line { color, .. } if *color == [85, 174, 221, 255]))
        .count();

        assert_eq!(
            arrow_lines, 9,
            "the arrow must use three glow layers with three strokes each"
        );
        assert_eq!(core_lines, 3);
        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, DrawCommand::Rect { .. }))
        );
        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, DrawCommand::TextLine { .. }))
        );

        let mut cache = SceneCache::default();

        let scene = build_world_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000)
            .expect("the window must be rendered by the world-space 3d scene");

        assert_eq!(scene.batches.len(), 1);
        assert_eq!(scene.batches[0].instances.len(), 3);
        assert!(
            scene.batches[0]
                .instances
                .iter()
                .filter(|instance| instance.fill_color[3] != 0)
                .count()
                == 1
        );
        assert!(
            scene.batches[0].instances[0].outline_color[3]
                < scene.batches[0].instances[1].outline_color[3]
        );
        assert!(
            scene.batches[0].instances[1].outline_color[3]
                < scene.batches[0].instances[2].outline_color[3]
        );
        let vertices = &scene.batches[0].vertices;
        let outer = vertices
            .iter()
            .map(|vertex| vertex.position[0].abs())
            .fold(0.0_f32, f32::max);
        let inner = vertices
            .iter()
            .map(|vertex| vertex.position[0].abs())
            .filter(|value| *value < outer)
            .fold(0.0_f32, f32::max);
        let rail_ratio = (outer - inner) / (outer * 2.0);

        assert!(
            rail_ratio <= 0.04,
            "the window frame rail must stay thin, got {:.1}% per side",
            rail_ratio * 100.0
        );
    }

    #[test]
    fn world_object_outline_uses_mesh_topology_instead_of_a_twelve_edge_box() {
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            world_distance: false,
            generator_progress: false,
            ..Default::default()
        };
        let world = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x5000,
                    generation: 1,
                },
                kind: WorldEntityKind::Generator,
                name: "Generator".to_string(),
                position: Vec3::default(),
                distance: 20.0,
                geometry: detailed_world_geometry(Vec3::default()),
                occlusion_parts: Arc::from([]),
                generator_activity: Default::default(),
                generator_progress: Some(0.63),
                pallet_state: None,
            }]),
        };
        let mut matrix = Mat4::default();

        matrix.data[0] = 0.03;
        matrix.data[5] = 0.03;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;

        let simple_world = WorldSnapshot {
            entities: Arc::from([WorldEntitySnapshot {
                geometry: world_geometry(Vec3::default()),
                ..world.entities[0].clone()
            }]),
            ..world.clone()
        };
        let simple_scene = build_world_scene(
            &mut SceneCache::default(),
            &simple_world,
            matrix,
            Arc::from([]),
            &settings,
            1_000,
        )
        .expect("the simple object must publish a native mesh");
        let scene = build_world_scene(
            &mut SceneCache::default(),
            &world,
            matrix,
            Arc::from([]),
            &settings,
            1_000,
        )
        .expect("the detailed object must publish a native mesh");

        assert_eq!(simple_scene.batches.len(), 1);
        assert_eq!(simple_scene.batches[0].vertices.len(), 8);
        assert_eq!(simple_scene.batches[0].indices.len(), 36);
        assert_eq!(scene.batches.len(), 1);
        let batch = &scene.batches[0];

        assert_eq!(batch.instances.len(), 1);
        assert_eq!(batch.vertices.len(), 9);
        assert_eq!(batch.indices.len(), 48);
        assert_eq!(batch.vertices[8].position, [0.0, 1.6, 0.0]);
        assert_eq!(&batch.indices[36..], &[0, 1, 8, 1, 5, 8, 5, 4, 8, 4, 0, 8]);
    }

    #[test]
    fn world_object_outline_skips_subpixel_mesh_edges() {
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            world_distance: false,
            generator_progress: false,
            ..Default::default()
        };
        let mut geometry = world_geometry(Vec3::default()).to_vec();
        let part = &mut geometry[0];
        let mesh = Arc::make_mut(part.mesh.as_mut().unwrap());
        let mut vertices = mesh.vertices.to_vec();
        let mut edges = mesh.edges.to_vec();
        let micro_vertex = vertices.len() as u32;

        vertices.push(Vec3 {
            x: -0.999,
            y: -1.0,
            z: -1.0,
        });
        edges.push(WorldMeshEdge {
            vertices: [0, micro_vertex],
            faces: [0, 0],
            face_count: 1,
            crease: true,
        });
        mesh.vertices = Arc::from(vertices);
        mesh.edges = Arc::from(edges);
        let world = |geometry| WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x5000,
                    generation: 1,
                },
                kind: WorldEntityKind::Generator,
                name: "Generator".to_string(),
                position: Vec3::default(),
                distance: 20.0,
                geometry,
                occlusion_parts: Arc::from([]),
                generator_activity: Default::default(),
                generator_progress: Some(0.63),
                pallet_state: None,
            }]),
        };
        let mut matrix = Mat4::default();

        matrix.data[0] = 0.03;
        matrix.data[5] = 0.03;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let line_count = |world: &WorldSnapshot| {
            build_world_commands(world, matrix, bounds, &settings, 1_000)
                .iter()
                .filter(|command| matches!(command, DrawCommand::Line { .. }))
                .count()
        };
        let base = world(world_geometry(Vec3::default()));
        let with_micro_edge = world(Arc::from(geometry));

        assert_eq!(line_count(&base), line_count(&with_micro_edge));
    }

    #[test]
    fn generator_outline_ignores_internal_crease_edges() {
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            generator_progress: false,
            ..Default::default()
        };
        let mut geometry = world_geometry(Vec3::default()).to_vec();
        let mesh = Arc::make_mut(geometry[0].mesh.as_mut().unwrap());
        let mut edges = mesh.edges.to_vec();

        edges.push(WorldMeshEdge {
            vertices: [0, 2],
            faces: [0, 1],
            face_count: 2,
            crease: true,
        });
        mesh.edges = Arc::from(edges);
        let world = |geometry| WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x5000,
                    generation: 1,
                },
                kind: WorldEntityKind::Generator,
                name: "Generator".to_string(),
                position: Vec3::default(),
                distance: 20.0,
                geometry,
                occlusion_parts: Arc::from([]),
                generator_activity: Default::default(),
                generator_progress: None,
                pallet_state: None,
            }]),
        };
        let mut matrix = Mat4::default();

        matrix.data[0] = 0.03;
        matrix.data[5] = 0.03;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let line_count = |world: &WorldSnapshot| {
            build_world_commands(world, matrix, bounds, &settings, 1_000)
                .iter()
                .filter(|command| matches!(command, DrawCommand::Line { .. }))
                .count()
        };
        let base = world(world_geometry(Vec3::default()));
        let with_internal_edge = world(Arc::from(geometry));

        assert_eq!(line_count(&base), line_count(&with_internal_edge));
    }

    #[test]
    fn generator_overlapping_parts_share_one_native_silhouette_scene() {
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            generators: true,
            generator_progress: false,
            esp_opacity: 100.0,
            ..Default::default()
        };
        let mut parts = world_geometry(Vec3::default()).to_vec();
        let mut overlapping = parts[0].clone();

        overlapping.address = 0x2100;
        overlapping.position.x = 2.0;
        parts.push(overlapping);
        let world = WorldSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            entities: Arc::from([WorldEntitySnapshot {
                key: WorldEntityKey {
                    address: 0x5000,
                    generation: 1,
                },
                kind: WorldEntityKind::Generator,
                name: "Generator".to_string(),
                position: Vec3::default(),
                distance: 20.0,
                geometry: Arc::from(parts),
                occlusion_parts: Arc::from([]),
                generator_activity: Default::default(),
                generator_progress: None,
                pallet_state: None,
            }]),
        };
        let mut matrix = Mat4::default();

        matrix.data[0] = 0.03;
        matrix.data[5] = 0.03;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let mut cache = SceneCache::default();
        let scene =
            build_world_scene(&mut cache, &world, matrix, Arc::from([]), &settings, 1_000).unwrap();
        assert_eq!(scene.batches.len(), 1);
        let batch = &scene.batches[0];
        let mesh = world.entities[0].geometry[0].mesh.as_ref().unwrap();
        assert!(Arc::ptr_eq(&batch.vertices, &mesh.render_vertices));
        assert!(Arc::ptr_eq(&batch.indices, &mesh.render_indices));
        assert_eq!(batch.instances.len(), 2);
        assert_eq!(batch.instances[0].model.data[3], 0.0);
        assert_eq!(batch.instances[1].model.data[3], 2.0);
        assert_eq!(
            batch.instances[0].outline_color,
            batch.instances[1].outline_color
        );
    }

    #[test]
    fn generator_fill_and_outline_share_exact_mesh_and_world_depth() {
        let world = generator_world(1, 1_000, 1, None);
        let bounds = WindowBounds {
            width: 800,
            height: 500,
            ..Default::default()
        };
        let settings = crate::settings::ViolenceDistrictVisualSettings {
            character_wallcheck: true,
            generators: true,
            generator_progress: false,
            esp_opacity: 100.0,
            ..Default::default()
        };
        let mut matrix = Mat4::default();

        matrix.data[0] = 0.03;
        matrix.data[5] = 0.03;
        matrix.data[10] = 1.0;
        matrix.data[15] = 1.0;
        let commands = build_world_commands(&world, matrix, bounds, &settings, 1_000);
        assert!(!commands.iter().any(|command| matches!(
            command,
            DrawCommand::FilledMesh { .. } | DrawCommand::Polygon { .. }
        )));
        assert_eq!(
            commands
                .iter()
                .filter(|command| matches!(command, DrawCommand::Line { .. }))
                .count(),
            2
        );
        let mesh = world.entities[0].geometry[0].mesh.as_ref().unwrap();
        let depth = Arc::from([crate::shared::frame::DepthMesh {
            vertices: Arc::from([
                Vec3 {
                    x: -3.0,
                    y: -3.0,
                    z: 1.0,
                },
                Vec3 {
                    x: 0.0,
                    y: -3.0,
                    z: 1.0,
                },
                Vec3 {
                    x: 0.0,
                    y: 3.0,
                    z: 1.0,
                },
            ]),
            indices: Arc::from([0, 1, 2]),
            model: Mat4 {
                data: [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
                ],
            },
        }]);
        let mut cache = SceneCache::default();
        let scene = build_world_scene(
            &mut cache,
            &world,
            matrix,
            Arc::clone(&depth),
            &settings,
            1_000,
        )
        .unwrap();
        assert!(Arc::ptr_eq(&scene.depth_meshes, &depth));
        assert_eq!(scene.batches.len(), 1);
        let batch = &scene.batches[0];
        assert!(Arc::ptr_eq(&batch.vertices, &mesh.render_vertices));
        assert!(Arc::ptr_eq(&batch.indices, &mesh.render_indices));
        assert_eq!(batch.instances.len(), 1);
        let instance = &batch.instances[0];
        assert_eq!(instance.outline_color, [91, 112, 147, 184]);
        assert_eq!(instance.fill_color, [91, 112, 147, 20]);
    }

    #[test]
    fn alerts_persist_and_latch_fresh_transitions() {
        let mut settings = ViolenceDistrictSettings::default();
        assert!(!settings.alerts.generator_completed);
        settings
            .apply(ViolenceDistrictPatch {
                alerts: Some(ViolenceDistrictAlertPatch {
                    generator_completed: Some(true),
                    survivor_downed: Some(true),
                    ..Default::default()
                }),
                ..Default::default()
            })
            .unwrap();
        assert!(settings.alerts.generator_completed);
        assert!(settings.alerts.survivor_downed);
        let settings: ViolenceDistrictSettings =
            serde_json::from_value(serde_json::to_value(settings).unwrap()).unwrap();
        assert!(settings.alerts.generator_completed);
        assert!(settings.alerts.survivor_downed);

        let mut app_settings = AppSettings::default();
        app_settings.violence_district = settings;
        let mut runtime = super::Runtime::default();
        runtime
            .world_committed(
                &app_settings,
                &generator_world(1, 1_000, 7, Some(0.5)),
                1_000,
            )
            .unwrap();
        assert_eq!(runtime.take_notice(), None);

        runtime
            .world_committed(
                &app_settings,
                &generator_world(2, 1_010, 7, Some(1.0)),
                1_010,
            )
            .unwrap();
        let notice = runtime
            .take_notice()
            .expect("fresh incomplete-to-complete transition should latch");
        assert_eq!(notice.title, "Generator completed");
        assert_eq!(
            notice.description,
            "A generator reached 100% repair progress"
        );
        assert_eq!(notice.kind, GameNotificationKind::Success);
        assert_eq!(notice.source_key.address, 0x1000);
        assert_eq!(notice.source_key.generation, 7);
        assert_eq!(notice.source_sequence, 2);
        assert_eq!(notice.observed_at_ms, 1_010);
        assert_eq!(runtime.take_notice(), None);

        runtime
            .world_committed(
                &app_settings,
                &generator_world(3, 1_020, 8, Some(0.5)),
                1_020,
            )
            .unwrap();
        runtime
            .world_committed(
                &app_settings,
                &generator_world(4, 1_030, 8, Some(1.0)),
                1_030,
            )
            .unwrap();
        app_settings.violence_district.alerts.generator_completed = false;
        runtime.control(&app_settings, Instant::now()).unwrap();
        assert_eq!(runtime.take_notice(), None);

        let mut survivor = player(Some("Survivors"));
        survivor.key = PlayerKey {
            player_address: 0x2000,
            generation: 3,
        };
        survivor.life_state = PlayerLifeState::Alive;
        survivor.character_address = 0x3000;
        survivor.state_updated_at_ms = 2_000;
        let mut roster = PlayerRosterSnapshot {
            sequence: 10,
            updated_at_ms: 2_000,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([survivor.clone()]),
            ..Default::default()
        };
        runtime
            .player_roster_committed(&app_settings, &roster)
            .unwrap();
        assert_eq!(runtime.take_notice(), None);

        survivor.life_state = PlayerLifeState::Downed;
        roster.sequence = 11;
        roster.updated_at_ms = 2_010;
        roster.players = Arc::from([survivor.clone()]);
        runtime
            .player_roster_committed(&app_settings, &roster)
            .unwrap();
        let notice = runtime
            .take_notice()
            .expect("fresh alive-to-downed transition should latch");
        assert_eq!(notice.title, "Survivor downed");
        assert_eq!(notice.description, "A survivor entered the downed state");
        assert_eq!(notice.kind, GameNotificationKind::Warning);
        assert_eq!(notice.source_key.address, 0x2000);
        assert_eq!(notice.source_key.generation, 3);
        assert_eq!(notice.source_sequence, 11);
        assert_eq!(notice.observed_at_ms, 2_010);

        roster.sequence = 12;
        roster.updated_at_ms = 2_020;
        runtime
            .player_roster_committed(&app_settings, &roster)
            .unwrap();
        assert_eq!(runtime.take_notice(), None);

        survivor.life_state = PlayerLifeState::Alive;
        roster.sequence = 13;
        roster.updated_at_ms = 2_030;
        roster.players = Arc::from([survivor.clone()]);
        runtime
            .player_roster_committed(&app_settings, &roster)
            .unwrap();
        survivor.life_state = PlayerLifeState::Downed;
        roster.sequence = 14;
        roster.updated_at_ms = 2_040;
        roster.players = Arc::from([survivor]);
        runtime
            .player_roster_committed(&app_settings, &roster)
            .unwrap();
        app_settings.violence_district.alerts.survivor_downed = false;
        runtime.control(&app_settings, Instant::now()).unwrap();
        assert_eq!(runtime.take_notice(), None);
    }

    #[test]
    fn alerts_fail_closed_without_a_fresh_baseline() {
        let enabled = ViolenceDistrictAlertSettings {
            generator_completed: true,
            survivor_downed: true,
            ..Default::default()
        };
        let mut alerts = AlertState::default();

        alerts.update(enabled, &generator_world(1, 1_000, 7, Some(1.0)), 1_000);
        assert_eq!(alerts.take_generator_completed(), None);
        alerts.update(enabled, &generator_world(1, 1_000, 7, Some(1.0)), 2_500);
        assert_eq!(alerts.take_generator_completed(), None);

        alerts.update(enabled, &generator_world(2, 1_001, 7, Some(0.5)), 2_500);
        alerts.update(enabled, &generator_world(3, 2_500, 7, Some(1.0)), 2_500);
        assert_eq!(alerts.take_generator_completed(), None);

        alerts.update(enabled, &generator_world(4, 2_510, 8, Some(0.5)), 2_510);
        alerts.update(enabled, &generator_world(5, 2_520, 8, Some(1.0)), 2_520);
        alerts.update(
            ViolenceDistrictAlertSettings::default(),
            &WorldSnapshot::default(),
            2_520,
        );
        assert_eq!(alerts.take_generator_completed(), None);

        let mut survivor = player(Some("Survivors"));
        survivor.key = PlayerKey {
            player_address: 0x2000,
            generation: 3,
        };
        survivor.life_state = PlayerLifeState::Downed;
        survivor.character_address = 0x3000;
        survivor.state_updated_at_ms = 1_000;
        let mut roster = PlayerRosterSnapshot {
            sequence: 1,
            updated_at_ms: 1_000,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([survivor.clone()]),
            ..Default::default()
        };
        alerts.update_players(enabled, &roster);
        assert_eq!(alerts.take_survivor_downed(), None);

        survivor.life_state = PlayerLifeState::Alive;
        roster.sequence = 2;
        roster.updated_at_ms = 1_010;
        roster.players = Arc::from([survivor.clone()]);
        alerts.update_players(enabled, &roster);
        survivor.life_state = PlayerLifeState::Downed;
        roster.sequence = 3;
        roster.updated_at_ms = 2_500;
        roster.players = Arc::from([survivor.clone()]);
        alerts.update_players(enabled, &roster);
        assert_eq!(alerts.take_survivor_downed(), None);

        survivor.life_state = PlayerLifeState::Unknown;
        survivor.state_updated_at_ms = 2_510;
        roster.sequence = 4;
        roster.updated_at_ms = 2_510;
        roster.players = Arc::from([survivor.clone()]);
        alerts.update_players(enabled, &roster);
        survivor.life_state = PlayerLifeState::Downed;
        survivor.state_updated_at_ms = 2_520;
        roster.sequence = 5;
        roster.updated_at_ms = 2_520;
        roster.players = Arc::from([survivor]);
        alerts.update_players(enabled, &roster);
        assert_eq!(alerts.take_survivor_downed(), None);
    }

    #[test]
    fn nearby_alerts_require_entry_rearm_and_stable_actor_identity() {
        let settings = ViolenceDistrictAlertSettings {
            killer_nearby: true,
            killer_nearby_range: 20.0,
            killer_nearby_rearm_range: 25.0,
            ..Default::default()
        };
        let mut local = player(Some("Survivors"));
        local.key = PlayerKey {
            player_address: 0x1000,
            generation: 1,
        };
        local.character_address = 0x2000;
        local.health = 100.0;
        local.updated_at_ms = 1_000;
        let roster = |sequence, distance| PlayerRosterSnapshot {
            sequence,
            updated_at_ms: 1_000 + sequence,
            status: PlayerRosterStatus::Ready,
            players: Arc::from([PlayerSnapshot {
                key: PlayerKey {
                    player_address: 0x3000,
                    generation: 7,
                },
                character_address: 0x4000,
                team_name: Some("Killer".to_string()),
                distance,
                sequence,
                updated_at_ms: 1_000 + sequence,
                ..Default::default()
            }]),
            ..Default::default()
        };
        let mut alerts = AlertState::default();
        alerts.update_nearby(settings, Some(&local), &roster(1, 30.0), 1_001);
        assert_eq!(alerts.take_killer_nearby(), None);
        alerts.update_nearby(settings, Some(&local), &roster(2, 20.0), 1_002);
        let token = alerts
            .take_killer_nearby()
            .expect("entry should alert once");
        assert_eq!(token.key.generation, 7);
        assert_eq!(token.sequence, 2);
        assert_eq!(alerts.take_killer_nearby(), None);
        for (sequence, distance) in [(3, 21.0), (4, 19.0), (5, 24.0), (6, 18.0)] {
            alerts.update_nearby(
                settings,
                Some(&local),
                &roster(sequence, distance),
                1_000 + sequence,
            );
            assert_eq!(alerts.take_killer_nearby(), None);
        }
        alerts.update_nearby(settings, Some(&local), &roster(7, 26.0), 1_007);
        alerts.update_nearby(settings, Some(&local), &roster(8, 19.0), 1_008);
        assert!(alerts.take_killer_nearby().is_some());

        local.character_address = 0x5000;
        local.key.generation = 2;
        alerts.update_nearby(settings, Some(&local), &roster(9, 10.0), 1_009);
        assert_eq!(alerts.take_killer_nearby(), None);
        alerts.update_nearby(settings, Some(&local), &roster(10, 30.0), 1_010);
        alerts.update_nearby(settings, Some(&local), &roster(11, 10.0), 5_000);
        assert_eq!(alerts.take_killer_nearby(), None);
        local.team_name = Some("Killer".to_string());
        alerts.update_nearby(settings, Some(&local), &roster(12, 10.0), 1_012);
        assert_eq!(alerts.take_killer_nearby(), None);

        local.team_name = Some("Survivors".to_string());
        for change in 0..3 {
            let mut alerts = AlertState::default();
            alerts.update_nearby(settings, Some(&local), &roster(1, 30.0), 1_001);
            let mut next = roster(2, 10.0);
            let killer = &mut Arc::make_mut(&mut next.players)[0];
            match change {
                0 => killer.updated_at_ms = 1_001,
                1 => killer.sequence = 1,
                _ => killer.character_address += 1,
            }
            alerts.update_nearby(settings, Some(&local), &next, 1_002);
            assert_eq!(alerts.take_killer_nearby(), None, "case {change}");
        }
    }

    #[test]
    fn skill_check_modes_roundtrip_and_invalid_mode_preserves_settings() {
        use crate::settings::SkillCheckMode;
        let mut settings: ViolenceDistrictSettings =
            serde_json::from_str(r#"{"world":{"perfect_skill_check":true}}"#).unwrap();
        assert!(settings.world.perfect_skill_check);
        assert_eq!(settings.world.skill_check_mode, None);
        for (name, mode) in [
            ("perfect", SkillCheckMode::Perfect),
            ("legit", SkillCheckMode::Legit),
            ("randomize", SkillCheckMode::Randomize),
        ] {
            settings
                .apply(
                    serde_json::from_value(serde_json::json!({"world":{"skill_check_mode":name}}))
                        .unwrap(),
                )
                .unwrap();
            settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(settings.world.skill_check_mode, Some(mode));
        }
        assert!(
            serde_json::from_value::<ViolenceDistrictPatch>(
                serde_json::json!({"world":{"skill_check_mode":"unknown"}})
            )
            .is_err()
        );
        assert_eq!(
            settings.world.skill_check_mode,
            Some(SkillCheckMode::Randomize)
        );
    }
}
