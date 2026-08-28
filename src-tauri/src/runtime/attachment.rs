use super::*;

pub(super) fn attach_session(
    app: &AppHandle,
    state: &SharedState,
    auth_service: &AuthService,
    ball_events: &mut RuntimeBallEvents,
    trace: &mut AutoParryTrace,
    now: Instant,
) -> Option<EngineSession> {
    match EngineSession::attach(auth_service.clone()) {
        Ok(attached) => {
            let (universe_id, place_id) = attached.game_identity();
            let details = format!(
                "attached pid={} version={}",
                attached.process.pid, attached.process.version
            );
            trace.write("attached", &details, now, true);
            state.update(|current| {
                current.connection = ConnectionStatus::Attached;
                current.target_pid = Some(attached.process.pid);
                current.target_version = Some(attached.process.version.clone());
                current.target_path = Some(attached.process.executable_path.clone());
                current.target_identity_verified = true;
                current.target_universe_id = universe_id;
                current.target_place_id = place_id;
                current.error = None;
            });
            ball_events.connect(&attached.ball_connection(), app);
            emit(app, state);
            emit_client_notice(app, state, true);
            Some(attached)
        }
        Err(error) => {
            let details = format!("attach_error error={error}");
            trace.write("attach_error", &details, now, false);
            let searching = error.contains("not found") || error.contains("window was not found");
            state.update(|current| {
                current.connection = if searching {
                    ConnectionStatus::Searching
                } else {
                    ConnectionStatus::Error
                };
                current.target_pid = None;
                current.target_version = None;
                current.target_path = None;
                current.target_identity_verified = false;
                current.target_universe_id = None;
                current.target_place_id = None;
                current.error = (!searching).then_some(error);
            });
            emit(app, state);
            None
        }
    }
}
