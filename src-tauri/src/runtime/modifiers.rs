use super::*;
use crate::settings::PlayerJump;

pub(super) struct ModifierContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) active: &'a mut EngineSession,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) universal_player_mods: &'a PlayerModsSettings,
    pub(super) settings: &'a AppSettings,
    pub(super) cadence: RuntimeCadence,
    pub(super) game_active: bool,
    pub(super) urgent: bool,
    pub(super) target_focused: bool,
    pub(super) menu_focused: bool,
    pub(super) input_ready: bool,
    pub(super) now: Instant,
    pub(super) last_player_mods: &'a mut PlayerModsStateDto,
    pub(super) last_player_mods_update: &'a mut Instant,
    pub(super) last_player_mods_emit: &'a mut Instant,
    pub(super) last_fastflags: &'a mut FastFlagStateDto,
    pub(super) last_fastflag_update: &'a mut Instant,
    pub(super) last_fastflag_emit: &'a mut Instant,
    pub(super) active_fastflags: &'a mut FastFlagSettings,
    pub(super) profile_report: &'a mut ProfileReport,
}

#[derive(Default)]
pub(super) struct ProfileReport {
    published_error: Option<String>,
    previous_error: Option<(ProfileStatus, Option<String>)>,
}

pub(super) fn update_modifiers(context: ModifierContext<'_>) -> bool {
    let ModifierContext {
        app,
        state,
        auth,
        active,
        active_game,
        universal_player_mods,
        settings,
        cadence,
        game_active,
        urgent,
        target_focused,
        menu_focused,
        input_ready,
        now,
        last_player_mods,
        last_player_mods_update,
        last_player_mods_emit,
        last_fastflags,
        last_fastflag_update,
        last_fastflag_emit,
        active_fastflags,
        profile_report,
    } = context;
    if !auth.is_active() {
        let camera_error = active.stop_freecam().err();
        let visual_error =
            crate::games::game_runtime::restore_game_modifiers(active_game, active).err();
        let input_error = active.clear_universal_input(true).err();
        let home_error = active.clear_home_player_actions().err();
        *last_player_mods = active.restore_player_mods();
        *last_fastflags = active.restore_fastflags();
        *active_fastflags = FastFlagSettings::default();
        emit_player_mods(app, last_player_mods);
        let _ = app.emit("app://fastflags-state", &last_fastflags);
        let generation = state.read(|current| current.target_generation.clone());
        let _ = app.emit(
            "app://player-actions",
            &(generation, active.home_player_actions()),
        );
        let action_note = active_game.as_ref().and_then(|game| game.action_note());
        let errors = [
            camera_error.map(|error| format!("Freecam: {error}")),
            visual_error.map(|error| format!("World modifiers: {error}")),
            input_error.map(|error| format!("Input: {error}")),
            home_error.map(|error| format!("Home: {error}")),
            last_player_mods
                .last_error
                .as_ref()
                .map(|error| format!("Player modifiers: {error}")),
            last_fastflags
                .last_error
                .as_ref()
                .map(|error| format!("FastFlags: {error}")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        let error = (!errors.is_empty()).then(|| errors.join("; "));
        if profile_report.record(state, action_note, error) {
            emit(app, state);
        }
        return false;
    }
    if urgent {
        return true;
    }

    let menu_open = state.read(|current| current.menu_open);
    let input_allowed = input_ready
        && auth.is_active()
        && game_active
        && target_focused
        && !menu_focused
        && !menu_open
        && !state.input_captured()
        && !active.input_captured;
    let game_demand = active_game
        .as_ref()
        .map(|game| game.demand(settings))
        .unwrap_or_default();
    let mut modifier_errors = Vec::new();
    if game_demand.input_busy
        && let Err(error) = active.stop_macros()
    {
        modifier_errors.push(format!("Session tools: {error}"));
    }
    let fling_active = active.home_fling_active();
    let game_modifier = if fling_active {
        crate::games::game_runtime::restore_game_modifiers(active_game, active)
    } else {
        crate::games::game_runtime::update_game_modifiers(
            active_game,
            active,
            settings,
            input_allowed,
            now,
        )
    };
    if let Err(error) = game_modifier {
        if fling_active
            && let Err(cleanup) = active.fail_home_fling(format!(
                "fling stopped because game modifier release failed: {error}"
            ))
            && !cleanup.contains(&error)
        {
            modifier_errors.push(cleanup);
        }
        modifier_errors.push(error);
    }
    let home_result = active.update_home_targets(now);
    let home_changed = matches!(home_result, Ok(true));
    if let Err(error) = home_result {
        modifier_errors.push(error);
    }
    if home_changed || modifier_errors.last().is_some() && fling_active {
        let generation = state.read(|current| current.target_generation.clone());
        let _ = app.emit(
            "app://player-actions",
            &(generation, active.home_player_actions()),
        );
    }
    let modifier_result = if modifier_errors.is_empty() {
        Ok(())
    } else {
        Err(modifier_errors.join("; "))
    };
    let modifier_failed = modifier_result.is_err();
    let profile_result = after_modifiers(modifier_result, || {
        active.update_world(active_game, settings, now)?;
        if let Some(game) = active_game.as_mut().filter(|game| game.has_notice()) {
            let _ = crate::app::notifications::submit_game_notice(app, || game.take_notice());
        }
        Ok(())
    });
    let action_note = active_game.as_ref().and_then(|game| game.action_note());
    if profile_report.record(state, action_note, profile_result.err()) {
        emit(app, state);
    }
    if modifier_failed {
        return false;
    }

    let game_player_mods = active_game
        .as_ref()
        .and_then(|game| game.player_mods(settings));
    let game_owns_camera_fov = active_game
        .as_ref()
        .is_some_and(|game| game.profile() == GameProfile::ViolenceDistrict);
    let mut player_mods = resolve_player_mods(
        universal_player_mods,
        game_player_mods,
        game_owns_camera_fov,
    );
    if active.home_fling_active() {
        player_mods.walkspeed_enabled = false;
        player_mods.jump = PlayerJump::Disabled;
        player_mods.infinite_jump_enabled = false;
        player_mods.anti_fling_enabled = false;
        player_mods.noclip_enabled = false;
        player_mods.fly_enabled = false;
        player_mods.float_enabled = false;
        player_mods.spinbot_enabled = false;
    }
    if !input_allowed {
        player_mods.walkspeed_enabled = false;
        player_mods.jump = PlayerJump::Disabled;
        player_mods.infinite_jump_enabled = false;
        player_mods.noclip_enabled = false;
        player_mods.fly_enabled = false;
        player_mods.float_enabled = false;
        player_mods.spinbot_enabled = false;
    }
    if active.freecam.state.active {
        player_mods.walkspeed_enabled = true;
        player_mods.walkspeed = 0.0;
        player_mods.jump = PlayerJump::Power(0.0);
        player_mods.fly_enabled = false;
        player_mods.float_enabled = false;
        player_mods.spinbot_enabled = false;
    }
    let player_mods_interval = if game_demand.universal_tools
        || game_demand.full_rate_control
        || player_mods.camera_fov_enabled
        || player_mods.infinite_jump_enabled
        || player_mods.anti_fling_enabled
        || player_mods.fly_enabled
        || player_mods.float_enabled
        || player_mods.spinbot_enabled
    {
        cadence.render_interval()
    } else {
        Duration::from_millis(50)
    };
    if frame_due(now, last_player_mods_update, player_mods_interval) {
        let movement_keys = MovementKeys {
            forward: target_focused && key_down(0x57),
            backward: target_focused && key_down(0x53),
            left: target_focused && key_down(0x41),
            right: target_focused && key_down(0x44),
            up: target_focused && key_down(0x20),
            down: target_focused && key_down(0x10),
        };
        let next_player_mods = active.update_player_mods_profile(
            &player_mods,
            auth.is_active() && game_active && (target_focused || menu_focused),
            movement_keys,
            now,
        );
        let player_mods_changed = next_player_mods != *last_player_mods;
        if active.freecam.state.active
            && let Some(error) = &next_player_mods.last_error
        {
            let error = error.clone();
            let cleanup = active.stop_freecam().err();
            let error = cleanup.map_or(error.clone(), |cleanup| format!("{error}; {cleanup}"));
            if profile_report.record(
                state,
                active_game.as_ref().and_then(|game| game.action_note()),
                Some(format!("Freecam movement release failed: {error}")),
            ) {
                emit(app, state);
            }
            return false;
        }
        *last_player_mods = next_player_mods;
        if player_mods_changed
            || now.duration_since(*last_player_mods_emit) >= Duration::from_millis(250)
        {
            *last_player_mods_emit = now;
            emit_player_mods(app, last_player_mods);
        }
    }
    let profile_fastflags = active_game
        .as_ref()
        .map(|game| game.fastflags(settings))
        .unwrap_or_default();
    let fastflags_changed = profile_fastflags != *active_fastflags;
    if fastflags_changed || now.duration_since(*last_fastflag_update) >= Duration::from_secs(5) {
        if !auth.is_active() {
            let _ = active.clear_universal_input(true);
            *last_player_mods = active.restore_player_mods();
            *last_fastflags = active.restore_fastflags();
            *active_fastflags = FastFlagSettings::default();
            emit_player_mods(app, last_player_mods);
            let _ = app.emit("app://fastflags-state", &last_fastflags);
            return false;
        }
        *last_fastflag_update = now;
        *last_fastflags = active.update_fastflags_profile(&profile_fastflags, now);
        *active_fastflags = profile_fastflags;
        if fastflags_changed
            && settings.application.notifications.enabled
            && settings.application.notifications.fflags_applied
        {
            let _ = crate::app::notifications::show_notice(
                app,
                crate::app::notifications::TestNotificationDto {
                    title: "FFlags updated".to_string(),
                    description: if last_fastflags.last_error.is_some() {
                        "Apply failed; check the FFlags status page".to_string()
                    } else {
                        "Active preset state was applied".to_string()
                    },
                    kind: if last_fastflags.last_error.is_some() {
                        crate::app::notifications::NotificationKind::Critical
                    } else {
                        crate::app::notifications::NotificationKind::Success
                    },
                    duration_ms: None,
                },
            );
        }
    }
    if now.duration_since(*last_fastflag_emit) >= Duration::from_millis(500) {
        *last_fastflag_emit = now;
        let _ = app.emit("app://fastflags-state", &last_fastflags);
    }
    true
}

fn resolve_player_mods(
    universal: &PlayerModsSettings,
    game: Option<PlayerModsSettings>,
    game_owns_camera_fov: bool,
) -> PlayerModsSettings {
    let Some(mut resolved) = game else {
        return universal.clone();
    };

    if universal.walkspeed_enabled {
        resolved.walkspeed_enabled = true;
        resolved.walkspeed = universal.walkspeed;
        resolved.walkspeed_floor = false;
    }
    if universal.jump != PlayerJump::Disabled {
        resolved.jump = universal.jump;
    }
    resolved.infinite_jump_enabled |= universal.infinite_jump_enabled;
    resolved.anti_fling_enabled |= universal.anti_fling_enabled;
    resolved.clear_stun |= universal.clear_stun;
    resolved.fall_guard_enabled |= universal.fall_guard_enabled;
    if universal.camera_fov_enabled && !game_owns_camera_fov {
        resolved.camera_fov_enabled = true;
        resolved.camera_fov_degrees = universal.camera_fov_degrees;
    }
    resolved.noclip_enabled |= universal.noclip_enabled;
    if universal.fly_enabled {
        resolved.fly_enabled = true;
        resolved.fly_speed = universal.fly_speed;
    }
    if universal.float_enabled {
        resolved.float_enabled = true;
        resolved.float_height = universal.float_height;
    }
    if universal.spinbot_enabled {
        resolved.spinbot_enabled = true;
        resolved.spinbot_speed = universal.spinbot_speed;
    }
    resolved
}

fn after_modifiers(
    modifiers: Result<(), String>,
    observe: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    match (modifiers, observe()) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(format!("Modifiers: {error}")),
        (Ok(()), Err(error)) => Err(format!("World: {error}")),
        (Err(modifier), Err(world)) => Err(format!("Modifiers: {modifier} | World: {world}")),
    }
}

impl ProfileReport {
    pub(super) fn record(
        &mut self,
        state: &SharedState,
        note: Option<&str>,
        error: Option<String>,
    ) -> bool {
        state.update(|current| {
            let mut changed = false;
            if current.profile_note.as_deref() != note {
                current.profile_note = note.map(str::to_owned);
                changed = true;
            }
            let Some(error) = error else {
                let Some(published) = self.published_error.take() else {
                    return changed;
                };
                if current.profile_status != ProfileStatus::Error
                    || current.profile_error.as_ref() != Some(&published)
                {
                    self.previous_error = None;
                    return changed;
                }
                let Some((status, error)) = self.previous_error.take() else {
                    return changed;
                };
                current.profile_status = status;
                current.profile_error = error;
                return true;
            };
            let already_published = current.profile_status == ProfileStatus::Error
                && current.profile_error.as_ref() == Some(&error);
            if already_published {
                return changed;
            }
            let owns_current = self.published_error.as_ref().is_some_and(|published| {
                current.profile_status == ProfileStatus::Error
                    && current.profile_error.as_ref() == Some(published)
            });
            if !owns_current {
                self.previous_error = Some((
                    current.profile_status.clone(),
                    current.profile_error.clone(),
                ));
            }
            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error.clone());
            self.published_error = Some(error);
            true
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_modifiers_survive_a_game_profile_override() {
        let universal = PlayerModsSettings {
            walkspeed_enabled: true,
            walkspeed: 96.0,
            jump: PlayerJump::Power(72.0),
            infinite_jump_enabled: true,
            anti_fling_enabled: true,
            camera_fov_enabled: true,
            camera_fov_degrees: 108.0,
            noclip_enabled: true,
            fly_enabled: true,
            fly_speed: 84.0,
            spinbot_enabled: true,
            spinbot_speed: 3.0,
            ..Default::default()
        };
        let game = PlayerModsSettings {
            walkspeed_enabled: true,
            walkspeed: 18.0,
            walkspeed_floor: true,
            jump: PlayerJump::Height(12.0),
            clear_stun: true,
            fall_guard_enabled: true,
            camera_fov_enabled: true,
            camera_fov_degrees: 80.0,
            ..Default::default()
        };

        let resolved = resolve_player_mods(&universal, Some(game), false);

        assert!(resolved.walkspeed_enabled);
        assert_eq!(resolved.walkspeed, 96.0);
        assert!(!resolved.walkspeed_floor);
        assert_eq!(resolved.jump, PlayerJump::Power(72.0));
        assert!(resolved.infinite_jump_enabled);
        assert!(resolved.anti_fling_enabled);
        assert!(resolved.clear_stun);
        assert!(resolved.fall_guard_enabled);
        assert!(resolved.camera_fov_enabled);
        assert_eq!(resolved.camera_fov_degrees, 108.0);
        assert!(resolved.noclip_enabled);
        assert!(resolved.fly_enabled);
        assert_eq!(resolved.fly_speed, 84.0);
        assert!(resolved.spinbot_enabled);
        assert_eq!(resolved.spinbot_speed, 3.0);
    }

    #[test]
    fn game_profile_owns_camera_fov_when_home_fov_is_active() {
        let universal = PlayerModsSettings {
            camera_fov_enabled: true,
            camera_fov_degrees: 120.0,
            ..Default::default()
        };
        let game = PlayerModsSettings {
            camera_fov_enabled: false,
            camera_fov_degrees: 70.0,
            ..Default::default()
        };

        let resolved = resolve_player_mods(&universal, Some(game), true);

        assert!(!resolved.camera_fov_enabled);
        assert_eq!(resolved.camera_fov_degrees, 70.0);
    }

    #[test]
    fn disabled_home_modifiers_leave_game_profile_logic_intact() {
        let universal = PlayerModsSettings::default();
        let game = PlayerModsSettings {
            walkspeed_enabled: true,
            walkspeed: 18.0,
            walkspeed_floor: true,
            jump: PlayerJump::Height(12.0),
            clear_stun: true,
            fall_guard_enabled: true,
            camera_fov_enabled: true,
            camera_fov_degrees: 80.0,
            ..Default::default()
        };

        let resolved = resolve_player_mods(&universal, Some(game.clone()), false);

        assert_eq!(resolved, game);
    }

    #[test]
    fn world_observation_runs_once_even_when_modifiers_or_input_recovery_fail() {
        for modifier_failed in [false, true] {
            for world_failed in [false, true] {
                let modifier = if modifier_failed {
                    Err("release pending".into())
                } else {
                    Ok(())
                };
                let mut observations = 0;
                let result = after_modifiers(modifier, || {
                    observations += 1;
                    if world_failed {
                        Err("world read failed".into())
                    } else {
                        Ok(())
                    }
                });
                assert_eq!(observations, 1);
                let expected = match (modifier_failed, world_failed) {
                    (false, false) => Ok(()),
                    (true, false) => Err("Modifiers: release pending".into()),
                    (false, true) => Err("World: world read failed".into()),
                    (true, true) => {
                        Err("Modifiers: release pending | World: world read failed".into())
                    }
                };
                assert_eq!(result, expected);
            }
        }
    }

    #[test]
    fn identical_modifier_status_does_not_request_repeated_state_events() {
        let state = SharedState::default();
        let mut report = ProfileReport::default();
        assert!(!report.record(&state, None, None));
        assert!(report.record(
            &state,
            Some("Actions: Input failed: release pending"),
            Some("release pending".into())
        ));
        let revision = state.read(|current| current.state_revision);
        for _ in 0..16 {
            assert!(!report.record(
                &state,
                Some("Actions: Input failed: release pending"),
                Some("release pending".into())
            ));
        }
        assert_eq!(state.read(|current| current.state_revision), revision);
    }

    #[test]
    fn a_new_note_does_not_clear_an_error_from_another_producer() {
        let state = SharedState::default();
        state.update(|current| {
            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some("world reader failed".into());
        });
        let mut report = ProfileReport::default();
        assert!(report.record(&state, Some("Actions: Paused"), None));
        state.read(|current| {
            assert_eq!(current.profile_status, ProfileStatus::Error);
            assert_eq!(
                current.profile_error.as_deref(),
                Some("world reader failed")
            );
            assert_eq!(current.profile_note.as_deref(), Some("Actions: Paused"));
        });
        assert!(!report.record(&state, Some("Actions: Paused"), None));
    }

    #[test]
    fn successful_profile_pass_clears_the_transient_error_it_published() {
        let state = SharedState::default();
        state.update(|current| {
            current.profile_status = ProfileStatus::Active;
        });
        let mut report = ProfileReport::default();
        assert!(report.record(
            &state,
            Some("World: pending"),
            Some("World: hierarchy changed".into())
        ));
        assert!(report.record(&state, Some("World: ready"), None));
        state.read(|current| {
            assert_eq!(current.profile_status, ProfileStatus::Active);
            assert!(current.profile_error.is_none());
            assert_eq!(current.profile_note.as_deref(), Some("World: ready"));
        });
    }

    #[test]
    fn successful_profile_pass_preserves_a_newer_error_from_another_producer() {
        let state = SharedState::default();
        state.update(|current| current.profile_status = ProfileStatus::Active);
        let mut report = ProfileReport::default();
        assert!(report.record(&state, None, Some("World: hierarchy changed".into())));
        state.update(|current| current.profile_error = Some("Input pause: release pending".into()));
        assert!(!report.record(&state, None, None));
        state.read(|current| {
            assert_eq!(current.profile_status, ProfileStatus::Error);
            assert_eq!(
                current.profile_error.as_deref(),
                Some("Input pause: release pending")
            );
        });
    }

    #[test]
    fn successful_profile_pass_restores_the_error_it_temporarily_displaced() {
        let state = SharedState::default();
        state.update(|current| {
            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some("Input pause: release pending".into());
        });
        let mut report = ProfileReport::default();
        assert!(report.record(&state, None, Some("World: hierarchy changed".into())));
        assert!(report.record(&state, None, None));
        state.read(|current| {
            assert_eq!(current.profile_status, ProfileStatus::Error);
            assert_eq!(
                current.profile_error.as_deref(),
                Some("Input pause: release pending")
            );
        });
    }

    #[test]
    fn combined_note_and_error_changes_publish_one_revision() {
        let state = SharedState::default();
        let mut report = ProfileReport::default();
        let revision = state.read(|current| current.state_revision);
        assert!(report.record(
            &state,
            Some("Parry: Input failed"),
            Some("parry release failed".into())
        ));
        assert_eq!(state.read(|current| current.state_revision), revision + 1);
        assert!(report.record(&state, None, None));
        state.read(|current| {
            assert!(current.profile_note.is_none());
            assert!(current.profile_error.is_none());
        });
    }
}
