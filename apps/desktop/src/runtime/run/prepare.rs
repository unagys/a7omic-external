use super::*;

pub(super) struct PrepareTick<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) auth_service: &'a AuthService,

    pub(super) session: &'a mut Option<EngineSession>,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) requests: &'a Receiver<RuntimeRequest>,
    pub(super) options: &'a RuntimeOptions,

    pub(super) recorder: &'a mut GameplayRecorder,
    pub(super) attach_enabled: &'a mut bool,
    pub(super) feature_keys: &'a mut FeatureKeys,
    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) bounds: &'a mut WindowBounds,
    pub(super) last_attach: &'a mut Instant,
    pub(super) was_authorized: &'a mut bool,
    pub(super) watcher_was_enabled: &'a mut bool,
    pub(super) ball_events: &'a mut RuntimeBallEvents,
    pub(super) auto_parry_trace: &'a mut AutoParryTrace,

    pub(super) now: Instant,
}

pub(super) fn prepare_tick(context: PrepareTick<'_>) {

    let PrepareTick {
        app,
        state,
        auth,
        auth_service,

        session,
        active_game,
        requests,
        options,

        recorder,
        attach_enabled,
        feature_keys,
        renderer,
        bounds,
        last_attach,
        was_authorized,
        watcher_was_enabled,
        ball_events,
        auto_parry_trace,

        now,
    } = context;

    let authorized = auth.is_active();

    if authorized && !*was_authorized {
        *attach_enabled = state.read(|current| {

            let application = &current.settings.application;
            application.client.auto_detect
                && application.client.watch_process
                && application.launch.auto_attach
                && application.preferences.behavior.auto_detect_roblox

        });
    } else if !authorized && *was_authorized {

        auto_parry_trace.release_input(session, "authority_revoked");
        disconnect_runtime(app, state, session, active_game, &options.workspace, recorder, attach_enabled, renderer);
        ball_events.disconnect();

    }

    *was_authorized = authorized;

    let watcher_enabled = authorized
        && state.read(|current| {

            let application = &current.settings.application;
            application.client.auto_detect
                && application.client.watch_process
                && application.launch.auto_attach
                && application.preferences.behavior.auto_detect_roblox

        });

    if watcher_enabled && !*watcher_was_enabled {
        *attach_enabled = true;
    } else if !watcher_enabled && *watcher_was_enabled && session.is_none() {
        *attach_enabled = false;
    }

    *watcher_was_enabled = watcher_enabled;

    let attach_interval = state.read(|current| {
        if current.settings.application.preferences.behavior.fast_loading {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(500)
        }
    });

    if *attach_enabled && session.is_none() && now.duration_since(*last_attach) >= attach_interval {

        *last_attach = now;

        if let Some(attached) = attach_session(app, state, auth_service, ball_events, auto_parry_trace, now) {

            *bounds = WindowBounds::default();
            *session = Some(attached);

        }

    }

    handle_requests(
        app,
        state,
        auth,
        session,
        active_game,
        requests,
        &options.workspace,
        recorder,
        attach_enabled,
        feature_keys,
        renderer,
        auto_parry_trace,
    );
    let clip_target = authorized
        .then(|| session.as_ref())
        .flatten()
        .map(|active| (active.process.pid, active.target_generation()));
    auto_parry_trace.poll_clip(now, clip_target);

}
