use super::*;

const __final_spin: Duration = Duration::from_micros(600);
const __public_worker_error: &str = "runtime worker stopped unexpectedly";

pub(super) struct ShutdownContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) session: &'a mut Option<EngineSession>,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) overlay: &'a Window,
    pub(super) overlay_visible: &'a mut bool,
    pub(super) menu: Option<&'a WebviewWindow>,
    pub(super) menu_visible: &'a mut bool,
}

pub(super) fn attach_session(
    app: &AppHandle,
    state: &SharedState,
    auth_service: &AuthService,
) -> Option<EngineSession> {
    match EngineSession::attach(auth_service.clone()) {
        Ok(attached) => {
            let (universe_id, place_id) = attached.game_identity();
            state.update(|current| {
                current.connection = ConnectionStatus::Attached;
                current.target_pid = Some(attached.process.pid);
                current.target_generation = Some(uuid::Uuid::new_v4().to_string());
                current.target_version = Some(attached.process.version.clone());
                current.target_path = Some(attached.process.executable_path.clone());
                current.target_identity_verified = true;
                current.target_universe_id = universe_id;
                current.target_place_id = place_id;
                current.error = None;
            });
            emit(app, state);
            emit_client_notice(app, state, true);
            crate::diagnostics::record_output(
                app,
                OutputLevel::Info,
                "runtime",
                match place_id {
                    Some(place_id) => {
                        format!(
                            "attached Roblox PID {} at place {place_id}",
                            attached.process.pid
                        )
                    }
                    None => format!("attached Roblox PID {}", attached.process.pid),
                },
            );
            Some(attached)
        }
        Err(error) => {
            let searching = error.contains("not found") || error.contains("window was not found");
            let output_error = (!searching).then(|| error.clone());
            state.update(|current| {
                current.connection = if searching {
                    ConnectionStatus::Searching
                } else {
                    ConnectionStatus::Error
                };
                current.target_pid = None;
                current.target_generation = None;
                current.target_version = None;
                current.target_path = None;
                current.target_identity_verified = false;
                current.target_universe_id = None;
                current.target_place_id = None;
                current.error = (!searching).then_some(error);
            });
            emit(app, state);
            if let Some(error) = output_error {
                crate::diagnostics::record_output(
                    app,
                    OutputLevel::Warning,
                    "runtime",
                    format!("Roblox attach failed: {error}"),
                );
            }
            None
        }
    }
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
        if remaining <= __final_spin {
            std::hint::spin_loop();
            continue;
        }
        let sleep = remaining - __final_spin;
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
        overlay,
        overlay_visible,
        menu,
        menu_visible,
    } = context;
    crate::platform::platform_input::set_input_blocked(true);
    if session.is_some() || active_game.is_some() {
        begin_cleanup_receipt(state, "worker_shutdown");
    }
    let cleanup_error = cleanup_profile(app, state, session, active_game, renderer).err();
    let output_error = cleanup_error.clone();
    *renderer = None;
    sync_overlay_visibility(overlay, state, false, false, overlay_visible);
    sync_menu_visibility(menu, state, false, false, None, menu_visible);
    state.update(|current| {
        current.connection = ConnectionStatus::Stopped;
        clear_target_state(current);
        clear_profile_state(current, cleanup_error);
    });
    emit(app, state);
    crate::diagnostics::record_output(
        app,
        if output_error.is_some() {
            OutputLevel::Warning
        } else {
            OutputLevel::Info
        },
        "runtime",
        output_error
            .map(|error| format!("runtime stopped with cleanup error: {error}"))
            .unwrap_or_else(|| "runtime stopped".to_string()),
    );
}

pub(super) fn report_worker_panic(
    app: &AppHandle,
    state: &SharedState,
    universal_state: &Arc<RwLock<UniversalStateDto>>,
    payload: &(dyn std::any::Any + Send),
) {
    eprintln!("runtime worker panic: {}", worker_panic_reason(payload));
    let error = __public_worker_error.to_string();
    crate::diagnostics::record_output(app, OutputLevel::Error, "runtime", error.as_str());
    state.update(|current| {
        current.profile_status = ProfileStatus::Error;
        current.profile_error = Some(error.clone());
        current.error = Some(error.clone());
    });
    let universal = UniversalStateDto {
        aimbot_status: "runtime_crashed".to_string(),
        silent_aim_status: "runtime_crashed".to_string(),
        triggerbot_status: "runtime_crashed".to_string(),
        esp_status: "runtime_crashed".to_string(),
        updated_at_ms: unix_ms(),
        ..Default::default()
    };
    *universal_state.write() = universal.clone();
    emit(app, state);
    let _ = app.emit("app://universal-state", universal);
}

pub(super) fn worker_panic_reason(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|value| (*value).to_string())
        })
        .unwrap_or_else(|| "unknown panic".to_string())
}

pub(super) fn default_profile_allowed(state: &SharedState) -> bool {
    state.read(|current| {
        !current.panic_stopped
            && !matches!(
                current.profile_status,
                ProfileStatus::Error | ProfileStatus::Switching
            )
    })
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
