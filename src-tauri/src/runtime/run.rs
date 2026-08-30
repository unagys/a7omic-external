use super::*;

mod prepare;
use prepare::{PrepareTick, prepare_tick};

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
    let mut bounds = WindowBounds::default();
    let mut last_attach = Instant::now() - Duration::from_secs(1);
    let mut last_refresh = Instant::now();
    let mut last_players = Instant::now();
    let mut last_player_motion = Instant::now();
    let mut last_render = Instant::now();
    let mut last_metrics = Instant::now() - Duration::from_secs(1);
    let mut last_rendered_at = None;
    let mut smoothed_fps = None;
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
    let mut panic_stopped = false;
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

    while !state.is_cancelled() {
        let now = Instant::now();
        prepare_tick(PrepareTick {
            app: &app,
            state: &state,
            auth: &auth,
            auth_service: &auth_service,
            session: &mut session,
            active_game: &mut active_game,
            requests: &requests,
            options: &options,
            attach_enabled: &mut attach_enabled,
            feature_keys: &mut feature_keys,
            renderer: &mut renderer,
            bounds: &mut bounds,
            last_attach: &mut last_attach,
            was_authorized: &mut was_authorized,
            watcher_was_enabled: &mut watcher_was_enabled,
            now,
        });
        let settings = cached_settings(&state, &mut feature_keys);
        let hotkey_sample = hotkey_state.sample(&settings);
        if hotkey_sample.panic_pressed {
            feature_keys = FeatureKeys::default();
            let cleanup_error =
                cleanup_profile(&app, &mut session, &mut active_game, &mut renderer);
            panic_stopped = true;
            state.update(|current| {
                current.menu_open = false;
                current.selected_game = None;
                current.profile_status = if cleanup_error.is_some() {
                    ProfileStatus::Error
                } else {
                    ProfileStatus::Idle
                };
                current.profile_error = cleanup_error.clone();
            });
            emit(&app, &state);
            continue;
        }
        if active_game.is_some() {
            panic_stopped = false;
        }
        let game_demand = tick_active_game(
            &mut active_game,
            &state,
            settings.as_ref(),
            now,
            &mut last_game_maintenance,
        );
        let Some(active) = session.as_mut() else {
            *options.universal_state.write() = UniversalStateDto::default();
            *options.runtime_perf.write() = RuntimePerfDto::default();
            announced_staff.clear();
            game_focus_armed = false;
            focus_lost_at = None;
            sync_menu_visibility(menu.as_ref(), &state, true, false, None, &mut menu_visible);
            sync_overlay_visibility(overlay.as_ref(), &state, false, &mut overlay_visible);
            thread::sleep(Duration::from_millis(10));
            continue;
        };
        if active_game.is_none() && !panic_stopped {
            match crate::games::registry::create_default() {
                Ok(mut game) => {
                    if game.activate().is_ok() {
                        let profile = game.profile();
                        active_game = Some(game);
                        state.update(|current| {
                            current.selected_game = Some(profile);
                            current.profile_status = ProfileStatus::Active;
                            current.profile_error = None;
                        });
                        emit(&app, &state);
                    }
                }
                Err(error) => state.update(|current| {
                    current.profile_status = ProfileStatus::Error;
                    current.profile_error = Some(error);
                }),
            }
        }
        if !active.process.is_alive() {
            let cleanup_error =
                cleanup_profile(&app, &mut session, &mut active_game, &mut renderer);
            let auto_select_game = state.read(|current| {
                let application = &current.settings.application;
                application.preferences.behavior.auto_reconnect
                    && application.client.auto_detect
                    && application.client.watch_process
                    && application.launch.auto_attach
                    && application.preferences.behavior.auto_detect_roblox
            });
            session = None;
            attach_enabled = auto_select_game;
            state.update(|current| {
                current.connection = if auto_select_game {
                    ConnectionStatus::Searching
                } else {
                    ConnectionStatus::Stopped
                };
                current.target_pid = None;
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
            emit(&app, &state);
            emit_client_notice(&app, &state, false);
            continue;
        }
        if now.duration_since(last_refresh) >= Duration::from_millis(500) {
            last_refresh = now;
            if let Err(error) = active.refresh() {
                state.update(|current| {
                    current.connection = ConnectionStatus::Error;
                    current.error = Some(error);
                });
                emit(&app, &state);
            }
        }
        let Some(next_bounds) = active.process.client_bounds() else {
            game_focus_armed = false;
            focus_lost_at = None;
            active.clear_universal_input();
            sync_menu_visibility(menu.as_ref(), &state, false, false, None, &mut menu_visible);
            sync_overlay_visibility(overlay.as_ref(), &state, false, &mut overlay_visible);
            thread::sleep(Duration::from_millis(10));
            continue;
        };
        if next_bounds != bounds {
            bounds = next_bounds;
            let _ = overlay.set_position(PhysicalPosition::new(bounds.x, bounds.y));
            let _ = overlay.set_size(PhysicalSize::new(bounds.width, bounds.height));
        }
        if now.duration_since(last_cadence_refresh) >= __CADENCE_REFRESH_INTERVAL {
            last_cadence_refresh = now;
            cadence = RuntimeCadence::for_system();
        }
        let target_focused = active.process.should_show_overlay();
        let menu_focused = is_app_focused();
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
        *options.universal_state.write() = last_universal.clone();

        let maintenance_started = Instant::now();
        update_presentation(PresentationContext {
            app: &app,
            state: &state,
            active,
            active_game: &mut active_game,
            settings: settings.as_ref(),
            target_focused,
            now,
            last_players: &mut last_players,
            last_player_motion: &mut last_player_motion,
            last_render: &mut last_render,
            last_metrics: &mut last_metrics,
            last_rendered_at: &mut last_rendered_at,
            smoothed_fps: &mut smoothed_fps,
            renderer: &mut renderer,
            bounds,
            announced_staff: &mut announced_staff,
            cadence,
            game_demand,
            runtime_metrics: &runtime_metrics,
        });
        let game_active = active_game.is_some();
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
            target_focused,
            menu_focused,
            now,
            last_player_mods: &mut last_player_mods,
            last_player_mods_update: &mut last_player_mods_update,
            last_player_mods_emit: &mut last_player_mods_emit,
            last_fastflags: &mut last_fastflags,
            last_fastflag_update: &mut last_fastflag_update,
            last_fastflag_emit: &mut last_fastflag_emit,
            active_fastflags: &mut active_fastflags,
        }) {
            record_maintenance(&runtime_metrics, maintenance_started);
            wait_for_next_tick(
                high_resolution_timer.as_ref(),
                &mut tick_deadline,
                next_tick,
            );
            continue;
        }
        record_maintenance(&runtime_metrics, maintenance_started);
        if now.duration_since(last_performance_emit) >= __LIVE_METRIC_INTERVAL {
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
        sync_overlay_visibility(
            overlay.as_ref(),
            &state,
            target_focused && active_game.is_some(),
            &mut overlay_visible,
        );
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
