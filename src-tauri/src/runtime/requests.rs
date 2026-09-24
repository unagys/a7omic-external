use super::*;

pub(crate) fn combat_poll_interval(
    cadence: RuntimeCadence,
    combat_active: bool,
    real_ball: bool,
    local_target: bool,
    ball_tti_ms: Option<f32>,
) -> Duration {
    if !combat_active {
        return Duration::from_millis(16);
    }
    let ball_tti_ms = (real_ball || local_target).then_some(ball_tti_ms).flatten();
    cadence.control_interval(true, false, false, ball_tti_ms)
}

pub(crate) fn runtime_sleep_interval(
    cadence: RuntimeCadence,
    combat_active: bool,
    universal_busy: bool,
    recording: bool,
    ball_tti_ms: Option<f32>,
) -> Duration {
    (cadence.render_interval() / 2).min(cadence.control_interval(
        combat_active,
        universal_busy,
        recording,
        ball_tti_ms,
    ))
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
    renderer: &mut Option<PresentationWorker>,
    auto_parry_trace: &mut AutoParryTrace,
) {
    while let Ok(request) = requests.try_recv() {
        match request {
            RuntimeRequest::SetParryTrace(next, reply) => {
                if let Some(active) = session.as_mut() {
                    auto_parry_trace
                        .record_input(active.combat_input_diagnostics(), "diagnostics_control");
                }
                auto_parry_trace.write("diagnostics_stopped", "user_control", Instant::now(), true);
                let next = (*next).unwrap_or_else(|| auto_parry_trace.idle());
                let old = std::mem::replace(auto_parry_trace, next);
                let _ = reply.send((auto_parry_trace.status(), old));
            }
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
                    current.panic_stopped = false;
                });
                emit(app, state);

                if recorder.is_recording() {
                    let _ = recorder.stop(session.as_ref());
                    let _ = app.emit("app://recorder-state", recorder.state());
                }

                auto_parry_trace.release_input(session, "profile_changed");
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
                auto_parry_trace.release_input(session, "rescan");
                let cleanup_error = cleanup_profile(app, session, active_game, renderer);
                *session = None;
                *workspace.write() = None;
                *attach_enabled = true;
                state.update(|current| {
                    current.connection = ConnectionStatus::Searching;
                    current.panic_stopped = false;
                    current.target_pid = None;
                    current.target_generation = None;
                    current.target_version = None;
                    current.target_path = None;
                    current.target_identity_verified = false;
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
                auto_parry_trace.release_input(session, "eject");
                let cleanup_error = cleanup_profile(app, session, active_game, renderer);
                *session = None;
                *workspace.write() = None;
                *attach_enabled = false;
                *feature_keys = FeatureKeys::default();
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
            RuntimeRequest::HomeSnapshot(reply) => {
                let result = auth.require_active().and_then(|_| {
                    session
                        .as_mut()
                        .ok_or_else(|| "game is not attached".to_string())
                        .map(EngineSession::home_snapshot)
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::HomePlayerAction(action, player, enabled, reply) => {
                let result = auth.require_active().and_then(|_| {
                    session
                        .as_mut()
                        .ok_or_else(|| "game is not attached".to_string())
                        .and_then(|session| session.set_home_player_action(action, player, enabled))
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::ExplorerState(request, reply) => {
                let result = auth.require_active().and_then(|_| {
                    session
                        .as_ref()
                        .ok_or_else(|| "game is not attached".to_string())
                        .map(|session| session.explorer_state(&request))
                });
                let _ = reply.send(result);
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
    renderer: &mut Option<PresentationWorker>,
) -> Option<String> {
    let mut cleanup_error = session.as_mut().and_then(|active| {
        active.clear_combat_input();
        active.clear_universal_input();
        let home_error = active.clear_home_player_actions().err();
        let player_mods = active.restore_player_mods();
        let _ = app.emit("app://player-mods-state", &player_mods);
        let fastflags = active.restore_fastflags();
        let _ = app.emit("app://fastflags-state", &fastflags);
        let violence_district_error = active.restore_violence_district().err();
        let error = home_error
            .or(player_mods.last_error)
            .or(violence_district_error)
            .or_else(|| {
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
        && let Err(error) = renderer.clear()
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
    renderer: &mut Option<PresentationWorker>,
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
        current.panic_stopped = false;
        current.target_pid = None;
        current.target_generation = None;
        current.target_version = None;
        current.target_path = None;
        current.target_identity_verified = false;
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
