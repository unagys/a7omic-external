use super::*;

pub(super) struct ShutdownContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) session: &'a mut Option<EngineSession>,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) renderer: &'a mut Option<OverlayRenderer>,
    pub(super) recorder: &'a mut GameplayRecorder,
    pub(super) last_combat: &'a mut CombatStateDto,
    pub(super) emitted_combat_owner: &'a mut CombatOwner,
    pub(super) emitted_combat_error: &'a mut Option<String>,
    pub(super) overlay: &'a Window,
    pub(super) overlay_visible: &'a mut bool,
    pub(super) menu: Option<&'a WebviewWindow>,
    pub(super) menu_visible: &'a mut bool,
}

pub(super) fn wait_for_next_tick(timer: Option<&HighResolutionTimer>, busy: bool, recording: bool) {
    let sleep = runtime_sleep_interval(busy, recording);
    if let Some(timer) = timer {
        timer.wait(sleep);
    } else {
        thread::sleep(sleep);
    }
}

pub(super) fn shutdown_runtime(context: ShutdownContext<'_>) {
    let ShutdownContext {
        app,
        state,
        session,
        active_game,
        renderer,
        recorder,
        last_combat,
        emitted_combat_owner,
        emitted_combat_error,
        overlay,
        overlay_visible,
        menu,
        menu_visible,
    } = context;
    if let Some(active) = session.as_mut() {
        active.clear_combat_input();
        active.clear_universal_input();
        let restored = active.restore_player_mods();
        let _ = app.emit("app://player-mods-state", restored);
        let fastflags = active.restore_fastflags();
        let _ = app.emit("app://fastflags-state", fastflags);
    }
    reset_combat_event(app, last_combat, emitted_combat_owner, emitted_combat_error);
    if recorder.is_recording() {
        let _ = recorder.stop(session.as_ref());
        let _ = app.emit("app://recorder-state", recorder.state());
    }
    let _ = crate::games::runtime::deactivate(active_game);
    if let Some(renderer) = renderer.as_mut() {
        let _ = renderer.render(&RenderFrame::default());
    }
    sync_overlay_visibility(overlay, state, false, overlay_visible);
    sync_menu_visibility(menu, state, false, false, None, menu_visible);
    state.update(|current| {
        current.connection = ConnectionStatus::Stopped;
        current.target_pid = None;
        current.target_version = None;
        current.target_universe_id = None;
        current.target_place_id = None;
    });
    emit(app, state);
}
