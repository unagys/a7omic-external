use super::*;

pub(super) fn refresh_active(
    app: &AppHandle,
    state: &SharedState,
    active: &mut EngineSession,
    now: Instant,
    last_refresh: &mut Instant,
    last_refresh_error: &mut Option<String>,
    auto_parry_trace: &mut AutoParryTrace,
) {

    if now.duration_since(*last_refresh) >= Duration::from_millis(500) {

        *last_refresh = now;
        let refresh_started = Instant::now();
        let refresh_result = active.refresh();

        let identity = refresh_result.as_ref().ok().map(|_| {

            let (universe, place) = active.game_identity();
            (active.target_generation(), universe, place)

        });
        let changed = state.update(|current| {

            let identity_changed = publish_game_identity(current, identity);
            let status_changed = apply_refresh_result(current, active.process.pid, last_refresh_error, refresh_result);
            identity_changed || status_changed

        });

        if changed {
            emit(app, state);
        }
        auto_parry_trace.record_stage("refresh", refresh_started);

    }

}

pub(super) fn apply_refresh_result(
    current: &mut AppStateDto,
    pid: u32,
    last_error: &mut Option<String>,
    result: Result<(), String>,
) -> bool {

    match result {

        Ok(()) => {

            let recovered = current.target_pid == Some(pid)
                && current.connection == ConnectionStatus::Error
                && last_error.as_deref().is_some_and(|error| current.error.as_deref() == Some(error));
            *last_error = None;

            if recovered {

                current.connection = ConnectionStatus::Attached;
                current.panic_stopped = false;
                current.error = None;

            }
            recovered

        }
        Err(error) => {

            let changed =
                current.connection != ConnectionStatus::Error || current.error.as_deref() != Some(error.as_str());

            current.connection = ConnectionStatus::Error;
            current.error = Some(error.clone());
            *last_error = Some(error);
            changed

        }

    }

}
