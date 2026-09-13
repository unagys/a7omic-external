use super::*;

#[path = "requests/__cleanup.rs"]
mod __cleanup;
#[path = "requests/__observer.rs"]
mod __observer;

pub(super) use __cleanup::{
    begin_cleanup_receipt, cleanup_profile, disconnect_runtime, finish_cleanup,
};
use __observer::observer_start;

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_requests(
    app: &AppHandle,
    state: &SharedState,
    auth: &AuthControl,
    auth_service: &AuthService,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    pending: &mut Option<PendingTransition>,
    requests: &Receiver<RuntimeRequest>,
    workspace: &RwLock<Option<WorkspaceSnapshot>>,
    attach_enabled: &mut bool,
    profile_stopped: &mut bool,
    feature_keys: &mut FeatureKeys,
    renderer: &mut Option<PresentationWorker>,
) {
    poll_transition(
        app,
        state,
        auth,
        pending,
        session,
        active_game,
        workspace,
        attach_enabled,
        profile_stopped,
        feature_keys,
        renderer,
    );
    while let Ok(request) = requests.try_recv() {
        match request {
            RuntimeRequest::SelectProfile(profile, deadline, reply) => {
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
                if pending.is_some() || state.is_cancelled() || Instant::now() >= deadline {
                    let _ = reply.send(Err("game profile switch is unavailable".to_string()));
                    continue;
                }
                *profile_stopped = true;
                *attach_enabled = false;
                state.update(|current| current.panic_stopped = false);
                begin_transition(
                    app,
                    state,
                    pending,
                    TransitionAction::Select(profile, Some(reply)),
                    Some(deadline),
                    None,
                );
                break;
            }
            RuntimeRequest::Rescan(deadline, reply) => {
                if let Err(error) = auth.require_active() {
                    let _ = reply.send(Err(error));
                    continue;
                }
                if pending.is_some() || state.is_cancelled() || Instant::now() >= deadline {
                    let _ = reply.send(Err("game rescan is unavailable".to_string()));
                    continue;
                }
                *profile_stopped = true;
                *attach_enabled = false;
                state.update(|current| current.panic_stopped = false);
                begin_transition(
                    app,
                    state,
                    pending,
                    TransitionAction::Detach(true, Some(reply)),
                    Some(deadline),
                    None,
                );
                break;
            }
            RuntimeRequest::Eject(deadline, reply) => {
                if pending.is_some() || state.is_cancelled() || Instant::now() >= deadline {
                    let _ = reply.send(Err("game eject is unavailable".to_string()));
                    continue;
                }
                *profile_stopped = true;
                *attach_enabled = false;
                begin_transition(
                    app,
                    state,
                    pending,
                    TransitionAction::Detach(false, Some(reply)),
                    Some(deadline),
                    None,
                );
                break;
            }
            RuntimeRequest::PanicStop(reply) => {
                *profile_stopped = true;
                *attach_enabled = false;
                begin_transition(
                    app,
                    state,
                    pending,
                    TransitionAction::Panic(Some(reply)),
                    None,
                    None,
                );
                break;
            }
            RuntimeRequest::Macro(action, generation, deadline, reply) => {
                let result = (|| {
                    if Instant::now() >= deadline
                        || state
                            .read(|current| current.target_generation.as_ref() != Some(&generation))
                    {
                        return Err("macro action expired or the target changed".to_string());
                    }
                    if matches!(
                        action,
                        crate::games::universal::engine::MacroAction::Record
                            | crate::games::universal::engine::MacroAction::Play
                    ) {
                        auth.require_active()?;
                        require_runtime_writes(state, pending, *profile_stopped, session.as_ref())?;
                        if state.read(|current| {
                            current.settings.universal.utilities.freecam.binding.enabled
                        }) {
                            return Err(
                                "turn off Freecam before recording or playing a macro".to_string()
                            );
                        }
                        if !active_game
                            .as_ref()
                            .is_some_and(|game| game.capabilities().universal_tools)
                        {
                            return Err(
                                "macro recording requires the Universal profile".to_string()
                            );
                        }
                    }
                    let excluded = state.read(|current| {
                        let keys = &current.settings.application.preferences.keybinds;
                        [keys.menu_keybind, keys.panic_keybind]
                    });
                    session
                        .as_mut()
                        .ok_or_else(|| "game is not attached".to_string())?
                        .macro_action(action, excluded)
                })();
                let _ = reply.send(result);
            }
            RuntimeRequest::HomeSnapshot(reply) => {
                let result = auth.require_active().and_then(|_| {
                    if *profile_stopped || pending.is_some() {
                        return Err(
                            "runtime is stopped; select a profile or retry cleanup".to_string()
                        );
                    }
                    session
                        .as_mut()
                        .ok_or_else(|| "game is not attached".to_string())
                        .map(EngineSession::home_snapshot)
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::CameraTeleport(ticket, generation, deadline, reply) => {
                let result = auth.require_active().and_then(|_| {
                    require_runtime_writes(state, pending, *profile_stopped, session.as_ref())?;
                    if Instant::now() >= deadline
                        || state
                            .read(|current| current.target_generation.as_ref() != Some(&generation))
                    {
                        return Err("teleport request expired or the target changed".to_string());
                    }
                    let universal_active = active_game
                        .as_ref()
                        .is_some_and(|game| game.capabilities().universal_tools);
                    if !universal_active || !state.read(|current| current.menu_open) {
                        return Err(
                            "open Universal utilities before confirming a teleport".to_string()
                        );
                    }
                    session
                        .as_mut()
                        .ok_or_else(|| "game is not attached".to_string())?
                        .camera_teleport(ticket)
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::WaypointPosition(generation, deadline, reply) => {
                let result = auth.require_active().and_then(|_| {
                    if Instant::now() >= deadline
                        || state
                            .read(|current| current.target_generation.as_ref() != Some(&generation))
                    {
                        return Err("waypoint position expired or the target changed".to_string());
                    }
                    let universal_active = active_game
                        .as_ref()
                        .is_some_and(|game| game.capabilities().universal_tools);
                    if !universal_active || !state.read(|current| current.menu_open) {
                        return Err("open Universal utilities before saving a waypoint".to_string());
                    }
                    session
                        .as_ref()
                        .ok_or_else(|| "game is not attached".to_string())?
                        .waypoint_position()
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::WaypointTeleport(
                waypoint_id,
                place_id,
                position,
                ticket,
                generation,
                deadline,
                reply,
            ) => {
                let result = auth.require_active().and_then(|_| {
                    require_runtime_writes(state, pending, *profile_stopped, session.as_ref())?;
                    if Instant::now() >= deadline
                        || state
                            .read(|current| current.target_generation.as_ref() != Some(&generation))
                    {
                        return Err("waypoint teleport expired or the target changed".to_string());
                    }
                    let universal_active = active_game
                        .as_ref()
                        .is_some_and(|game| game.capabilities().universal_tools);
                    if !universal_active || !state.read(|current| current.menu_open) {
                        return Err(
                            "open Universal utilities before confirming a waypoint teleport"
                                .to_string(),
                        );
                    }
                    let waypoint_current = state.read(|current| {
                        current
                            .settings
                            .universal
                            .utilities
                            .waypoints
                            .iter()
                            .any(|waypoint| {
                                waypoint.id == waypoint_id
                                    && waypoint.place_id == place_id
                                    && waypoint.position == position
                            })
                    });
                    if !waypoint_current {
                        return Err("waypoint changed; refresh the waypoint state".to_string());
                    }
                    session
                        .as_mut()
                        .ok_or_else(|| "game is not attached".to_string())?
                        .waypoint_teleport(waypoint_id, place_id, position, ticket)
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::HomePlayerAction(
                action,
                player,
                enabled,
                generation,
                deadline,
                reply,
            ) => {
                let result = auth.require_active().and_then(|_| {
                    if matches!(
                        action,
                        session::HomePlayerAction::Fling
                            | session::HomePlayerAction::Spectate
                            | session::HomePlayerAction::Teleport
                    ) {
                        require_runtime_writes(state, pending, *profile_stopped, session.as_ref())?;
                    }
                    if action == session::HomePlayerAction::Spectate
                        && enabled
                        && state.read(|current| {
                            current.settings.universal.utilities.freecam.binding.enabled
                        })
                    {
                        return Err("turn off Freecam before spectating".to_string());
                    }
                    if Instant::now() >= deadline
                        || state
                            .read(|current| current.target_generation.as_ref() != Some(&generation))
                    {
                        return Err("player action expired or the target changed".to_string());
                    }
                    session
                        .as_mut()
                        .ok_or_else(|| "game is not attached".to_string())
                        .and_then(|session| session.set_home_player_action(action, player, enabled))
                });
                if let Ok(actions) = &result {
                    let _ = app.emit("app://player-actions", &(&generation, actions));
                }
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
            RuntimeRequest::ExternalLuaVmTarget(generation, reply) => {
                let result = auth.require_active().and_then(|_| {
                    if *profile_stopped || pending.is_some() || state.is_cancelled() {
                        return Err(
                            "external LuaVM requires an attached active profile".to_string()
                        );
                    }
                    if state
                        .read(|current| current.target_generation.as_deref() != Some(&generation))
                    {
                        return Err(
                            "external LuaVM target changed; refresh the target generation"
                                .to_string(),
                        );
                    }
                    let session = session
                        .as_ref()
                        .ok_or_else(|| "game is not attached".to_string())?;
                    session.require_connection()?;
                    if session.addresses.data_model == 0 || session.addresses.workspace == 0 {
                        return Err(
                            "external LuaVM target roots are unavailable; reattach Roblox"
                                .to_string(),
                        );
                    }
                    let process = session
                        .process
                        .try_clone(true)
                        .map_err(|error| error.to_string())?;
                    Ok(ExternalLuaVmTarget::live(
                        process,
                        session.addresses.clone(),
                        auth.clone(),
                        auth_service.clone(),
                        state.clone(),
                        app.clone(),
                        generation,
                    ))
                });
                let _ = reply.send(result);
            }
            RuntimeRequest::StartObserver(request, reply) => {
                let result = auth.require_active().and_then(|_| {
                    require_runtime_writes(state, pending, *profile_stopped, session.as_ref())?;
                    let session = session
                        .as_mut()
                        .ok_or_else(|| "game observer requires an attached target".to_string())?;
                    let game = active_game
                        .as_mut()
                        .ok_or_else(|| "game observer requires an active game".to_string())?;
                    let start = observer_start(state, auth, session, game.profile(), request)?;
                    session.clear_universal_input(true)?;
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
    poll_transition(
        app,
        state,
        auth,
        pending,
        session,
        active_game,
        workspace,
        attach_enabled,
        profile_stopped,
        feature_keys,
        renderer,
    );
}

fn require_runtime_writes(
    state: &SharedState,
    pending: &Option<PendingTransition>,
    profile_stopped: bool,
    session: Option<&EngineSession>,
) -> Result<(), String> {
    if profile_stopped
        || pending.is_some()
        || state.is_cancelled()
        || !default_profile_allowed(state)
    {
        return Err("game runtime is stopping".to_string());
    }
    session
        .ok_or_else(|| "game is not attached".to_string())?
        .require_connection()
}

pub(super) fn clear_target_state(current: &mut AppStateDto) {
    current.target_pid = None;
    current.target_generation = None;
    current.target_version = None;
    current.target_path = None;
    current.target_identity_verified = false;
    current.target_universe_id = None;
    current.target_place_id = None;
    clear_profile_state(current, None);
    current.error = None;
}

pub(super) fn clear_profile_state(current: &mut AppStateDto, error: Option<String>) {
    current.selected_game = None;
    current.profile_note = None;
    current.profile_status = if error.is_some() {
        ProfileStatus::Error
    } else {
        ProfileStatus::Idle
    };
    current.profile_error = error;
}

pub(super) fn set_cleanup_state(
    current: &mut AppStateDto,
    error: Option<String>,
    detached: ConnectionStatus,
) {
    if error.is_some() {
        current.connection = ConnectionStatus::Error;
        clear_profile_state(current, error);
    } else {
        clear_target_state(current);
        current.connection = detached;
    }
}

#[cfg(test)]
#[path = "__requests_tests.rs"]
mod tests;
