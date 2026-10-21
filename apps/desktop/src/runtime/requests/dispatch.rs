use super::*;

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

            RuntimeRequest::AvatarTarget(generation, reply) => {

                let result = super::target::avatar_target(app, state, auth, session.as_ref(), generation);
                let _ = reply.send(result);

            }

            RuntimeRequest::ExternalLuaVmTarget(generation, reply) => {

                let result = super::target::luavm_target(app, state, auth, session.as_ref(), generation);
                let _ = reply.send(result);

            }

            #[cfg(debug_assertions)]
            RuntimeRequest::SofDiagnostics(reply) => {

                let result = auth.require_active().and_then(|_| {

                    let active = session.as_ref().ok_or("game is not attached")?;
                    require_session_target(app, state, active)?;
                    Ok(crate::games::bladeball::diagnostics::sof(
                        &active.ball_telemetry,
                        active.process.pid,
                        active.target_generation(),
                        super::super::trace::input_pause_remaining_ms,
                    ))

                });
                let _ = reply.send(result);

            }
            #[cfg(debug_assertions)]
            RuntimeRequest::PauseCombatInput(pid, generation, duration_ms, reply) => {

                let result = auth.require_active().and_then(|_| {

                    let active = session.as_ref().ok_or("game is not attached")?;
                    require_session_target(app, state, active)?;
                    if active.process.pid != pid || active.target_generation() != generation {
                        return Err("input pause belongs to an old Roblox session".to_string());
                    }
                    if !state.read(|current| crate::games::bladeball::diagnostics::input_pause_allowed(
                        &current.connection,
                        current.target_identity_verified,
                        &current.profile_status,
                        current.selected_game,
                        current.menu_open,
                    )) {
                        return Err("input pause requires the active Blade Ball session".to_string());
                    }
                    super::super::trace::pause_input(duration_ms)

                });
                let _ = reply.send(result);

            }

            RuntimeRequest::SetParryTrace(next, reply) => {

                if let Some(active) = session.as_mut() {
                    auto_parry_trace.record_input(active.combat_input_diagnostics(), "diagnostics_control");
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
                let restore_error = cleanup_profile(app, state, session, active_game, renderer);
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

                    let next_game = profile.map(crate::games::registry::create).transpose().and_then(|mut game| {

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
                    let target_generation = session.as_mut().map(|active| {

                        active.rotate_target_generation();
                        active.target_generation().to_string()

                    });

                    state.update(|current| {

                        current.selected_game = profile;
                        current.target_generation = target_generation;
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
                let cleanup_error = cleanup_profile(app, state, session, active_game, renderer);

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
                let cleanup_error = cleanup_profile(app, state, session, active_game, renderer);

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
                    session.as_mut().ok_or_else(|| "game is not attached".to_string()).and_then(|session| {

                        require_session_target(app, state, session)?;
                        Ok(session.home_snapshot())

                    })
                });
                let _ = reply.send(result);

            }
            RuntimeRequest::HomePlayerAction(action, player, enabled, reply) => {

                let result = auth.require_active().and_then(|_| {

                    state.read(|current| {
                        require_target(current.target_generation.as_deref(), &player.target_generation)
                    })?;

                    session.as_mut().ok_or_else(|| "game is not attached".to_string()).and_then(|session| {

                        require_session_target(app, state, session)?;
                        session.set_home_player_action(action, player, enabled)

                    })

                });
                let _ = reply.send(result);

            }
            RuntimeRequest::ExplorerState(request, reply) => {

                let result = auth.require_active().and_then(|_| {
                    session.as_ref().ok_or_else(|| "game is not attached".to_string()).and_then(|session| {

                        require_session_target(app, state, session)?;
                        Ok(session.explorer_state(&request))

                    })
                });
                let _ = reply.send(result);

            }
            RuntimeRequest::ScanWorkspace(reply) => {

                let result = auth.require_active().and_then(|_| {
                    session
                        .as_ref()
                        .ok_or_else(|| "game is not attached".to_string())
                        .and_then(|session| {

                            require_session_target(app, state, session)?;
                            session.scan_workspace()

                        })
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
                    session.as_ref().ok_or_else(|| "game is not attached".to_string()).and_then(|session| {

                        require_session_target(app, state, session)?;
                        recorder.start(session)

                    })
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
