use super::*;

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
            Some(attached)
        }
        Err(error) => {
            let searching = error.contains("not found") || error.contains("window was not found");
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
            None
        }
    }
}
