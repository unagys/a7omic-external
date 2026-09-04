use super::*;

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
    pub(super) menu_open: bool,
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
        menu_open,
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
        let visual_error =
            crate::games::game_runtime::restore_game_modifiers(active_game, active).err();
        active.clear_universal_input();
        *last_player_mods = active.restore_player_mods();
        *last_fastflags = active.restore_fastflags();
        *active_fastflags = FastFlagSettings::default();
        let _ = app.emit("app://player-mods-state", &last_player_mods);
        let _ = app.emit("app://fastflags-state", &last_fastflags);
        if let Some(error) = visual_error {
            state.update(|current| {
                current.profile_status = ProfileStatus::Error;
                current.profile_error = Some(error);
            });
            emit(app, state);
        }
        return false;
    }
    if urgent {
        return true;
    }

    if menu_open {
        active.clear_universal_input();
    }
    let modifier_result = if menu_open {
        crate::games::game_runtime::update_menu_game_modifiers(
            active_game,
            active,
            settings,
            now,
        )
    } else {
        crate::games::game_runtime::update_game_modifiers(active_game, active, settings, now)
    };
    if let Err(error) = modifier_result {
        state.update(|current| {
            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error);
        });
        emit(app, state);
        return false;
    }
    if menu_open {
        return true;
    }
    if let Err(error) = active.update_world(active_game, now) {
        state.update(|current| {
            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error);
        });
        emit(app, state);
    }

    let player_mods_interval =
        if universal_player_mods.fly_enabled || universal_player_mods.spinbot_enabled {
            cadence.control_interval(false, true, false, None)
        } else {
            Duration::from_millis(50)
        };
    if now.duration_since(*last_player_mods_update) >= player_mods_interval {
        *last_player_mods_update = now;
        let movement_keys = MovementKeys {
            forward: target_focused && key_down(0x57),
            backward: target_focused && key_down(0x53),
            left: target_focused && key_down(0x41),
            right: target_focused && key_down(0x44),
            up: target_focused && key_down(0x20),
            down: target_focused && key_down(0x10),
        };
        let next_player_mods = active.update_player_mods_profile(
            universal_player_mods,
            auth.is_active() && game_active && target_focused && !menu_focused,
            movement_keys,
            now,
        );
        let player_mods_changed = next_player_mods != *last_player_mods;
        *last_player_mods = next_player_mods;
        if player_mods_changed
            || now.duration_since(*last_player_mods_emit) >= Duration::from_millis(250)
        {
            *last_player_mods_emit = now;
            let _ = app.emit("app://player-mods-state", &last_player_mods);
        }
    }
    let profile_fastflags = active_game
        .as_ref()
        .map(|game| game.fastflags(settings))
        .unwrap_or_default();
    let fastflags_changed = profile_fastflags != *active_fastflags;
    if fastflags_changed || now.duration_since(*last_fastflag_update) >= Duration::from_secs(5) {
        if !auth.is_active() {
            active.clear_universal_input();
            *last_player_mods = active.restore_player_mods();
            *last_fastflags = active.restore_fastflags();
            *active_fastflags = FastFlagSettings::default();
            let _ = app.emit("app://player-mods-state", &last_player_mods);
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
