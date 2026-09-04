use super::*;

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::games::game_observer::{GameObserverProvenance, GameObserverStart};

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_requests(
    app: &AppHandle,
    state: &SharedState,
    auth: &AuthControl,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    requests: &Receiver<RuntimeRequest>,
    workspace: &RwLock<Option<WorkspaceSnapshot>>,
    attach_enabled: &mut bool,
    feature_keys: &mut FeatureKeys,
    renderer: &mut Option<PresentationWorker>,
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
                let cleanup_error = cleanup_profile(app, session, active_game, renderer);
                *session = None;
                *workspace.write() = None;
                *attach_enabled = true;
                state.update(|current| {
                    current.connection = ConnectionStatus::Searching;
                    clear_target_state(current);
                    current.profile_status = if cleanup_error.is_some() {
                        ProfileStatus::Error
                    } else {
                        ProfileStatus::Idle
                    };
                    current.profile_error = cleanup_error.clone();
                });
                emit(app, state);
                let _ = reply.send(cleanup_error.map_or(Ok(()), Err));
            }
            RuntimeRequest::Eject(reply) => {
                let cleanup_error = cleanup_profile(app, session, active_game, renderer);
                *session = None;
                *workspace.write() = None;
                *attach_enabled = false;
                *feature_keys = FeatureKeys::default();
                state.update(|current| {
                    current.connection = ConnectionStatus::Stopped;
                    clear_target_state(current);
                    current.profile_status = if cleanup_error.is_some() {
                        ProfileStatus::Error
                    } else {
                        ProfileStatus::Idle
                    };
                    current.profile_error = cleanup_error.clone();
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
            RuntimeRequest::StartObserver(request, reply) => {
                let result = auth.require_active().and_then(|_| {
                    let session = session
                        .as_ref()
                        .ok_or_else(|| "game observer requires an attached target".to_string())?;
                    let game = active_game
                        .as_mut()
                        .ok_or_else(|| "game observer requires an active game".to_string())?;
                    let start = observer_start(state, auth, session, game.profile(), request)?;
                    game.start_observer(start)
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::StopObserver(reply) => {
                let result = auth.require_active().and_then(|_| {
                    active_game
                        .as_mut()
                        .ok_or_else(|| "game observer requires an active game".to_string())?
                        .stop_observer()
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::ObserverStatus(reply) => {
                let result = auth.require_active().and_then(|_| {
                    active_game
                        .as_ref()
                        .ok_or_else(|| "game observer requires an active game".to_string())?
                        .observer_status()
                });
                let _ = reply.send(result);
            }
        }
    }
}

fn observer_start(
    state: &SharedState,
    auth: &AuthControl,
    session: &EngineSession,
    profile: GameProfile,
    request: GameObserverStartDto,
) -> Result<GameObserverStart, String> {
    let current = state.snapshot();
    let process = &session.process;
    let target_matches = current.connection == ConnectionStatus::Attached
        && current.target_identity_verified
        && current.target_pid == Some(process.pid)
        && current.target_version.as_deref() == Some(process.version.as_str())
        && current
            .target_path
            .as_deref()
            .is_some_and(|path| path.eq_ignore_ascii_case(&process.executable_path))
        && current.selected_game == Some(profile)
        && process.is_alive();
    if !target_matches {
        return Err("game observer target provenance is unavailable".to_string());
    }
    let (universe_id, place_id) = session.game_identity();
    if current.target_universe_id != universe_id || current.target_place_id != place_id {
        return Err("game observer target provenance is stale".to_string());
    }
    let target_path = Path::new(&process.executable_path);
    let target_executable = target_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "game observer target executable is unavailable".to_string())?
        .to_string();
    let target_sha256 = file_sha256(target_path)?;
    if !process.is_alive() {
        return Err("game observer target changed during provenance capture".to_string());
    }
    auth.require_active()?;
    let auth = auth.snapshot();
    let auth_build_id = auth
        .build_id
        .ok_or_else(|| "game observer authentication provenance is unavailable".to_string())?;
    let auth_generation = auth
        .generation
        .ok_or_else(|| "game observer authentication provenance is unavailable".to_string())?;
    let workspace_root = std::env::current_dir()
        .map_err(|_| "game observer workspace is unavailable".to_string())?;
    Ok(GameObserverStart {
        request,
        workspace_root,
        provenance: GameObserverProvenance {
            target_pid: process.pid,
            target_version: process.version.clone(),
            target_executable,
            target_sha256,
            target_identity_verified: true,
            universe_id,
            place_id,
            auth_active: true,
            auth_build_id,
            auth_generation,
        },
    })
}

fn file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|_| "game observer target executable could not be opened".to_string())?;
    let mut hash = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|_| "game observer target executable could not be read".to_string())?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn clear_target_state(current: &mut AppStateDto) {
    current.target_pid = None;
    current.target_version = None;
    current.target_path = None;
    current.target_identity_verified = false;
    current.target_universe_id = None;
    current.target_place_id = None;
    current.selected_game = None;
    current.error = None;
}

pub(crate) fn cleanup_profile(
    app: &AppHandle,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    renderer: &mut Option<PresentationWorker>,
) -> Option<String> {
    let mut cleanup_error = session.as_mut().and_then(|active| {
        let visual_error = crate::games::game_runtime::restore_game_modifiers(active_game, active).err();
        active.clear_universal_input();
        let home_error = active.clear_home_player_actions().err();
        let player_mods = active.restore_player_mods();
        let _ = app.emit("app://player-mods-state", &player_mods);
        let fastflags = active.restore_fastflags();
        let _ = app.emit("app://fastflags-state", &fastflags);
        let error = visual_error
            .or(home_error)
            .or(player_mods.last_error)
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
    if let Err(error) = crate::games::game_runtime::deactivate(active_game)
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
    attach_enabled: &mut bool,
    renderer: &mut Option<PresentationWorker>,
) {
    let cleanup_error = cleanup_profile(app, session, active_game, renderer);
    *session = None;
    *workspace.write() = None;
    *attach_enabled = false;
    state.update(|current| {
        current.connection = ConnectionStatus::Stopped;
        clear_target_state(current);
        current.profile_status = if cleanup_error.is_some() {
            ProfileStatus::Error
        } else {
            ProfileStatus::Idle
        };
        current.profile_error = cleanup_error;
    });
    emit(app, state);
}
