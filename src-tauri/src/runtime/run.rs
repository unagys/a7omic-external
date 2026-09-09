use super::*;

mod prepare;
use prepare::{AfterPrepare, PrepareResult, PrepareTick, after_prepare, prepare_tick};

pub(crate) fn run(
    app: AppHandle,
    state: SharedState,
    auth: AuthControl,
    auth_service: AuthService,
    overlay: Window,
    requests: Receiver<RuntimeRequest>,
    options: RuntimeOptions,
) {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let overlay = Arc::new(overlay);
    let menu = options
        .manage_menu
        .then(|| app.get_webview_window("main"))
        .flatten();
    let runtime_metrics = options.runtime_metrics.clone();
    let mut renderer =
        start_presentation_worker(&app, &state, overlay.clone(), runtime_metrics.clone());
    let mut session: Option<EngineSession> = None;
    let mut active_game: Option<Box<dyn GameRuntime>> = None;
    let mut pending = None;
    let mut stopping = false;
    let mut bounds = WindowBounds::default();
    let mut last_attach = Instant::now() - Duration::from_secs(1);
    let mut last_refresh = Instant::now();
    let mut last_players = Instant::now();
    let mut last_render = Instant::now();
    let mut last_metrics = Instant::now() - Duration::from_secs(1);
    let mut game_focus_armed = false;
    let mut focus_lost_at = None;
    let mut menu_visible = false;
    let mut overlay_visible = false;
    let mut feature_keys = FeatureKeys::default();
    let mut last_universal_update = Instant::now() - Duration::from_secs(1);
    let mut last_universal_emit = Instant::now() - Duration::from_secs(1);
    let mut last_universal = UniversalStateDto::default();
    let mut last_player_mods = PlayerModsStateDto::default();
    let mut last_player_mods_update = Instant::now() - Duration::from_secs(1);
    let mut last_player_mods_emit = Instant::now() - Duration::from_secs(1);
    let mut last_fastflags = FastFlagStateDto::default();
    let mut last_fastflag_update = Instant::now() - Duration::from_secs(1);
    let mut last_fastflag_emit = Instant::now() - Duration::from_secs(1);
    let mut active_fastflags = FastFlagSettings::default();
    let mut hotkey_state = HotkeyState::default();
    let mut profile_stopped = false;
    let mut input_pause = InputPause::default();
    let mut profile_report = ProfileReport::default();
    let mut attach_enabled = false;
    let mut was_authorized = false;
    let mut watcher_was_enabled = false;
    let high_resolution_timer = HighResolutionTimer::new();
    let mut announced_staff = HashSet::new();
    let mut cadence = RuntimeCadence::for_system();
    let mut last_cadence_refresh = Instant::now();
    let mut last_performance_emit = Instant::now() - Duration::from_secs(1);
    let mut last_game_maintenance = Instant::now() - Duration::from_secs(1);
    let mut tick_deadline = Instant::now();

    while !state.is_cancelled() || pending.is_some() || session.is_some() || active_game.is_some() {
        let now = Instant::now();
        if state.is_cancelled() && !stopping {
            stopping = true;
            profile_stopped = true;
            attach_enabled = false;
            begin_transition(
                &app,
                &state,
                &mut pending,
                TransitionAction::Detach(false, None),
                None,
                None,
            );
        }
        if now.duration_since(last_cadence_refresh) >= __cadence_refresh_interval {
            last_cadence_refresh = now;
            cadence = RuntimeCadence::for_system();
            if let Some(renderer) = renderer.as_ref() {
                renderer.set_cadence(cadence);
            }
        }
        prepare_tick(PrepareTick {
            app: &app,
            state: &state,
            auth: &auth,
            auth_service: &auth_service,
            session: &mut session,
            active_game: &mut active_game,
            pending: &mut pending,
            requests: &requests,
            options: &options,
            attach_enabled: &mut attach_enabled,
            profile_stopped: &mut profile_stopped,
            feature_keys: &mut feature_keys,
            renderer: &mut renderer,
            bounds: &mut bounds,
            last_attach: &mut last_attach,
            was_authorized: &mut was_authorized,
            watcher_was_enabled: &mut watcher_was_enabled,
            now,
        });
        let (settings, hotkey_sample) = match after_prepare(AfterPrepare {
            app: &app,
            state: &state,
            auth: &auth,
            session: &mut session,
            active_game: &mut active_game,
            pending: &mut pending,
            options: &options,
            attach_enabled: &mut attach_enabled,
            profile_stopped: &mut profile_stopped,
            feature_keys: &mut feature_keys,
            hotkey_state: &mut hotkey_state,
            game_focus_armed: &mut game_focus_armed,
            focus_lost_at: &mut focus_lost_at,
            menu: menu.as_ref(),
            overlay: overlay.as_ref(),
            menu_visible: &mut menu_visible,
            overlay_visible: &mut overlay_visible,
            high_resolution_timer: high_resolution_timer.as_ref(),
            tick_deadline: &mut tick_deadline,
            cadence,
            announced_staff: &mut announced_staff,
        }) {
            PrepareResult::Stop => {
                break;
            }
            PrepareResult::Idle => {
                continue;
            }
            PrepareResult::Active {
                settings,
                hotkey_sample,
            } => (settings, hotkey_sample),
        };
        let Some(active) = session.as_mut() else {
            continue;
        };
        if now.duration_since(last_refresh) >= Duration::from_millis(500) {
            last_refresh = now;
            if let Err(error) = active.refresh() {
                let reconnect = prepare::auto_reconnect(settings.as_ref());
                state.update(|current| {
                    current.connection = ConnectionStatus::Error;
                    current.error = Some(error.clone());
                });
                profile_stopped = true;
                attach_enabled = false;
                begin_transition(
                    &app,
                    &state,
                    &mut pending,
                    TransitionAction::Detach(reconnect, None),
                    None,
                    Some(error),
                );
                continue;
            }
        }
        let next_bounds = active.process.client_bounds();
        let target_focused = active.process.should_show_overlay();
        let menu_focused = is_app_focused();
        if target_focused {
            active.update_input_capture();
        } else {
            active.pause_input_capture();
        }
        let control_available = next_bounds.is_some()
            && auth.is_active()
            && target_focused
            && !menu_focused
            && !state.input_captured()
            && !state.read(|current| current.menu_open)
            && !active.input_captured;
        crate::platform::platform_input::set_input_blocked(!target_focused);
        let mut input_ready = input_pause.update(control_available, || {
            active.clear_universal_input(false)?;
            crate::games::game_runtime::pause_game_input(
                &mut active_game,
                active,
                settings.as_ref(),
                now,
            )
        });
        let Some(next_bounds) = next_bounds else {
            state.set_game_input_captured(true);
            if input_pause.publish(&state) {
                emit(&app, &state);
            }
            game_focus_armed = false;
            focus_lost_at = None;
            if profile_report.record(
                &state,
                active_game.as_ref().and_then(|game| game.action_note()),
                None,
            ) {
                emit(&app, &state);
            }
            sync_menu_visibility(menu.as_ref(), &state, false, false, None, &mut menu_visible);
            sync_overlay_visibility(overlay.as_ref(), &state, false, false, &mut overlay_visible);
            wait_for_next_tick(
                high_resolution_timer.as_ref(),
                &mut tick_deadline,
                cadence.render_interval(),
            );
            continue;
        };
        if next_bounds != bounds {
            sync_overlay_visibility(overlay.as_ref(), &state, false, false, &mut overlay_visible);
            bounds = next_bounds;
            if let Some(renderer) = renderer.as_ref() {
                renderer.require_surface_size(bounds.width, bounds.height);
            }
            let _ = overlay.set_position(PhysicalPosition::new(bounds.x, bounds.y));
            let _ = overlay.set_size(PhysicalSize::new(bounds.width, bounds.height));
        }
        let ui_allowed = update_focus_gate(
            target_focused,
            menu_focused,
            now,
            &mut game_focus_armed,
            &mut focus_lost_at,
        );
        let focus_menu = poll_runtime_menu(options.manage_menu, || {
            toggle_menu(&app, &state, ui_allowed, settings.as_ref(), hotkey_sample)
        });
        sync_menu_visibility(
            menu.as_ref(),
            &state,
            ui_allowed,
            focus_menu,
            Some(active.process.hwnd),
            &mut menu_visible,
        );
        let menu_open = state.read(|current| current.menu_open);
        if menu_open && input_ready {
            crate::platform::platform_input::set_input_blocked(true);
            input_ready = input_pause.update(false, || {
                active.clear_universal_input(false)?;
                crate::games::game_runtime::pause_game_input(
                    &mut active_game,
                    active,
                    settings.as_ref(),
                    now,
                )
            });
        }
        let game_input_ready = input_ready && target_focused;
        state.set_game_input_captured(!game_input_ready);
        crate::platform::platform_input::set_input_blocked(!game_input_ready);
        if input_pause.publish(&state) {
            emit(&app, &state);
        }
        let game_demand = match tick_active_game(
            &mut active_game,
            &state,
            settings.as_ref(),
            game_input_ready,
            now,
            &mut last_game_maintenance,
        ) {
            Ok(demand) => demand,
            Err(error) => {
                profile_stopped = true;
                attach_enabled = false;
                begin_transition(
                    &app,
                    &state,
                    &mut pending,
                    TransitionAction::Failed,
                    None,
                    Some(error),
                );
                continue;
            }
        };
        let control_started = Instant::now();
        let GameplayFrame {
            universal_player_mods,
            settings,
            next_tick,
        } = update_gameplay(GameplayContext {
            app: &app,
            state: &state,
            auth: &auth,
            active,
            target_focused,
            menu_focused,
            input_ready,
            bounds,
            feature_keys: &mut feature_keys,
            now,
            last_universal_update: &mut last_universal_update,
            last_universal: &mut last_universal,
            last_universal_emit: &mut last_universal_emit,
            cadence,
            game_demand,
        });
        runtime_metrics.record_lane(RuntimeLane::Control, control_started.elapsed(), next_tick);
        let target_still_focused = active.process.should_show_overlay();
        let presentation_focused = target_focused || target_still_focused;
        let game_input_ready = input_ready && target_still_focused;
        state.set_game_input_captured(!game_input_ready);
        crate::platform::platform_input::set_input_blocked(!game_input_ready);
        *options.universal_state.write() = last_universal.clone();

        let maintenance_started = Instant::now();
        update_presentation(PresentationContext {
            app: &app,
            state: &state,
            active,
            active_game: &mut active_game,
            settings: settings.as_ref(),
            surface_focused: presentation_focused,
            now,
            last_players: &mut last_players,
            last_render: &mut last_render,
            last_metrics: &mut last_metrics,
            renderer: &mut renderer,
            bounds,
            announced_staff: &mut announced_staff,
            cadence,
            runtime_metrics: &runtime_metrics,
        });
        let game_active = active_game.is_some();
        sync_overlay_visibility(
            overlay.as_ref(),
            &state,
            presentation_focused && game_active,
            renderer.as_ref().is_some_and(PresentationWorker::is_ready),
            &mut overlay_visible,
        );
        if !update_modifiers(ModifierContext {
            app: &app,
            state: &state,
            auth: &auth,
            active,
            active_game: &mut active_game,
            universal_player_mods: &universal_player_mods,
            settings: settings.as_ref(),
            cadence,
            game_active,
            urgent: false,
            target_focused: target_still_focused,
            menu_focused,
            input_ready: game_input_ready,
            now,
            last_player_mods: &mut last_player_mods,
            last_player_mods_update: &mut last_player_mods_update,
            last_player_mods_emit: &mut last_player_mods_emit,
            last_fastflags: &mut last_fastflags,
            last_fastflag_update: &mut last_fastflag_update,
            last_fastflag_emit: &mut last_fastflag_emit,
            active_fastflags: &mut active_fastflags,
            profile_report: &mut profile_report,
        }) {
            let error = state
                .read(|current| current.profile_error.clone())
                .unwrap_or_else(|| "game modifier update failed".to_string());
            profile_stopped = true;
            attach_enabled = false;
            begin_transition(
                &app,
                &state,
                &mut pending,
                TransitionAction::Failed,
                None,
                Some(error),
            );
            record_maintenance(&runtime_metrics, maintenance_started);
            wait_for_next_tick(
                high_resolution_timer.as_ref(),
                &mut tick_deadline,
                next_tick,
            );
            continue;
        }
        record_maintenance(&runtime_metrics, maintenance_started);
        if now.duration_since(last_performance_emit) >= __live_metric_interval {
            last_performance_emit = now;
            publish_runtime_performance(
                &app,
                &state,
                &options,
                &renderer,
                cadence,
                &last_universal,
                active.roblox_fps,
                active.ping_ms,
            );
        }
        wait_for_next_tick(
            high_resolution_timer.as_ref(),
            &mut tick_deadline,
            next_tick,
        );
    }
    shutdown_runtime(ShutdownContext {
        app: &app,
        state: &state,
        session: &mut session,
        active_game: &mut active_game,
        renderer: &mut renderer,
        overlay: overlay.as_ref(),
        overlay_visible: &mut overlay_visible,
        menu: menu.as_ref(),
        menu_visible: &mut menu_visible,
    });
}
