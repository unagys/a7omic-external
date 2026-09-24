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

const __FINAL_SPIN: Duration = Duration::from_micros(150);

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

pub(super) fn wait_for_next_tick(
    timer: Option<&HighResolutionTimer>,
    deadline: &mut Instant,
    interval: Duration,
) {
    *deadline = next_tick_deadline(*deadline, Instant::now(), interval);
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        if remaining <= __FINAL_SPIN {
            std::hint::spin_loop();
            continue;
        }
        let sleep = remaining - __FINAL_SPIN;
        if let Some(timer) = timer {
            timer.wait(sleep);
        } else {
            thread::sleep(sleep);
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
    if let Some(active) = session.as_mut() {
        active.clear_combat_input();
        active.clear_universal_input();
        let restored = active.restore_player_mods();
        let _ = app.emit("app://player-mods-state", restored);
        let fastflags = active.restore_fastflags();
        let _ = app.emit("app://fastflags-state", fastflags);
        let _ = active.restore_violence_district();
    }
    reset_combat_event(app, last_combat, emitted_combat_owner, emitted_combat_error);
    if recorder.is_recording() {
        let _ = recorder.stop(session.as_ref());
        let _ = app.emit("app://recorder-state", recorder.state());
    }
    let _ = crate::games::runtime::deactivate(active_game);
    if let Some(renderer) = renderer.as_mut() {
        let _ = renderer.clear();
    }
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
    });
    emit(app, state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_deadline_keeps_the_display_phase_after_a_small_overshoot() {
        let origin = Instant::now();
        let interval = Duration::from_nanos(2_083_333);
        let deadline = origin + interval;
        let now = deadline + Duration::from_micros(70);

        assert_eq!(
            next_tick_deadline(deadline, now, interval),
            deadline + interval
        );
    }
}
