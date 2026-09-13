use super::*;

pub(super) fn auto_reconnect(settings: &AppSettings) -> bool {
    let application = &settings.application;
    application.preferences.behavior.auto_reconnect
        && application.client.auto_detect
        && application.client.watch_process
        && application.launch.auto_attach
        && application.preferences.behavior.auto_detect_roblox
}

pub(super) struct PrepareTick<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) auth_service: &'a AuthService,
    pub(super) session: &'a mut Option<EngineSession>,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) pending: &'a mut Option<PendingTransition>,
    pub(super) requests: &'a Receiver<RuntimeRequest>,
    pub(super) options: &'a RuntimeOptions,
    pub(super) attach_enabled: &'a mut bool,
    pub(super) profile_stopped: &'a mut bool,
    pub(super) feature_keys: &'a mut FeatureKeys,
    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) bounds: &'a mut WindowBounds,
    pub(super) last_attach: &'a mut Instant,
    pub(super) was_authorized: &'a mut bool,
    pub(super) watcher_was_enabled: &'a mut bool,
    pub(super) now: Instant,
}

pub(super) enum PrepareResult {
    Stop,
    Idle,
    Active {
        settings: Arc<AppSettings>,
        hotkey_sample: HotkeySample,
    },
}

pub(super) struct AfterPrepare<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) session: &'a mut Option<EngineSession>,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) pending: &'a mut Option<PendingTransition>,
    pub(super) options: &'a RuntimeOptions,
    pub(super) attach_enabled: &'a mut bool,
    pub(super) profile_stopped: &'a mut bool,
    pub(super) feature_keys: &'a mut FeatureKeys,
    pub(super) hotkey_state: &'a mut HotkeyState,
    pub(super) game_focus_armed: &'a mut bool,
    pub(super) focus_lost_at: &'a mut Option<Instant>,
    pub(super) menu: Option<&'a WebviewWindow>,
    pub(super) overlay: &'a Window,
    pub(super) menu_visible: &'a mut bool,
    pub(super) overlay_visible: &'a mut bool,
    pub(super) high_resolution_timer: Option<&'a HighResolutionTimer>,
    pub(super) tick_deadline: &'a mut Instant,
    pub(super) cadence: RuntimeCadence,
    pub(super) announced_staff: &'a mut HashSet<String>,
}

pub(super) fn prepare_tick(context: PrepareTick<'_>) {
    let PrepareTick {
        app,
        state,
        auth,
        auth_service,
        session,
        active_game,
        pending,
        requests,
        options,
        attach_enabled,
        profile_stopped,
        feature_keys,
        renderer,
        bounds,
        last_attach,
        was_authorized,
        watcher_was_enabled,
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
        *profile_stopped = true;
        *attach_enabled = false;
        begin_transition(
            app,
            state,
            pending,
            TransitionAction::Detach(false, None),
            None,
            None,
        );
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
        if current
            .settings
            .application
            .preferences
            .behavior
            .fast_loading
        {
            Duration::from_millis(100)
        } else {
            Duration::from_millis(500)
        }
    });
    if *attach_enabled
        && !*profile_stopped
        && pending.is_none()
        && default_profile_allowed(state)
        && session.is_none()
        && now.duration_since(*last_attach) >= attach_interval
    {
        *last_attach = now;
        if let Some(attached) = attach_session(app, state, auth_service) {
            *bounds = WindowBounds::default();
            *session = Some(attached);
        }
    }
    handle_requests(
        app,
        state,
        auth,
        auth_service,
        session,
        active_game,
        pending,
        requests,
        &options.workspace,
        attach_enabled,
        profile_stopped,
        feature_keys,
        renderer,
    );
}

