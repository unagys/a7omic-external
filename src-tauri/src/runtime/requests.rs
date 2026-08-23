use super::*;
use crate::shared::timing::__FAST_HEARTBEAT_INTERVAL;

pub(crate) fn combat_poll_interval(
    combat_active: bool,
    recording: bool,
    real_ball: bool,
    local_target: bool,
) -> Duration {
    let local_target_heartbeat = combat_active && local_target;
    let real_ball_heartbeat = combat_active && real_ball;
    let fallback_heartbeat = combat_active && !local_target && !real_ball;
    if local_target_heartbeat || real_ball_heartbeat || fallback_heartbeat || recording {
        __FAST_HEARTBEAT_INTERVAL
    } else {
        Duration::from_millis(16)
    }
}

pub(crate) fn runtime_sleep_interval(combat_active: bool, recording: bool) -> Duration {
    if combat_active || recording {
        __FAST_HEARTBEAT_INTERVAL
    } else {
        Duration::from_millis(4)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_requests(
    app: &AppHandle,
    state: &SharedState,
    auth: &AuthControl,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    requests: &Receiver<RuntimeRequest>,
    workspace: &RwLock<Option<WorkspaceSnapshot>>,
    recorder: &mut GameplayRecorder,
    attach_enabled: &mut bool,
    feature_keys: &mut FeatureKeys,
    renderer: &mut Option<OverlayRenderer>,
) {
    while let Ok(request) = requests.try_recv() {
        match request {
            RuntimeRequest::SelectProfile(profile, reply) => {
                if let Err(error) = auth.require_active() {
                    let _ = reply.send(Err(error));
                    continue;
                }
                if let Some(profile) = profile
                    && let Err(error) = crate::games::require_available(profile)
                {
                    let _ = reply.send(Err(error));
                    continue;
                }
                state.update(|current| {
                    current.profile_status = ProfileStatus::Switching;
                    current.profile_error = None;
                });
                emit(app, state);

                if recorder.is_recording() {
                    let _ = recorder.stop(session.as_ref());
                    let _ = app.emit("app://recorder-state", recorder.state());
                }

                let restore_error = cleanup_profile(app, session, active_game, renderer);
                *feature_keys = FeatureKeys::default();
                if profile.is_some() {
                    *attach_enabled = true;
                }

                let result = if let Some(error) = restore_error {
                    state.update(|current| {
                        current.selected_game = None;
                        current.profile_status = ProfileStatus::Error;
                        current.profile_error = Some(error.clone());
                    });
                    Err(error)
                } else {
                    let next_game = profile
                        .map(crate::games::registry::create)
                        .transpose()
                        .and_then(|mut game| {
                            if let Some(game) = game.as_mut() {
                                game.activate()?;
                            }
                            Ok(game)
                        });
                    let next_game = match next_game {
                        Ok(game) => game,
                        Err(error) => {
                            state.update(|current| {
                                current.selected_game = None;
                                current.profile_status = ProfileStatus::Error;
                                current.profile_error = Some(error.clone());
                            });
                            emit(app, state);
                            let _ = reply.send(Err(error));
                            continue;
                        }
                    };
                    *active_game = next_game;
                    state.update(|current| {
                        current.selected_game = profile;
                        current.profile_status = if profile.is_some() {
                            ProfileStatus::Active
                        } else {
                            ProfileStatus::Idle
                        };
                        current.profile_error = None;
                    });
                    Ok(state.snapshot())
                };
                emit(app, state);
                let _ = reply.send(result);
            }
            RuntimeRequest::Rescan(reply) => {
                if let Err(error) = auth.require_active() {
                    let _ = reply.send(Err(error));
                    continue;
                }
                if recorder.is_recording() {
                    let _ = recorder.stop(session.as_ref());
                    let _ = app.emit("app://recorder-state", recorder.state());
                }
                let cleanup_error = cleanup_profile(app, session, active_game, renderer);
                *session = None;
                *workspace.write() = None;
                *attach_enabled = true;
                state.update(|current| {
                    current.connection = ConnectionStatus::Searching;
                    current.target_pid = None;
                    current.target_version = None;
                    current.target_universe_id = None;
                    current.target_place_id = None;
                    current.selected_game = None;
                    current.profile_status = if cleanup_error.is_some() {
                        ProfileStatus::Error
                    } else {
                        ProfileStatus::Idle
                    };
                    current.profile_error = cleanup_error.clone();
                    current.error = None;
                });
                emit(app, state);
                let _ = reply.send(cleanup_error.map_or(Ok(()), Err));
            }
            RuntimeRequest::Eject(reply) => {
                if recorder.is_recording() {
                    let _ = recorder.stop(session.as_ref());
                    let _ = app.emit("app://recorder-state", recorder.state());
                }
                let cleanup_error = cleanup_profile(app, session, active_game, renderer);
                *session = None;
                *workspace.write() = None;
                *attach_enabled = false;
                *feature_keys = FeatureKeys::default();
                state.update(|current| {
                    current.connection = ConnectionStatus::Stopped;
                    current.target_pid = None;
                    current.target_version = None;
                    current.target_universe_id = None;
                    current.target_place_id = None;
                    current.selected_game = None;
                    current.profile_status = if cleanup_error.is_some() {
                        ProfileStatus::Error
                    } else {
                        ProfileStatus::Idle
                    };
                    current.profile_error = cleanup_error.clone();
                    current.error = None;
                });
                emit(app, state);
                let _ = reply.send(cleanup_error.map_or(Ok(()), Err));
            }
            RuntimeRequest::ScanWorkspace(reply) => {
                let result = auth.require_active().and_then(|_| {
                    session
                        .as_ref()
                        .ok_or_else(|| "game is not attached".to_string())
                        .and_then(EngineSession::scan_workspace)
                        .map(|snapshot| {
                            let summary = snapshot.summary.clone();
                            *workspace.write() = Some(snapshot);
                            summary
                        })
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::StartRecording(reply) => {
                let result = auth.require_active().and_then(|_| {
                    session
                        .as_ref()
                        .ok_or_else(|| "game is not attached".to_string())
                        .and_then(|session| recorder.start(session))
                });
                if let Err(error) = &result {
                    recorder.set_error(error.clone());
                }
                let _ = app.emit("app://recorder-state", recorder.state());
                let _ = reply.send(result);
            }
            RuntimeRequest::StopRecording(reply) => {
                let result = recorder.stop(session.as_ref());
                let _ = app.emit("app://recorder-state", recorder.state());
                let _ = reply.send(result);
            }
            RuntimeRequest::GetRecorderState(reply) => {
                let _ = reply.send(recorder.state());
            }
        }
    }
}

pub(crate) fn cleanup_profile(
    app: &AppHandle,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    renderer: &mut Option<OverlayRenderer>,
) -> Option<String> {
    let mut cleanup_error = session.as_mut().and_then(|active| {
        active.clear_combat_input();
        active.clear_universal_input();
        let player_mods = active.restore_player_mods();
        let _ = app.emit("app://player-mods-state", &player_mods);
        let fastflags = active.restore_fastflags();
        let _ = app.emit("app://fastflags-state", &fastflags);
        let error = player_mods.last_error.or_else(|| {
            (fastflags.rollback_status == "failed").then(|| {
                fastflags
                    .last_error
                    .unwrap_or_else(|| "FastFlag rollback failed".to_string())
            })
        });
        active.reset_profile_state();
        error
    });
    if let Err(error) = crate::games::runtime::deactivate(active_game)
        && cleanup_error.is_none()
    {
        cleanup_error = Some(error);
    }
    if let Some(renderer) = renderer.as_mut()
        && let Err(error) = renderer.render(&RenderFrame::default())
        && cleanup_error.is_none()
    {
        cleanup_error = Some(format!("overlay clear failed: {error}"));
    }
    cleanup_error
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn disconnect_runtime(
    app: &AppHandle,
    state: &SharedState,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    workspace: &RwLock<Option<WorkspaceSnapshot>>,
    recorder: &mut GameplayRecorder,
    attach_enabled: &mut bool,
    renderer: &mut Option<OverlayRenderer>,
) {
    if recorder.is_recording() {
        let _ = recorder.stop(session.as_ref());
        let _ = app.emit("app://recorder-state", recorder.state());
    }
    let cleanup_error = cleanup_profile(app, session, active_game, renderer);
    *session = None;
    *workspace.write() = None;
    *attach_enabled = false;
    state.update(|current| {
        current.connection = ConnectionStatus::Stopped;
        current.target_pid = None;
        current.target_version = None;
        current.target_universe_id = None;
        current.target_place_id = None;
        current.selected_game = None;
        current.profile_status = if cleanup_error.is_some() {
            ProfileStatus::Error
        } else {
            ProfileStatus::Idle
        };
        current.profile_error = cleanup_error;
        current.error = None;
    });
    emit(app, state);
}
