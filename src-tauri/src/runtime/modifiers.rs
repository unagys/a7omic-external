use super::*;

pub(super) struct ModifierContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) active: &'a mut EngineSession,
    pub(super) active_game: &'a Option<Box<dyn GameRuntime>>,
    pub(super) capabilities: GameCapabilities,
    pub(super) universal_player_mods: &'a PlayerModsSettings,
    pub(super) game_active: bool,
    pub(super) target_focused: bool,
    pub(super) menu_focused: bool,
    pub(super) now: Instant,
    pub(super) last_player_mods: &'a mut PlayerModsStateDto,
    pub(super) last_player_mods_update: &'a mut Instant,
    pub(super) last_player_mods_emit: &'a mut Instant,
    pub(super) last_fastflags: &'a mut FastFlagStateDto,
    pub(super) last_fastflag_update: &'a mut Instant,
    pub(super) last_fastflag_emit: &'a mut Instant,
}

pub(super) fn update_modifiers(context: ModifierContext<'_>) -> bool {
    let ModifierContext {
        app,
        state,
        auth,
        active,
        active_game,
        capabilities,
        universal_player_mods,
        game_active,
        target_focused,
        menu_focused,
        now,
        last_player_mods,
        last_player_mods_update,
        last_player_mods_emit,
        last_fastflags,
        last_fastflag_update,
        last_fastflag_emit,
    } = context;
    if !auth.is_active() {
        active.clear_combat_input();
        active.clear_universal_input();
        *last_player_mods = active.restore_player_mods();
        *last_fastflags = active.restore_fastflags();
        let _ = app.emit("app://player-mods-state", &last_player_mods);
        let _ = app.emit("app://fastflags-state", &last_fastflags);
        return false;
    }

    if now.duration_since(*last_player_mods_update) >= Duration::from_millis(16) {
        *last_player_mods_update = now;
        let movement_keys = MovementKeys {
            forward: target_focused && key_down(0x57),
            backward: target_focused && key_down(0x53),
            left: target_focused && key_down(0x41),
            right: target_focused && key_down(0x44),
            up: target_focused && key_down(0x20),
            down: target_focused && key_down(0x10),
        };
        let current_settings = state.read(|current| current.settings.clone());
        let profile_player_mods = if capabilities.universal_tools {
            universal_player_mods.clone()
        } else {
            active_game
                .as_ref()
                .map(|game| game.player_mods(&current_settings))
                .unwrap_or_default()
        };
        let next_player_mods = active.update_player_mods_profile(
            &profile_player_mods,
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
    if now.duration_since(*last_fastflag_update) >= Duration::from_millis(100) {
        if !auth.is_active() {
            active.clear_combat_input();
            active.clear_universal_input();
            *last_player_mods = active.restore_player_mods();
            *last_fastflags = active.restore_fastflags();
            let _ = app.emit("app://player-mods-state", &last_player_mods);
            let _ = app.emit("app://fastflags-state", &last_fastflags);
            return false;
        }
        *last_fastflag_update = now;
        let current_settings = state.read(|current| current.settings.clone());
        let profile_fastflags = active_game
            .as_ref()
            .map(|game| game.fastflags(&current_settings))
            .unwrap_or_default();
        *last_fastflags = active.update_fastflags_profile(&profile_fastflags, now);
    }
    if now.duration_since(*last_fastflag_emit) >= Duration::from_millis(500) {
        *last_fastflag_emit = now;
        let _ = app.emit("app://fastflags-state", &last_fastflags);
    }
    true
}
