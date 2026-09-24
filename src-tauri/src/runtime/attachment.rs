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
                current.panic_stopped = false;
                current.target_pid = Some(attached.process.pid);
                current.target_version = Some(attached.process.version.clone());
                current.target_path = Some(attached.process.executable_path.clone());
                current.target_identity_verified = true;
                publish_game_identity(
                    current,
                    attached.process.pid,
                    Some((attached.addresses.data_model, universe_id, place_id)),
                );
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

pub(super) fn publish_game_identity(
    current: &mut AppStateDto,
    pid: u32,
    identity: Option<(usize, Option<u64>, Option<u64>)>,
) -> bool {
    let (generation, universe, place) = match identity {
        Some((model, universe, place)) => (
            Some(format!(
                "pid:{pid}:model:{model:x}:universe:{}:place:{}",
                universe.unwrap_or(0),
                place.unwrap_or(0)
            )),
            universe,
            place,
        ),
        None => (None, None, None),
    };
    let changed = current.target_generation != generation
        || current.target_universe_id != universe
        || current.target_place_id != place;
    current.target_generation = generation;
    current.target_universe_id = universe;
    current.target_place_id = place;
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_process_rejoin_and_late_game_ids_refresh_detection() {
        let mut state = AppStateDto::default();
        assert!(publish_game_identity(
            &mut state,
            42,
            Some((100, None, None))
        ));
        let loading = state.target_generation.clone();
        assert!(publish_game_identity(
            &mut state,
            42,
            Some((100, Some(1), Some(2)))
        ));
        assert_ne!(state.target_generation, loading);
        let joined = state.target_generation.clone();
        assert!(!publish_game_identity(
            &mut state,
            42,
            Some((100, Some(1), Some(2)))
        ));
        assert!(publish_game_identity(
            &mut state,
            42,
            Some((200, Some(1), Some(2)))
        ));
        assert_ne!(state.target_generation, joined);
        assert!(publish_game_identity(
            &mut state,
            42,
            Some((200, Some(3), Some(4)))
        ));
        assert_eq!(state.target_universe_id, Some(3));
        assert!(publish_game_identity(&mut state, 42, None));
        assert_eq!(state.target_generation, None);
        assert_eq!(state.target_place_id, None);
    }
}
