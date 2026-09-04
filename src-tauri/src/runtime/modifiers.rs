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
    } = context;
    if !auth.is_active() {
        let camera_error = active.stop_freecam().err();
        let visual_error =
            crate::games::game_runtime::restore_game_modifiers(active_game, active).err();
        let input_error = active.clear_universal_input(true).err();
        *last_player_mods = active.restore_player_mods();
        *last_fastflags = active.restore_fastflags();
        *active_fastflags = FastFlagSettings::default();
        emit_player_mods(app, last_player_mods);
        let _ = app.emit("app://fastflags-state", &last_fastflags);
        let action_note = active_game.as_ref().and_then(|game| game.action_note());
        let errors = [
            camera_error.map(|error| format!("Freecam: {error}")),
            visual_error.map(|error| format!("World modifiers: {error}")),
            input_error.map(|error| format!("Input: {error}")),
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
        if record_profile(state, action_note, error) {
            emit(app, state);
        }
        return false;
    }
    if urgent {
        return true;
    }

    match active.update_home_targets() {
        Ok(true) => {
            let generation = state.read(|current| current.target_generation.clone());
            let _ = app.emit(
                "app://player-actions",
                &(generation, active.home_player_actions()),
            );
        }
        Ok(false) => {}
        Err(error) => {
            if record_profile(state, active_game.as_ref().and_then(|game| game.action_note()), Some(error)) {
                emit(app, state);
            }
            return false;
        }
    }

    let menu_open = state.read(|current| current.menu_open);
    let input_allowed = input_ready
        && auth.is_active()
        && game_active
        && target_focused
        && !menu_focused
        && !menu_open
        && !state.input_captured()
        && !active.text_input;
    let game_demand = active_game
        .as_ref()
        .map(|game| game.demand(settings))
        .unwrap_or_default();
    let mut modifier_errors = Vec::new();
    if game_demand.input_busy && let Err(error) = active.stop_session_tools()
    {
        modifier_errors.push(format!("Session tools: {error}"));
    }
    if let Err(error) = crate::games::game_runtime::update_game_modifiers(
        active_game,
        active,
        settings,
        input_allowed,
        now,
    ) {
        modifier_errors.push(error);
    }
    let modifier_result = if modifier_errors.is_empty() {
        Ok(())
    } else {
        Err(modifier_errors.join("; "))
    };
    let modifier_failed = modifier_result.is_err();
    let profile_result = after_modifiers(modifier_result, || {
        active.update_world(active_game, settings, now)?;
        if let Some(request) = active_game.as_mut().and_then(|game| game.take_notice()) {
            let _ = crate::app::notifications::submit_game_notice(app, request);
        }
        Ok(())
    });
    let action_note = active_game.as_ref().and_then(|game| game.action_note());
    if record_profile(state, action_note, profile_result.err()) { emit(app, state); }
    if modifier_failed { return false; }

    let game_player_mods = active_game
        .as_ref()
        .and_then(|game| game.player_mods(settings));
    let mut player_mods = game_player_mods
        .as_ref()
        .unwrap_or(universal_player_mods)
        .clone();
    if !input_allowed {
        player_mods.walkspeed_enabled = false;
        player_mods.jump = PlayerJump::Disabled;
        player_mods.noclip_enabled = false;
        player_mods.fly_enabled = false;
        player_mods.spinbot_enabled = false;
    }
    if active.freecam.state.active {
        player_mods.walkspeed_enabled = true;
        player_mods.walkspeed = 0.0;
        player_mods.jump = PlayerJump::Power(0.0);
        player_mods.fly_enabled = false;
        player_mods.spinbot_enabled = false;
    }
    let player_mods_interval = if game_demand.universal_tools
        || game_demand.full_rate_control
        || player_mods.camera_fov_enabled
        || player_mods.fly_enabled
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
            if record_profile(state, active_game.as_ref().and_then(|game| game.action_note()), Some(format!("Freecam movement release failed: {error}"))) {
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

fn after_modifiers(
    modifiers: Result<(), String>, observe: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {

    match (modifiers, observe()) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(format!("Modifiers: {error}")),
        (Ok(()), Err(error)) => Err(format!("World: {error}")),
        (Err(modifier), Err(world)) => Err(format!("Modifiers: {modifier} | World: {world}")),
    }

}

pub(super) fn record_profile(state: &SharedState, note: Option<&str>, error: Option<String>) -> bool {

    let changed = state.read(|current| current.profile_note.as_deref() != note
        || error.as_ref().is_some_and(|error| current.profile_status != ProfileStatus::Error
            || current.profile_error.as_ref() != Some(error)));
    if !changed { return false; }
    state.update(|current| {
        if current.profile_note.as_deref() != note { current.profile_note = note.map(str::to_owned); }
        // success here cannot clear errors owned by other stages or lifecycle work.
        if let Some(error) = error {
            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error);
        }
    });
    true

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_observation_runs_once_even_when_modifiers_or_input_recovery_fail() {

        for modifier_failed in [false, true] {
            for world_failed in [false, true] {
                let modifier = if modifier_failed { Err("release pending".into()) } else { Ok(()) };
                let mut observations = 0;
                let result = after_modifiers(modifier, || {
                    observations += 1;
                    if world_failed { Err("world read failed".into()) } else { Ok(()) }
                });
                assert_eq!(observations, 1);
                let expected = match (modifier_failed, world_failed) {
                    (false, false) => Ok(()),
                    (true, false) => Err("Modifiers: release pending".into()),
                    (false, true) => Err("World: world read failed".into()),
                    (true, true) => Err("Modifiers: release pending | World: world read failed".into()),
                };
                assert_eq!(result, expected);
            }
        }

    }

    #[test]
    fn identical_modifier_status_does_not_request_repeated_state_events() {

        let state = SharedState::default();
        assert!(!record_profile(&state, None, None));
        assert!(record_profile(&state, Some("Actions: Input failed: release pending"), Some("release pending".into())));
        let revision = state.read(|current| current.state_revision);
        for _ in 0..16 {
            assert!(!record_profile(&state, Some("Actions: Input failed: release pending"), Some("release pending".into())));
        }
        assert_eq!(state.read(|current| current.state_revision), revision);

    }

    #[test]
    fn a_new_note_does_not_clear_an_error_from_another_producer() {

        let state = SharedState::default();
        assert!(record_profile(&state, Some("Waiting"), Some("world reader failed".into())));
        assert!(record_profile(&state, Some("Actions: Paused"), None));
        state.read(|current| {
            assert_eq!(current.profile_status, ProfileStatus::Error);
            assert_eq!(current.profile_error.as_deref(), Some("world reader failed"));
            assert_eq!(current.profile_note.as_deref(), Some("Actions: Paused"));
        });
        assert!(!record_profile(&state, Some("Actions: Paused"), None));

    }

    #[test]
    fn combined_note_and_error_changes_publish_one_revision() {

        let state = SharedState::default();
        let revision = state.read(|current| current.state_revision);
        assert!(record_profile(&state, Some("Parry: Input failed"), Some("parry release failed".into())));
        assert_eq!(state.read(|current| current.state_revision), revision + 1);
        assert!(record_profile(&state, None, None));
        state.read(|current| {
            assert!(current.profile_note.is_none());
            assert_eq!(current.profile_error.as_deref(), Some("parry release failed"));
        });

    }
}
