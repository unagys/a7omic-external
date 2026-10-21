use super::*;

pub(super) enum TransitionAction {
    Select(Option<GameProfile>, Option<Sender<Result<AppStateDto, String>>>),
    Detach(bool, Option<Sender<Result<(), String>>>),
    Panic(Option<Sender<Result<AppStateDto, String>>>),
    Failed,
}

pub(super) struct PendingTransition {
    action: TransitionAction,
    deadline: Option<Instant>,
    error: Option<String>,
    cleanup_error: Option<String>,
    terminal_cleanup_error: Option<String>,
}

fn transition_reason(action: &TransitionAction, cancelled: bool) -> &'static str {

    match action {

        TransitionAction::Panic(_) => "panic",
        TransitionAction::Select(..) => "profile_switch",
        TransitionAction::Detach(..) if cancelled => "unload",
        TransitionAction::Detach(true, _) => "reconnect",
        TransitionAction::Detach(false, _) => "detach",
        TransitionAction::Failed => "runtime_error",

    }

}

impl PendingTransition {
    fn finish_receipt(&self, receipt: &mut CleanupReceiptDto) {

        receipt.pending.clear();
        for error in [self.cleanup_error.as_ref(), self.terminal_cleanup_error.as_ref()].into_iter().flatten() {
            if !receipt.errors.contains(error) {
                receipt.errors.push(error.clone());
            }
        }
        receipt.status = if self.cleanup_error.is_some() || self.terminal_cleanup_error.is_some() {
            CleanupStatus::Failed
        } else {
            CleanupStatus::Succeeded
        };

    }

    fn fail(&mut self, error: String) {

        self.terminal_cleanup_error.get_or_insert_with(|| error.clone());
        self.stop(error);

    }

    fn restoration_failed(&mut self, error: String) {

        self.cleanup_error = Some(error.clone());
        self.stop(error);

    }

    fn record_restoration_result(&mut self, result: &Result<bool, String>) {

        match result {

            Ok(_) => self.cleanup_error = None,
            Err(error) => self.restoration_failed(error.clone()),

        }

    }

    fn stop(&mut self, error: String) {

        match &mut self.action {

            TransitionAction::Select(_, reply) => {

                if let Some(reply) = reply.take() {
                    let _ = reply.send(Err(error.clone()));
                }
                self.action = TransitionAction::Failed;

            }
            TransitionAction::Detach(_, reply) => {
                if let Some(reply) = reply.take() {
                    let _ = reply.send(Err(error.clone()));
                }
            }
            TransitionAction::Panic(reply) => {
                if let Some(reply) = reply.take() {
                    let _ = reply.send(Err(error.clone()));
                }
            }
            TransitionAction::Failed => {}

        }
        self.deadline = None;
        self.error.get_or_insert(error);

    }

    fn expire(&mut self, now: Instant) {

        if self.deadline.is_some_and(|deadline| now >= deadline) {
            self.fail("game input release timed out".to_string());
        }

    }
}

pub(super) fn begin_transition(
    app: &AppHandle,
    state: &SharedState,
    pending: &mut Option<PendingTransition>,
    action: TransitionAction,
    deadline: Option<Instant>,
    error: Option<String>,
) {

    crate::services::input::output::set_input_blocked(true);
    state.set_game_input_captured(true);
    if let Some(previous) = pending.as_mut() {
        previous.fail("game transition was cancelled".to_string());
    }
    let reason = transition_reason(&action, state.is_cancelled());
    let output_error = error.clone();
    state.update(|current| {

        current.cleanup_receipt = CleanupReceiptDto {
            sequence: current.cleanup_receipt.sequence.saturating_add(1),
            reason: reason.to_string(),
            status: CleanupStatus::Pending,
            pending: vec!["game input".to_string(), "Universal input".to_string()],
            // the disconnect cause is not a failed cleanup operation.
            errors: Vec::new(),
        };
        if matches!(&action, TransitionAction::Panic(_)) {

            current.panic_stopped = true;
            current.menu_open = true;

        }
        current.selected_game = None;
        current.target_generation = None;
        current.profile_status = if error.is_some() {
            ProfileStatus::Error
        } else {
            ProfileStatus::Switching
        };
        current.profile_error = error.clone();

    });
    *pending = Some(PendingTransition {
        action,
        deadline,
        error,
        cleanup_error: None,
        terminal_cleanup_error: None,
    });
    emit(app, state);
    crate::diagnostics::record_output(
        app,
        if output_error.is_some() {
            OutputLevel::Warning
        } else {
            OutputLevel::Info
        },
        "runtime",
        output_error
            .as_deref()
            .map(|error| format!("{reason} started: {error}"))
            .unwrap_or_else(|| format!("{reason} started")),
    );

}

