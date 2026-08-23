use super::*;

pub(crate) fn run(
    app: AppHandle,
    state: SharedState,
    auth: AuthControl,
    auth_service: AuthService,
    overlay: Window,
    requests: Receiver<RuntimeRequest>,
    options: RuntimeOptions,
) {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
    let overlay = Arc::new(overlay);
    let menu = options
        .manage_menu
        .then(|| app.get_webview_window("main"))
        .flatten();
    let mut renderer = match pollster::block_on(OverlayRenderer::new(overlay.clone())) {
        Ok(renderer) => Some(renderer),
        Err(error) => {
            state.update(|current| {
                current.error = Some(format!("overlay initialization failed: {error}"));
            });
            emit(&app, &state);
            None
        }
    };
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
    let mut last_combat_update = Instant::now() - Duration::from_secs(1);
    let mut ball_pos_heartbeat = BallPosHeartbeat::new(Instant::now());
    let mut last_telemetry = BallTelemetryDto::default();
    let mut last_combat_emit = Instant::now() - Duration::from_secs(1);
    let mut last_combat = CombatStateDto::default();
    let mut last_universal_update = Instant::now() - Duration::from_secs(1);
    let mut last_universal_emit = Instant::now() - Duration::from_secs(1);
    let mut last_universal = UniversalStateDto::default();
    let mut last_player_mods = PlayerModsStateDto::default();
    let mut last_player_mods_update = Instant::now() - Duration::from_secs(1);
    let mut last_player_mods_emit = Instant::now() - Duration::from_secs(1);
    let mut last_fastflags = FastFlagStateDto::default();
    let mut last_fastflag_update = Instant::now() - Duration::from_secs(1);
    let mut last_fastflag_emit = Instant::now() - Duration::from_secs(1);
    let mut last_ranked_update = Instant::now() - Duration::from_secs(1);
    let mut emitted_combat_owner = CombatOwner::None;
    let mut emitted_combat_error = None;
    let mut recorder = GameplayRecorder::default();
    let mut recorder_key = RecorderKey::default();
    let mut menu_key = MenuKey::default();
    let mut attach_enabled = false;
    let mut was_authorized = false;
    let mut last_recorder_sample = Instant::now();
    let mut last_recorder_emit = Instant::now() - Duration::from_secs(1);
    let high_resolution_timer = HighResolutionTimer::new();
    let mut auto_parry_trace = AutoParryTrace::new();
    let mut announced_staff = HashSet::new();
    let mut ball_events = RuntimeBallEvents::default();

    while !state.is_cancelled() {
        let now = Instant::now();
        let authorized = auth.is_active();
        if authorized && !was_authorized {
            attach_enabled = true;
        } else if !authorized && was_authorized {
            disconnect_runtime(
                &app,
                &state,
                &mut session,
                &mut active_game,
                &options.workspace,
                &mut recorder,
                &mut attach_enabled,
                &mut renderer,
            );
            ball_events.disconnect();
        }
        was_authorized = authorized;
        let attach_interval = state.read(|current| {
            if current.settings.misc.fast_loading {
                Duration::from_millis(100)
            } else {
                Duration::from_millis(500)
            }
        });
        if attach_enabled && session.is_none() && now.duration_since(last_attach) >= attach_interval
        {
            last_attach = now;
            match EngineSession::attach(auth_service.clone()) {
                Ok(attached) => {
                    let (universe_id, place_id) = attached.game_identity();
                    let details = format!(
                        "attached pid={} version={}",
                        attached.process.pid, attached.process.version
                    );
                    auto_parry_trace.write("attached", &details, now, true);
                    state.update(|current| {
                        current.connection = ConnectionStatus::Attached;
                        current.target_pid = Some(attached.process.pid);
                        current.target_version = Some(attached.process.version.clone());
                        current.target_universe_id = universe_id;
                        current.target_place_id = place_id;
                        current.error = None;
                    });
                    bounds = WindowBounds::default();
                    ball_events.connect(&attached.ball_connection(), &app);
                    session = Some(attached);
                    emit(&app, &state);
                }
                Err(error) => {
                    let details = format!("attach_error error={error}");
                    auto_parry_trace.write("attach_error", &details, now, false);
                    let searching =
                        error.contains("not found") || error.contains("window was not found");
                    state.update(|current| {
                        current.connection = if searching {
                            ConnectionStatus::Searching
                        } else {
                            ConnectionStatus::Error
                        };
                        current.target_pid = None;
                        current.target_version = None;
                        current.target_universe_id = None;
                        current.target_place_id = None;
                        current.error = (!searching).then_some(error);
                    });
                    emit(&app, &state);
                }
            }
        }
        handle_requests(
            &app,
            &state,
            &auth,
            &mut session,
            &mut active_game,
            &requests,
            &options.workspace,
            &mut recorder,
            &mut attach_enabled,
            &mut feature_keys,
            &mut renderer,
        );
        tick_active_game(&mut active_game, &state);
        if session.is_none() {
            ball_events.disconnect();
        }
        let Some(active) = session.as_mut() else {
            announced_staff.clear();
            game_focus_armed = false;
            focus_lost_at = None;
            reset_combat_event(
                &app,
                &mut last_combat,
                &mut emitted_combat_owner,
                &mut emitted_combat_error,
            );
            sync_menu_visibility(menu.as_ref(), &state, false, false, None, &mut menu_visible);
            sync_overlay_visibility(overlay.as_ref(), &state, false, &mut overlay_visible);
            thread::sleep(Duration::from_millis(10));
            continue;
        };
        if !active.process.is_alive() {
            auto_parry_trace.write("target_process_lost", "target_process_lost", now, true);
            if recorder.is_recording() {
                let _ = recorder.stop(Some(active));
                let _ = app.emit("app://recorder-state", recorder.state());
            }
            let cleanup_error =
                cleanup_profile(&app, &mut session, &mut active_game, &mut renderer);
            let auto_select_game = state.read(|current| current.settings.misc.auto_select_game);
            session = None;
            ball_events.disconnect();
            attach_enabled = auto_select_game;
            game_focus_armed = false;
            focus_lost_at = None;
            reset_combat_event(
                &app,
                &mut last_combat,
                &mut emitted_combat_owner,
                &mut emitted_combat_error,
            );
            sync_menu_visibility(menu.as_ref(), &state, false, false, None, &mut menu_visible);
            sync_overlay_visibility(overlay.as_ref(), &state, false, &mut overlay_visible);
            state.update(|current| {
                current.connection = if auto_select_game {
                    ConnectionStatus::Searching
                } else {
                    ConnectionStatus::Stopped
                };
                current.target_pid = None;
                current.target_version = None;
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
            auto_parry_trace.write(
                "client_bounds_unavailable",
                "client_bounds_unavailable",
                now,
                false,
            );
            game_focus_armed = false;
            focus_lost_at = None;
            active.clear_combat_input();
            active.clear_universal_input();
            reset_combat_event(
                &app,
                &mut last_combat,
                &mut emitted_combat_owner,
                &mut emitted_combat_error,
            );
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
        let target_focused = active.process.should_show_overlay();
        let capabilities = active_game
            .as_ref()
            .map(|game| game.capabilities())
            .unwrap_or_default();
        let game_active = active_game.is_some();
        if capabilities.recorder {
            update_recorder_key(
                &app,
                active,
                target_focused,
                &mut recorder,
                &mut recorder_key,
            );
        } else {
            recorder_key.down = false;
        }
        let menu_focused = is_app_focused();
        let ui_allowed = update_focus_gate(
            target_focused,
            menu_focused,
            now,
            &mut game_focus_armed,
            &mut focus_lost_at,
        );
        let focus_menu = toggle_menu(&app, &state, ui_allowed, &mut menu_key).unwrap_or(false);
        sync_menu_visibility(
            menu.as_ref(),
            &state,
            ui_allowed,
            focus_menu,
            Some(active.process.hwnd),
            &mut menu_visible,
        );
        let GameplayFrame {
            combat_active,
            ability_esp_active,
            universal_activity,
            universal_player_mods,
            combat_settings,
            auto_parry_settings,
        } = update_gameplay(GameplayContext {
            app: &app,
            state: &state,
            auth: &auth,
            active,
            capabilities,
            target_focused,
            menu_focused,
            bounds,
            recorder: &recorder,
            feature_keys: &mut feature_keys,
            now,
            last_combat_update: &mut last_combat_update,
            last_telemetry: &mut last_telemetry,
            last_combat: &mut last_combat,
            auto_parry_trace: &mut auto_parry_trace,
            last_universal_update: &mut last_universal_update,
            last_universal: &mut last_universal,
            last_universal_emit: &mut last_universal_emit,
            last_combat_emit: &mut last_combat_emit,
            emitted_combat_error: &mut emitted_combat_error,
            emitted_combat_owner: &mut emitted_combat_owner,
            ball_pos_heartbeat: &mut ball_pos_heartbeat,
        });

        if !update_modifiers(ModifierContext {
            app: &app,
            state: &state,
            auth: &auth,
            active,
            active_game: &active_game,
            capabilities,
            universal_player_mods: &universal_player_mods,
            game_active,
            target_focused,
            menu_focused,
            now,
            last_player_mods: &mut last_player_mods,
            last_player_mods_update: &mut last_player_mods_update,
            last_player_mods_emit: &mut last_player_mods_emit,
            last_fastflags: &mut last_fastflags,
            last_fastflag_update: &mut last_fastflag_update,
            last_fastflag_emit: &mut last_fastflag_emit,
        }) {
            continue;
        }
        update_presentation(PresentationContext {
            app: &app,
            state: &state,
            active,
            active_game: &mut active_game,
            capabilities,
            combat_settings: &combat_settings,
            ability_esp_active,
            game_active,
            target_focused,
            now,
            last_ranked_update: &mut last_ranked_update,
            last_players: &mut last_players,
            last_player_motion: &mut last_player_motion,
            last_render: &mut last_render,
            last_metrics: &mut last_metrics,
            last_rendered_at: &mut last_rendered_at,
            smoothed_fps: &mut smoothed_fps,
            renderer: &mut renderer,
            bounds,
            recorder: &mut recorder,
            last_recorder_sample: &mut last_recorder_sample,
            last_recorder_emit: &mut last_recorder_emit,
            last_telemetry: &last_telemetry,
            auto_parry_settings: &auto_parry_settings,
            announced_staff: &mut announced_staff,
        });
        sync_overlay_visibility(
            overlay.as_ref(),
            &state,
            target_focused && game_active,
            &mut overlay_visible,
        );

        let universal_busy = universal_activity.aimbot || universal_activity.triggerbot;
        wait_for_next_tick(
            high_resolution_timer.as_ref(),
            combat_active || universal_busy,
            recorder.is_recording(),
        );
    }
    shutdown_runtime(ShutdownContext {
        app: &app,
        state: &state,
        session: &mut session,
        active_game: &mut active_game,
        renderer: &mut renderer,
        recorder: &mut recorder,
        last_combat: &mut last_combat,
        emitted_combat_owner: &mut emitted_combat_owner,
        emitted_combat_error: &mut emitted_combat_error,
        overlay: overlay.as_ref(),
        overlay_visible: &mut overlay_visible,
        menu: menu.as_ref(),
        menu_visible: &mut menu_visible,
    });
}