pub(super) fn after_prepare(context: AfterPrepare<'_>) -> PrepareResult {
    let AfterPrepare {
        app,
        state,
        auth,
        session,
        active_game,
        pending,
        options,
        attach_enabled,
        profile_stopped,
        feature_keys,
        hotkey_state,
        game_focus_armed,
        focus_lost_at,
        menu,
        overlay,
        menu_visible,
        overlay_visible,
        high_resolution_timer,
        tick_deadline,
        cadence,
        announced_staff,
    } = context;
    if state.is_cancelled() && pending.is_none() {
        return PrepareResult::Stop;
    }
    let settings = cached_settings(state, feature_keys);
    let hotkey_sample = hotkey_state.sample(&settings, options.manage_menu);
    if hotkey_sample.panic_pressed {
        *feature_keys = FeatureKeys::default();
        *profile_stopped = true;
        *attach_enabled = false;
        begin_transition(
            app,
            state,
            pending,
            TransitionAction::Panic(None),
            None,
            None,
        );
        return PrepareResult::Idle;
    }
    if pending.is_some() {
        state.set_game_input_captured(true);
        crate::platform::platform_input::set_input_blocked(true);
        *options.universal_state.write() = UniversalStateDto::default();
        *game_focus_armed = false;
        *focus_lost_at = None;
        sync_menu_visibility(menu, state, true, false, None, menu_visible);
        sync_overlay_visibility(overlay, state, false, false, overlay_visible);
        wait_for_next_tick(
            high_resolution_timer,
            tick_deadline,
            cadence.render_interval(),
        );
        return PrepareResult::Idle;
    }
    if (!*profile_stopped || state.read(|current| current.profile_status == ProfileStatus::Idle))
        && session
            .as_ref()
            .is_some_and(|active| !active.process.is_alive())
    {
        let already_stopped = *profile_stopped;
        *profile_stopped = true;
        let auto_select_game =
            !already_stopped && state.read(|current| auto_reconnect(&current.settings));
        *attach_enabled = false;
        begin_transition(
            app,
            state,
            pending,
            TransitionAction::Detach(auto_select_game, None),
            None,
            None,
        );
        emit_client_notice(app, state, false);
        return PrepareResult::Idle;
    }
    if *profile_stopped {
        crate::platform::platform_input::set_input_blocked(true);
        *options.universal_state.write() = UniversalStateDto::default();
        *options.runtime_perf.write() = RuntimePerfDto::default();
        *game_focus_armed = false;
        *focus_lost_at = None;
        let focus_menu = poll_runtime_menu(options.manage_menu, || {
            toggle_menu(app, state, true, settings.as_ref(), hotkey_sample)
        });
        sync_menu_visibility(menu, state, true, focus_menu, None, menu_visible);
        sync_overlay_visibility(overlay, state, false, false, overlay_visible);
        wait_for_next_tick(
            high_resolution_timer,
            tick_deadline,
            cadence.render_interval(),
        );
        return PrepareResult::Idle;
    }
    if session.is_none() {
        crate::platform::platform_input::set_input_blocked(true);
        *options.universal_state.write() = UniversalStateDto::default();
        *options.runtime_perf.write() = RuntimePerfDto::default();
        announced_staff.clear();
        *game_focus_armed = false;
        *focus_lost_at = None;
        sync_menu_visibility(menu, state, true, false, None, menu_visible);
        sync_overlay_visibility(overlay, state, false, false, overlay_visible);
        thread::sleep(Duration::from_millis(10));
        return PrepareResult::Idle;
    }
    if active_game.is_none() {
        let profile = state.read(|current| {
            crate::games::registry::profile_for_identity(current.target_universe_id)
        });
        let created = crate::games::registry::create(profile).and_then(|mut game| {
            game.activate()?;
            Ok(game)
        });
        match created {
            Ok(game) => {
                let profile = game.profile();
                *active_game = Some(game);
                state.update(|current| {
                    current.selected_game = Some(profile);
                    current.profile_status = ProfileStatus::Active;
                    current.profile_error = None;
                    current.profile_note = None;
                });
                emit(app, state);
            }
            Err(error) => {
                *profile_stopped = true;
                state.update(|current| clear_profile_state(current, Some(error)));
                emit(app, state);
                return PrepareResult::Idle;
            }
        }
    }
    PrepareResult::Active {
        settings,
        hotkey_sample,
    }
}
