use super::*;

pub(super) struct ShutdownContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,

    pub(super) session: &'a mut Option<EngineSession>,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) recorder: &'a mut GameplayRecorder,

    pub(super) last_combat: &'a mut CombatStateDto,
    pub(super) emitted_combat_owner: &'a mut CombatOwner,
    pub(super) emitted_combat_error: &'a mut Option<String>,

    pub(super) overlay: &'a Window,
    pub(super) overlay_visible: &'a mut bool,
    pub(super) menu: Option<&'a WebviewWindow>,
    pub(super) menu_visible: &'a mut bool,
}

fn next_tick_deadline(deadline: Instant, now: Instant, interval: Duration) -> Instant {

    let urgent_deadline = now + interval;
    if urgent_deadline < deadline {
        return urgent_deadline;
    }

    if deadline > now {
        return deadline;
    }

    let phased_deadline = deadline + interval;
    if phased_deadline > now {
        phased_deadline
    } else {
        urgent_deadline
    }

}

pub(super) fn wait_for_next_tick(timer: Option<&HighResolutionTimer>, deadline: &mut Instant, interval: Duration) {

    *deadline = next_tick_deadline(*deadline, Instant::now(), interval);
    loop {

        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        if let Some(timer) = timer {
            timer.wait(remaining);
        } else {
            thread::sleep(remaining);
        }

    }

    *deadline += interval;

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

    reset_combat_event(app, last_combat, emitted_combat_owner, emitted_combat_error);

    if recorder.is_recording() {

        let _ = recorder.stop(session.as_ref());
        let _ = app.emit("app://recorder-state", recorder.state());

    }

    let cleanup_error = cleanup_profile(app, state, session, active_game, renderer);
    *renderer = None;

    sync_overlay_visibility(overlay, state, false, overlay_visible);
    sync_menu_visibility(menu, state, false, false, None, menu_visible);

    state.update(|current| {

        current.connection = ConnectionStatus::Stopped;
        current.panic_stopped = false;

        current.target_pid = None;
        current.target_generation = None;
        current.target_version = None;
        current.target_path = None;
        current.target_identity_verified = false;
        current.target_universe_id = None;
        current.target_place_id = None;

        if let Some(error) = cleanup_error {

            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error);

        }

    });

    emit(app, state);

}

#[cfg(test)]
#[path = "../../tests/unit/runtime/shutdown/inline_tests.rs"]
mod tests;
