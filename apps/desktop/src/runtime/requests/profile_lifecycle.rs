use super::*;

pub(crate) fn cleanup_profile(
    app: &AppHandle,
    state: &SharedState,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    renderer: &mut Option<PresentationWorker>,
) -> Option<String> {

    let mut cleanup_error = session.as_mut().and_then(|active| {

        let restored: Result<Option<String>, String> = (|| {

            active.require_current_target()?;
            active.clear_combat_input();
            let universal_error = active.clear_universal_input().err();
            if universal_error.is_some() {

                let _ = app.emit("app://universal-state", &active.universal.state);

            }

            active.require_current_target()?;
            let home_error = active.clear_home_player_actions().err();
            active.require_current_target()?;
            let player_mods = active.restore_player_mods();
            publish_avatar(app, state, &player_mods.avatar_visuals);
            let _ = app.emit("app://player-mods-state", &player_mods);

            active.require_current_target()?;
            let fastflags = active.restore_fastflags();
            let _ = app.emit("app://fastflags-state", &fastflags);
            active.require_current_target()?;
            let violence_district_error = active.restore_violence_district().err();

            let error = universal_error
                .or(home_error)
                .or(player_mods.last_error)
                .or(violence_district_error)
                .or_else(|| {
                    (fastflags.rollback_status == "failed").then(|| {
                        fastflags.last_error.unwrap_or_else(|| "FastFlag rollback failed".to_string())
                    })
                });

            if error.is_none() {

                active.reset_profile_state();

            } else {

                active.suspend_target();

            }
            Ok(error)

        })();
        match restored {

            Ok(error) => error,
            Err(error) => {

                active.suspend_target();
                state.update(|current| {

                    if current.target_generation.as_deref() == Some(active.target_generation()) {

                        publish_game_identity(current, None);

                    }

                });
                // detach may discard skipped leases; never restore them through a stale owner.
                Some(format!("profile rollback skipped because target ownership is unavailable: {error}"))

            }

        }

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

    let cleanup_error = cleanup_profile(app, state, session, active_game, renderer);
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
