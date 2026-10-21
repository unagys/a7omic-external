use super::*;

pub(in super::super) fn update_gameplay(context: GameplayContext<'_>) -> GameplayFrame {

    let GameplayContext {
        app,
        state,
        auth,
        active,
        capabilities,

        target_focused,
        menu_focused,
        bounds,

        recorder,
        feature_keys,
        now,

        last_combat_update,
        last_telemetry,
        last_combat,
        auto_parry_trace,

        last_universal_update,
        last_universal,

        last_universal_emit,
        last_combat_emit,
        emitted_combat_error,
        emitted_combat_owner,
        ball_pos_heartbeat,

        cadence,
        game_demand,
    } = context;

    let mut elapsed = [Duration::ZERO; 6];
    let mut stage_started = Instant::now();
    let (requested_activity, combat_guards, ability_esp_active, combat_settings) = if capabilities.combat {
        update_feature_keys(app, state, feature_keys)
    } else {
        (CombatActivity::default(), CombatGuards::default(), false, cached_settings(state, feature_keys))
    };

    let (universal_activity, universal_player_mods, universal_settings) = if capabilities.universal_tools {
        if capabilities.violence_district {
            update_violence_district_keys(app, state, feature_keys)
        } else {
            update_universal_keys(app, state, feature_keys)
        }
    } else {
        (UniversalActivity::default(), PlayerModsSettings::default(), cached_settings(state, feature_keys))
    };

    let (activity, recording_input) = if capabilities.combat {
        recording_activity(requested_activity, recorder.is_recording())
    } else {
        (CombatActivity::default(), false)
    };

    let auto_parry_settings = combat_settings.auto_parry.clone();
    let menu_open = state.read(|current| current.menu_open);
    let combat_requested = activity.assist
        || activity.auto_parry
        || activity.triggerbot
        || activity.ability_triggerbot
        || activity.auto_spam
        || activity.manual_spam;
    let sample_players = player_samples_needed(
        capabilities,
        &combat_settings,
        combat_requested,
        ability_esp_active,
        recorder.is_recording(),
        menu_open,
    );
    elapsed[1] = stage_started.elapsed();
    stage_started = Instant::now();
    active.set_player_sampling(sample_players);
    let sampling_error = if game_demand.dynamic_world && sample_players {
        active.refresh_core_positions().err()
    } else {
        None
    };
    let samples_available = sampling_error.is_none();
    if let Some(error) = sampling_error {

        active.suspend_target();
        state.update(|current| {

            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error);

        });

    }
    elapsed[0] = stage_started.elapsed();
    stage_started = Instant::now();
    let combat_active = combat_requested && target_focused && !menu_focused && !menu_open;
    let trigger_target = activity.triggerbot
        && last_telemetry.real_ball
        && last_telemetry.local_target
        && last_telemetry.snapshot_consistent;

    let combat_interval = combat_poll_interval(
        cadence,
        combat_active,
        last_telemetry.real_ball,
        last_telemetry.local_target,
        last_telemetry.conservative_tti_ms,
        trigger_target,
        last_combat.triggerbot_pending_ms,
    );
    let combat_interval = if combat_settings.assist.binding.enabled {
        combat_interval.min(cadence.render_interval())
    } else {
        combat_interval
    };

    let input_ready = combat_input_ready(active.roblox_fps, menu_open);
    let target_ready =
        !combat_active || crate::services::input::output::target_foreground_ready(active.process.hwnd.0 as usize);
    let spam_allowed = capabilities.combat
        && combat_active
        && input_ready
        && target_ready
        && samples_available
        && auth.is_active()
        && (!recorder.is_recording() || recording_input);
    elapsed[1] += stage_started.elapsed();
    stage_started = Instant::now();
    let input_at = spam_allowed.then(|| active.next_spam_input(&combat_settings, activity, now)).flatten();

    if capabilities.combat && combat_update_due(*last_combat_update, now, combat_interval, input_at) {

        let expected_interval = combat_wake_interval(combat_interval, input_at, *last_combat_update);
        *last_combat_update = now;
        let input_gate_reason = if !auth.is_active() {
            "auth_inactive"
        } else if !samples_available {
            "motion_sample_error"
        } else if !target_focused {
            "target_unfocused"
        } else if menu_focused {
            "menu_focused"
        } else if menu_open {
            "menu_open"
        } else if !input_ready {
            "target_not_rendering"
        } else if !target_ready {
            "target_unfocused"
        } else if recorder.is_recording() && !recording_input {
            "recording_shadow"
        } else {
            "allowed"
        };
        let input_allowed = input_gate_reason == "allowed";
        let update_started = Instant::now();
        active.set_diagnostic_capture(auto_parry_trace.enabled());

        active.set_assist_refresh(cadence.refresh_hz());
        let revision = feature_keys.settings_revision.unwrap_or_default();
        let expected_pid = active.process.pid;
        let expected_hwnd = active.process.hwnd.0 as usize;
        let expected_profile = state.read(|current| current.selected_game);
        let dispatch_guard = feature_keys.combat_input_guard(
            revision,
            expected_pid,
            expected_hwnd,
            expected_profile,
            active.target_generation(),
            || {

                let dispatch_state = state.clone();
                Arc::new(move || {

                    // recheck target focus after any deferred input wait.
                    #[cfg(debug_assertions)]
                    if super::trace::input_pause_remaining_ms() != 0 {
                        return false;
                    }
                    if !crate::services::input::output::target_foreground_ready(expected_hwnd) {
                        return false;
                    }
                    dispatch_state.read(|current| {
                        current.settings_revision == revision
                            && !current.menu_open
                            && current.target_pid == Some(expected_pid)
                            && current.target_identity_verified
                            && current.selected_game == expected_profile
                            && current.profile_status == ProfileStatus::Active
                    })

                })

            },
        );
        active.set_combat_input_guard(revision, dispatch_guard);

        auto_parry_trace.record_settings(revision, &combat_settings);
        match active.update_combat(
            &combat_settings,
            activity,
            combat_guards,
            input_allowed,
            expected_interval.as_secs_f32() * 1_000.0,
            now,
        ) {

            Ok(update) => {

                *last_telemetry = update.ball;
                *last_combat = update.combat;

            }
            Err(error) => {

                active.clear_combat_input();
                last_telemetry.decision = "read_or_input_error".to_string();
                active.ball_telemetry.decision = last_telemetry.decision.clone();
                last_telemetry.last_input_result = Some(error.clone());
                last_telemetry.updated_at_ms = unix_ms();
                *last_combat = CombatStateDto {
                    activity,
                    last_input_result: Some(error),
                    updated_at_ms: unix_ms(),
                    ..Default::default()
                };

            }

        }

        let input_started = Instant::now();
        let input = active.combat_input_diagnostics();
        active.observe_parry_visualizer(&input);
        last_combat.input = input;
        auto_parry_trace.record_combat(
            update_started,
            active.process.pid,
            feature_keys.settings_revision.unwrap_or_default(),
            target_focused,
            menu_focused,
            input_allowed,
            input_gate_reason,
            last_telemetry,
            last_combat,
            active.diagnostic_balls(),
        );
        elapsed[3] = input_started.elapsed();

    }

    elapsed[2] = stage_started.elapsed().saturating_sub(elapsed[3]);
    stage_started = Instant::now();
    if !capabilities.combat {

        *last_telemetry = BallTelemetryDto::default();
        reset_combat_event(app, last_combat, emitted_combat_owner, emitted_combat_error);

    }

    let universal_interval = cadence.control_interval(false, universal_activity.busy(), false, None);
    let mut universal_changed = false;
    if capabilities.universal_tools && now.duration_since(*last_universal_update) >= universal_interval {

        *last_universal_update = now;
        universal_changed = true;
        let input_allowed = samples_available && auth.is_active() && target_focused && !menu_focused;
        let update = if capabilities.violence_district {
            active
                .update_violence_district(
                    &universal_settings.violence_district,
                    universal_activity,
                    input_allowed,
                    bounds,
                    Duration::ZERO,
                    cadence.render_interval().saturating_mul(2),
                    now,
                )
                .map(|(universal, _)| universal)
        } else {
            active.update_universal(
                &universal_settings.universal,
                feature_keys.settings_revision.unwrap_or_default(),
                universal_activity,
                input_allowed,
                auth.is_active(),
                target_focused,
                menu_focused,
                bounds,
                Duration::ZERO,
                cadence.render_interval().saturating_mul(2),
                cadence.render_interval(),
                universal_interval,
                now,
            )
        };
        *last_universal = update.unwrap_or_else(|error| UniversalStateDto {
            active: true,
            input_allowed,
            aimbot_active: universal_activity.aimbot,
            aimbot_status: "read_error".to_string(),
            aimbot_input_result: Some(error.clone()),
            silent_aim_active: universal_activity.silent_aim,
            silent_aim_status: "read_error".to_string(),
            silent_aim_restore_error: Some(error.clone()),
            triggerbot_active: universal_activity.triggerbot,
            triggerbot_status: "read_error".to_string(),
            triggerbot_input_result: Some(error),
            updated_at_ms: unix_ms(),
            ..Default::default()
        });

    } else if !capabilities.universal_tools && *last_universal != UniversalStateDto::default() {

        *last_universal = UniversalStateDto::default();
        universal_changed = true;
        let _ = app.emit("app://universal-state", &last_universal);

    }

    if capabilities.universal_tools && now.duration_since(*last_universal_emit) >= Duration::from_millis(50) {

        *last_universal_emit = now;
        let _ = app.emit("app://universal-state", &last_universal);
        if capabilities.violence_district {
            let _ = app.emit("app://violence-district-state", active.violence_district_state());
        }

    }

    elapsed[4] = stage_started.elapsed();
    stage_started = Instant::now();
    let combat_error = combat_error_key(last_combat.last_input_result.as_deref());
    let combat_error_changed = combat_error != *emitted_combat_error;
    let combat_owner_changed = last_combat.owner != *emitted_combat_owner;
    if capabilities.combat
        && (combat_error_changed
            || combat_owner_changed
            || now.duration_since(*last_combat_emit) >= Duration::from_millis(100))
    {

        *last_combat_emit = now;
        *emitted_combat_owner = last_combat.owner;
        *emitted_combat_error = combat_error;
        let _ = app.emit("app://combat-state", &last_combat);

    }

    if capabilities.combat && ball_pos_heartbeat.due(now) {
        let _ = app.emit("app://ball-state", &last_telemetry);
    }

    let next_input = spam_allowed.then(|| active.next_spam_input(&combat_settings, activity, Instant::now())).flatten();

    let frame = GameplayFrame {
        ability_esp_active,
        sample_players,
        universal_changed,
        universal_player_mods,
        combat_settings,
        auto_parry_settings,
        next_tick: combat_wake_interval(
            runtime_sleep_interval(
                cadence,
                combat_active,
                universal_activity.busy(),
                recorder.is_recording(),
                last_telemetry.conservative_tti_ms,
            )
            .min(combat_interval),
            next_input,
            Instant::now(),
        ),
        next_input,
    };
    elapsed[5] = stage_started.elapsed();
    auto_parry_trace.record_gameplay(now, elapsed, cadence.render_interval());
    frame

}