#[allow(clippy::too_many_arguments)]
pub(super) fn poll_transition(
    app: &AppHandle,
    state: &SharedState,
    auth: &AuthControl,
    pending: &mut Option<PendingTransition>,
    session: &mut Option<EngineSession>,
    active_game: &mut Option<Box<dyn GameRuntime>>,
    workspace: &RwLock<Option<WorkspaceSnapshot>>,
    attach_enabled: &mut bool,
    profile_stopped: &mut bool,
    feature_keys: &mut FeatureKeys,
    renderer: &mut Option<PresentationWorker>,
) {

    let Some(transition) = pending.as_mut() else {
        return;
    };
    transition.expire(Instant::now());
    let game_ready = active_game.as_mut().map_or(Ok(true), |game| game.quiesce_input());
    let session_ready = session.as_mut().map_or(Ok(()), quiesce_session);
    let ready = matches!(game_ready, Ok(true)) && session_ready.is_ok();
    let mut input_pending = Vec::new();
    if !matches!(game_ready, Ok(true)) {
        input_pending.push("game input".to_string());
    }
    if session_ready.is_err() {
        input_pending.push("Universal input".to_string());
    }
    for error in game_ready.err().into_iter().chain(session_ready.err()) {

        transition.restoration_failed(error.clone());
        state.update(|current| {
            if !current.cleanup_receipt.errors.contains(&error) {
                current.cleanup_receipt.errors.push(error);
            }
        });

    }
    state.update(|current| {

        current.cleanup_receipt.pending = input_pending;
        if transition.cleanup_error.is_some() || transition.terminal_cleanup_error.is_some() {
            current.cleanup_receipt.status = CleanupStatus::Failed;
        }

    });
    if let Some(error) = transition.error.as_ref()
        && state.read(|current| current.profile_error.as_ref() != Some(error))
    {

        state.update(|current| {

            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error.clone());

        });
        emit(app, state);

    }
    if !ready {
        return;
    }

    let cleanup_result = cleanup_profile(app, state, session, active_game, renderer);
    transition.record_restoration_result(&cleanup_result);
    match cleanup_result {

        Ok(true) => {}
        Ok(false) => {

            emit(app, state);
            return;

        }
        Err(_) => {
            if session.as_ref().is_some_and(|active| !active.process.is_alive()) {

                *active_game = None;
                *session = None;

            } else {

                emit(app, state);
                return;

            }
        }

    }
    let mut transition = pending.take().expect("transition is pending");
    let reason = transition_reason(&transition.action, state.is_cancelled());
    *feature_keys = FeatureKeys::default();
    transition.expire(Instant::now());
    if matches!(&transition.action, TransitionAction::Select(..)) && (!auth.is_active() || state.is_cancelled()) {
        transition.fail("game profile switch was cancelled".to_string());
    }
    state.update(|current| {
        transition.finish_receipt(&mut current.cleanup_receipt);
    });
    match &mut transition.action {

        TransitionAction::Select(profile, reply) => {

            if let Some(session) = session.as_mut() {
                session.reset_profile_state();
            }
            let next_game = profile.map(crate::games::registry::create).transpose().and_then(|mut game| {

                if let Some(game) = game.as_mut() {
                    game.activate()?;
                }
                Ok(game)

            });
            match next_game {

                Ok(game) => {

                    *active_game = game;
                    *attach_enabled = profile.is_some();
                    *profile_stopped = profile.is_none();
                    let target_generation = session.as_mut().map(|active| {

                        active.rotate_target_generation();
                        active.target_generation().to_string()

                    });
                    state.update(|current| {

                        current.selected_game = *profile;
                        current.target_generation = target_generation;
                        current.profile_status = if profile.is_some() {
                            ProfileStatus::Active
                        } else {
                            ProfileStatus::Idle
                        };
                        current.profile_error = None;

                    });
                    if let Some(reply) = reply.take() {
                        let _ = reply.send(Ok(state.snapshot()));
                    }

                }
                Err(error) => {

                    state.update(|current| {

                        current.profile_status = ProfileStatus::Error;
                        current.profile_error = Some(error.clone());

                    });
                    if let Some(reply) = reply.take() {
                        let _ = reply.send(Err(error));
                    }

                }

            }

        }
        TransitionAction::Detach(reconnect, reply) => {

            *session = None;
            *workspace.write() = None;
            if *reconnect {
                crate::platform::process::clear_target_cache();
            }
            *attach_enabled = *reconnect && auth.is_active() && !state.is_cancelled();
            *profile_stopped = !*attach_enabled;
            state.update(|current| {

                current.connection = if *attach_enabled {
                    ConnectionStatus::Searching
                } else {
                    ConnectionStatus::Stopped
                };
                clear_target_state(current);
                current.profile_status = if transition.error.is_some() {
                    ProfileStatus::Error
                } else {
                    ProfileStatus::Idle
                };
                current.profile_error = transition.error.clone();

            });
            if let Some(reply) = reply.take() {
                let _ = reply.send(transition.error.clone().map_or(Ok(()), Err));
            }

        }
        TransitionAction::Panic(reply) => {

            *session = None;
            *workspace.write() = None;
            *attach_enabled = false;
            *profile_stopped = true;
            state.update(|current| {

                clear_target_state(current);
                current.connection = ConnectionStatus::Stopped;
                current.profile_status = if transition.error.is_some() {
                    ProfileStatus::Error
                } else {
                    ProfileStatus::Idle
                };
                current.profile_error = transition.error.clone();

            });
            if state.read(|current| {
                current
                    .settings
                    .application
                    .preferences
                    .keybinds
                    .panic_key_notify
            }) {
                emit_feature_notice(
                    app,
                    state,
                    FeatureNoticeDto {
                        label: "Panic stop".to_string(),
                        enabled: false,
                    },
                );
            }
            if let Some(reply) = reply.take() {
                let _ = reply.send(
                    transition
                        .error
                        .clone()
                        .map_or_else(|| Ok(state.snapshot()), Err),
                );
            }

        }
        TransitionAction::Failed => {

            *profile_stopped = true;
            state.update(|current| {

                current.selected_game = None;
                current.profile_status = ProfileStatus::Error;
                current.profile_error = transition.error.clone();

            });

        }

    }
    emit(app, state);
    let error = state.read(|current| current.profile_error.clone());
    crate::diagnostics::record_output(
        app,
        if error.is_some() {
            OutputLevel::Warning
        } else {
            OutputLevel::Info
        },
        "runtime",
        error
            .map(|error| format!("{reason} finished: {error}"))
            .unwrap_or_else(|| format!("{reason} finished")),
    );

}

fn quiesce_session(session: &mut EngineSession) -> Result<(), String> {

    if session.process.is_alive() {
        return session.quiesce_universal_input();
    }
    let input = session.stop_session_tools();
    let raw = crate::platform::raw_input::stop().map(|_| ());
    session.universal.clear_input();
    let errors: Vec<_> = input.err().into_iter().chain(raw.err()).collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }

}

#[cfg(test)]
#[path = "../../tests/unit/runtime/transition/inline_tests.rs"]
mod tests;
