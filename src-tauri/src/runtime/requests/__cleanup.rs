use super::*;

pub(crate) fn begin_cleanup_receipt(state: &SharedState, reason: &str) {

    state.update(|current| {
        current.cleanup_receipt = CleanupReceiptDto {
            sequence: current.cleanup_receipt.sequence.saturating_add(1),
            reason: reason.to_string(),
            status: CleanupStatus::Pending,
            pending: vec!["game input".to_string(), "Universal input".to_string()],
            errors: Vec::new(),
        };
    });

}

pub(crate) fn cleanup_profile(
    app: &AppHandle,
    state: &SharedState,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    renderer: &mut Option<PresentationWorker>,
) -> Result<bool, String> {

    let mut errors = Vec::new();
    if let Some(active) = session.as_mut() {
        let verified = active.process.is_alive();
        if verified {
            collect(&mut errors, "Freecam", active.stop_freecam());
            collect(
                &mut errors,
                "Modifiers",
                crate::games::game_runtime::restore_game_modifiers(active_game, active),
            );
            collect(
                &mut errors,
                "Universal input",
                active.clear_universal_input(true),
            );
            collect(&mut errors, "Home", active.clear_home_player_actions());
            let player_mods = active.restore_player_mods();
            emit_player_mods(app, &player_mods);
            if let Some(error) = player_mods.last_error {
                errors.push(format!("Player mods: {error}"));
            }
            let fastflags = active.restore_fastflags();
            let _ = app.emit("app://fastflags-state", &fastflags);
            if fastflags.rollback_status == "failed" {
                errors.push(format!(
                    "FastFlags: {}",
                    fastflags.last_error.as_deref().unwrap_or("rollback failed"),
                ));
            }
        } else {
            collect(&mut errors, "Universal input", active.stop_session_tools());
            if let Err(error) = crate::platform::raw_input::stop() {
                errors.push(format!("Raw input: {error}"));
            }
            active.universal.clear_input();
        }
        collect(
            &mut errors,
            "Input",
            crate::games::game_runtime::GameModifierHost::release_input(active),
        );
    }
    let cleanup_error = finish_cleanup(active_game, errors.clone(), || {
        if let Some(active) = session.as_mut() {
            active.reset_profile_state();
        }
    });
    if errors.is_empty()
        && let Some(error) = cleanup_error.as_ref()
    {
        errors.push(error.clone());
    }
    let mut pending = Vec::new();
    let overlay_ready = match renderer.as_mut() {
        Some(renderer) => match renderer.clear() {
            Ok(ready) => {
                if !ready {
                    pending.push("Overlay".to_string());
                }
                ready
            }
            Err(error) => {
                pending.push("Overlay".to_string());
                errors.push(format!("Overlay: {error}"));
                false
            }
        },
        None => true,
    };
    for label in errors
        .iter()
        .filter_map(|error| error.split_once(':').map(|(label, _)| label.to_string()))
    {
        if !pending.contains(&label) {
            pending.push(label);
        }
    }
    if !errors.is_empty()
        && active_game.is_some()
        && !pending.iter().any(|label| label == "Profile")
    {
        pending.push("Profile".to_string());
    }
    let error = (!errors.is_empty()).then(|| errors.join(" | "));
    state.update(|current| {
        current.cleanup_receipt.pending = pending;
        current.cleanup_receipt.errors.clone_from(&errors);
        current.cleanup_receipt.status = if error.is_some() {
            CleanupStatus::Failed
        } else if !overlay_ready {
            CleanupStatus::Pending
        } else {
            CleanupStatus::Succeeded
        };
    });
    error.map_or(Ok(overlay_ready), Err)

}

fn collect(errors: &mut Vec<String>, label: &str, result: Result<(), String>) {

    if let Err(error) = result {
        errors.push(format!("{label}: {error}"));
    }

}

pub(crate) fn finish_cleanup(
    active_game: &mut Option<Box<dyn GameRuntime>>,
    mut errors: Vec<String>,
    reset: impl FnOnce(),
) -> Option<String> {

    if errors.is_empty()
        && let Err(error) = crate::games::game_runtime::deactivate(active_game)
    {
        errors.push(format!("Profile: {error}"));
    }
    if errors.is_empty() {
        reset();
        None
    } else {
        Some(errors.join(" | "))
    }

}

#[allow(clippy::too_many_arguments)]
pub(crate) fn disconnect_runtime(
    app: &AppHandle,
    state: &SharedState,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    workspace: &RwLock<Option<WorkspaceSnapshot>>,
    attach_enabled: &mut bool,
    profile_stopped: &mut bool,
    renderer: &mut Option<PresentationWorker>,
) {

    let already_stopped = *profile_stopped;
    *profile_stopped = true;
    *attach_enabled = false;
    begin_cleanup_receipt(state, "auth_loss");
    let cleanup_error = cleanup_profile(app, state, session, active_game, renderer).err();
    if cleanup_error.is_none() {
        *session = None;
        *workspace.write() = None;
        *profile_stopped = already_stopped;
    }
    state.update(|current| {
        set_cleanup_state(current, cleanup_error, ConnectionStatus::Stopped);
    });
    emit(app, state);

}
