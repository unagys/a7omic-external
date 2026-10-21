mod runtime {
    use super::{action_status::Failure, *};
    impl GameRuntime for Runtime {
        fn profile(&self) -> GameProfile {

            GameProfile::ViolenceDistrict

        }

        fn capabilities(&self) -> GameCapabilities {

            GameCapabilities { dynamic_world: true, ..Default::default() }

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

            radar::clear();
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

            self.alerts.update_players(settings.violence_district.alerts, snapshot);
            self.latest_players = snapshot.clone();
            Ok(())

        }

        fn player_mods(&self, settings: &AppSettings) -> Option<PlayerModsSettings> {

            let player = settings.violence_district.player;
            let jump = match player.jump_mode {

                ViolenceDistrictJumpMode::Power
                    if player.jump_power.is_finite() && (0.0..=1_000.0).contains(&player.jump_power) =>
                {
                    PlayerJump::Power(player.jump_power)
                }
                ViolenceDistrictJumpMode::Height
                    if player.jump_height.is_finite() && (0.0..=200.0).contains(&player.jump_height) =>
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

            self.alerts.update(settings.violence_district.alerts, snapshot, now_ms);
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
            let parry_result = self.update_parry(host, settings.violence_district.combat, input_allowed, now);
            let parry_sent = self.last_parry.is_some() && self.last_parry != previous_parry;
            let input_allowed =
                input_allowed && !parry_sent && !parry_result.as_ref().is_err_and(Failure::input_failed);
            let crouch_result = self.crouch.update(host, settings.violence_district.player, input_allowed, now);
            let input_allowed =
                input_allowed && !self.crouch.busy() && !crouch_result.as_ref().is_err_and(Failure::input_failed);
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
            let input_allowed = input_allowed && !action_result.as_ref().is_err_and(Failure::input_failed);
            let attack_result = self.update_attack(
                host,
                settings.violence_district.combat,
                input_allowed && self.actions.idle_input(Instant::now()),
                now,
            );
            let input_allowed = input_allowed && !attack_result.as_ref().is_err_and(Failure::input_failed);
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
            let target_range = if settings.violence_district.aim.mode != crate::settings::ViolenceDistrictAimMode::Off {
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
                let players = outline_players(
                    &self.latest_players,
                    local.as_deref(),
                    &settings.violence_district.visuals,
                    None,
                    target_range,
                );

                if let Some(reader) = self.avatar_reader.as_ref() {
                    self.avatar_scene.prepare(reader, &players, None, &avatar_settings, &[]);
                }

            } else {
                self.avatar_error = None;
            }
            match self.player_camera.update(host, settings.violence_district.player, now) {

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
                self.radar_geometry.as_ref().map(|geometry| geometry.observed_at),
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
            let refresh_due = self
                .last_visual_attempt
                .is_none_or(|last| {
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
                    actions::any_action(&settings.violence_district).then(|| self.actions.note()),
                ],
                [parry_result, crouch_result, attack_result, check_result, action_result],
                [
                    recovery.as_ref().err().or(sprint_result.as_ref().err()).map(String::as_str),
                    self.avatar_error.as_deref(),
                    self.camera_error.as_deref(),
                    self.depth_error.as_deref(),
                    self.visual_error.as_deref(),
                    self.world_error.as_deref(),
                    self.sprint.note(),
                ],
            );
            self.refresh_action_text(settings.violence_district.combat.flashlight_assist, &flashlight_result, external);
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
            let flashlight = self.flashlight.update(host, settings.combat, None, false, now);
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
                    actions::any_action(settings).then(|| self.actions.note()),
                ],
                [parry, crouch, attack, check, actions],
                [
                    None,
                    self.avatar_error.as_deref(),
                    self.camera_error.as_deref(),
                    self.depth_error.as_deref(),
                    self.visual_error.as_deref(),
                    self.world_error.as_deref(),
                    settings.player.auto_sprint.then_some("Paused: game input is not focused or is disabled"),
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
            self.input_pending |= action_restore.is_err() || sprint_restore.is_err() || crouch_restore.is_err();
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
            self.action_notes = action_status::Notes::default();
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
            radar::clear();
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
            results.into_iter().find_map(Result::err).map_or(Ok(()), Err)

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

            if self.world_observer.as_ref().is_some_and(WorldObserver::stopped) {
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
            match self.world_observer.as_mut().and_then(|observer| observer.refresh(host, now)) {

                Some(Ok(observation)) => {

                    self.world_error = (!observation.issues.is_empty()).then(|| observation.issues.join("; "));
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

mod runtime_render {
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
                source.local_player.as_deref().zip(self.latest_world.as_ref()).and_then(|(local, world)| {
                    self.external.chase(local, &source.roster, world, &self.world_depth, now_ms)
                })
            } else {
                None
            };
            let sampled_at = Instant::now();
            let original = &settings.violence_district.visuals;
            let hud_busy = original.fade_during_interactions
                && source.local_player.as_deref().is_some_and(|local| self.actions.hud_busy(local, sampled_at));
            let visuals = if hud_busy {

                if self.muted_visuals.as_ref().is_none_or(|(cached, _)| cached != original) {

                    let mut muted = original.clone();
                    muted.esp_opacity *= 0.2;
                    self.muted_visuals = Some((original.clone(), muted));

                }
                &self.muted_visuals.as_ref().expect("muted visuals were cached").1

            } else {
                original
            };
            let (view, markers) = esp_presets::collect(&source, self.latest_world.as_ref(), visuals, now_ms);
            let detailed = visuals.esp_preset == crate::settings::ViolenceDistrictEspPreset::Detailed;
            self.world_scene.view = view;
            let mut frame = player_esp::build_frame(
                &source.roster,
                source.view_projection,
                source.bounds,
                visuals,
                now_ms,
                (silent::aiming(source.local_player.as_deref(), now_ms)
                    && silent::passive(source.local_player.as_deref(), now_ms) == Some(false))
                .then_some(silent::__passive_cooldown_color),
            );
            if !detailed {
                frame
                    .commands
                    .extend(esp_labels::draw(&markers, view, visuals, bounds.width, bounds.height, now_ms));
            }
            if external.scp_esp {
                npc::draw(
                    &mut frame.commands,
                    self.external.npcs(),
                    source.local_player.as_ref().map_or(0, |local| local.character_address),
                    source.view_projection,
                    bounds,
                    now_ms,
                );
            }
            if external.chase_assist
                && let Some(local) = source.local_player.as_deref()
                && let Some(recommendation) = radar_chase
            {
                external_render::chase(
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
                ability_hazard::draw(
                    &mut frame.commands,
                    self.external.hazards(),
                    source.view_projection,
                    bounds,
                    now_ms,
                );
            }
            if external.cure_predictor
                && let Some((local, world)) = source.local_player.as_deref().zip(self.latest_world.as_ref())
                && let Some((prediction, request, geometry)) =
                    self.external.cure(local, world, &self.world_depth, now_ms)
            {
                external_render::cure(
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
                    external_render::killer_target(&mut frame, target, source.view_projection, bounds);
                }
                if external.hidden_assist
                    && let Some(output) = hidden
                {
                    match output {

                        killer_assists::HiddenOutput::Mark(target) => {
                            external_render::killer_target(&mut frame, target, source.view_projection, bounds);
                        }
                        killer_assists::HiddenOutput::Leap { .. } => {
                            external_render::hidden_landing(&mut frame, output, source.view_projection, bounds, now_ms);
                        }

                    }
                }

            }
            if external.round_status
                && let Some(local) = source.local_player.as_deref()
                && local.character_address == self.external.mechanic().source_character
                && player_role::detect_player_role(local) == player_role::ViolenceDistrictRole::Survivor
                && let Some(label) = self.external.round_label(now_ms)
            {
                external_render::round(&mut frame, label, bounds);
            }
            let silent_target = if settings.violence_district.silent_aim.binding.enabled
                && silent::aiming(source.local_player.as_deref(), now_ms)
            {
                host.draw_silent_overlay(&mut frame, &settings.violence_district.silent_aim)
            } else {
                None
            }
            .filter(|_| visuals.silent_target_esp);
            let aim_target = host.draw_district_aim(&mut frame, &source, settings.violence_district.aim);
            let selected_target = aim_target.map(|target| target.key).or(silent_target);
            if settings.violence_district.silent_aim.binding.enabled {
                silent::draw_passive(&mut frame, source.local_player.as_deref(), now_ms);
            }
            draw_crosshair(&mut frame, bounds, &settings.universal.utilities.crosshair);
            let combat = settings.violence_district.combat;
            attack_range::draw(&mut frame.commands, &source, combat, now_ms);
            if combat.target_indicator
                && selected_target.is_none()
                && let Some(local) = source.local_player.as_deref()
            {

                let target = if combat.auto_attack
                    && player_role::detect_player_role(local) == player_role::ViolenceDistrictRole::Killer
                {
                    attack::select(local, &source.roster, &source, combat, now_ms)
                } else {
                    targeting::select(local, &source.roster, source.view_projection, source.bounds, combat, now_ms)
                };
                if let Some(target) = target {
                    targeting::draw(&mut frame.commands, &target);
                }

            }
            let mut avatar_settings = exact_scene_settings(visuals);
            if selected_target.is_some() {

                avatar_settings.enabled = true;
                avatar_settings.max_distance = avatar_settings.max_distance.max(if aim_target.is_some() {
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

                        let fade = visibility::distance_opacity(
                            player.distance,
                            visibility::player_limit(visuals),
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

                frame.exact_scene =
                    self.avatar_scene.build_outlines(&players, source.view_projection, &avatar_settings, &colors);
                if let Some(scene) = frame.exact_scene.as_mut() {
                    scene.depth_meshes = Arc::clone(&self.character_depth);
                }
                if aim_target.is_none()
                    && let Some(player) = players.iter().find(|player| silent_target == Some(player.key))
                {
                    silent::draw_target(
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
#[path = "../../../../tests/unit/games/violence_district/runtime/runtime.services/inline_violence_district_tests.rs"]
mod violence_district_tests;
