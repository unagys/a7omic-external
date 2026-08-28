use super::*;

pub(super) fn tick_active_game(
    active_game: &mut Option<Box<dyn GameRuntime>>,
    state: &SharedState,
    settings: &AppSettings,
    now: Instant,
    last_maintenance: &mut Instant,
) -> GameDemand {
    let Some(game) = active_game.as_mut() else {
        return GameDemand::default();
    };
    let demand = game.demand(settings);
    let result = game.control(settings, now).and_then(|output| {
        let _ = output.wake_after;
        if now.saturating_duration_since(*last_maintenance) >= demand.maintenance_interval {
            *last_maintenance = now;
            game.maintenance(settings, now)?;
        }
        Ok(())
    });
    if let Err(error) = result {
        state.update(|current| {
            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error);
        });
    }
    demand
}

pub(super) struct GameplayFrame {
    pub(super) ability_esp_active: bool,
    pub(super) universal_player_mods: PlayerModsSettings,
    pub(super) combat_settings: Arc<AppSettings>,
    pub(super) auto_parry_settings: AutoParrySettings,
    pub(super) next_tick: Duration,
}

pub(super) struct GameplayContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) active: &'a mut EngineSession,
    pub(super) capabilities: GameCapabilities,
    pub(super) target_focused: bool,
    pub(super) menu_focused: bool,
    pub(super) bounds: WindowBounds,
    pub(super) recorder: &'a GameplayRecorder,
    pub(super) feature_keys: &'a mut FeatureKeys,
    pub(super) now: Instant,
    pub(super) last_combat_update: &'a mut Instant,
    pub(super) last_telemetry: &'a mut BallTelemetryDto,
    pub(super) last_combat: &'a mut CombatStateDto,
    pub(super) auto_parry_trace: &'a mut AutoParryTrace,
    pub(super) last_universal_update: &'a mut Instant,
    pub(super) last_universal: &'a mut UniversalStateDto,
    pub(super) last_universal_emit: &'a mut Instant,
    pub(super) last_combat_emit: &'a mut Instant,
    pub(super) emitted_combat_error: &'a mut Option<String>,
    pub(super) emitted_combat_owner: &'a mut CombatOwner,
    pub(super) ball_pos_heartbeat: &'a mut BallPosHeartbeat,
    pub(super) cadence: RuntimeCadence,
    pub(super) game_demand: GameDemand,
}

pub(super) fn update_gameplay(context: GameplayContext<'_>) -> GameplayFrame {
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
    if game_demand.dynamic_world {
        active.refresh_core_positions();
    }
    let (requested_activity, combat_guards, ability_esp_active, combat_settings) =
        if capabilities.combat {
            update_feature_keys(app, state, feature_keys)
        } else {
            (
                CombatActivity::default(),
                CombatGuards::default(),
                false,
                cached_settings(state, feature_keys),
            )
        };
    let (universal_activity, universal_player_mods, universal_settings) =
        if capabilities.universal_tools {
            if capabilities.violence_district {
                update_violence_district_keys(app, state, feature_keys)
            } else {
                update_universal_keys(app, state, feature_keys)
            }
        } else {
            (
                UniversalActivity::default(),
                PlayerModsSettings::default(),
                cached_settings(state, feature_keys),
            )
        };
    let (activity, recording_input) = if capabilities.combat {
        recording_activity(requested_activity, recorder.is_recording())
    } else {
        (CombatActivity::default(), false)
    };
    let auto_parry_settings = combat_settings.auto_parry.clone();
    let combat_requested = activity.auto_parry
        || activity.triggerbot
        || activity.ability_triggerbot
        || activity.auto_spam
        || activity.manual_spam;
    let combat_active = combat_requested && target_focused && !menu_focused;
    let combat_interval = combat_poll_interval(
        cadence,
        combat_active,
        last_telemetry.real_ball,
        last_telemetry.local_target,
        last_telemetry.conservative_tti_ms,
    );
    if capabilities.combat && now.duration_since(*last_combat_update) >= combat_interval {
        *last_combat_update = now;
        let input_allowed = auth.is_active()
            && target_focused
            && !menu_focused
            && (!recorder.is_recording() || recording_input);
        match active.update_combat(
            &combat_settings,
            activity,
            combat_guards,
            input_allowed,
            combat_interval.as_secs_f32() * 1_000.0,
            now,
        ) {
            Ok(update) => {
                *last_telemetry = update.ball;
                *last_combat = update.combat;
            }
            Err(error) => {
                active.clear_combat_input();
                last_telemetry.decision = "read_or_input_error".to_string();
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
        if auto_parry_trace.enabled() {
            let trace_state = format!(
                "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}",
                activity.auto_parry,
                activity.auto_spam,
                target_focused,
                menu_focused,
                input_allowed,
                last_telemetry.real_ball,
                last_telemetry.local_target,
                last_telemetry.local_alive,
                last_telemetry.decision,
                last_telemetry.pass_generation,
                last_telemetry.action_sequence,
                last_combat.owner,
                last_combat.last_input_result,
            );
            let trace_details = format!(
                "auto_parry active={} auto_spam_active={} focus={} menu={} input={} real_ball={} target={} alive={} decision={} would_fire={} distance={:?} speed={:?} tti_ms={:?} hard_lead_ms={:?} preferred_lead_ms={:?} cushion_ms={:?} timing_pressure={:?} timing_reason={} extra_distance={:?} generation={} phase={} sequence={:?} receipt={:?} combat_owner={:?} combat_source={:?} combat_receipt={:?} auto_spam_rps={:.1} auto_spam_armed={} closest_player={:?}",
                activity.auto_parry,
                activity.auto_spam,
                target_focused,
                menu_focused,
                input_allowed,
                last_telemetry.real_ball,
                last_telemetry.local_target,
                last_telemetry.local_alive,
                last_telemetry.decision,
                last_telemetry.would_fire,
                last_telemetry.distance,
                last_telemetry.derived_speed,
                last_telemetry.conservative_tti_ms,
                last_telemetry.required_lead_ms,
                last_telemetry.preferred_lead_ms,
                last_telemetry.context_cushion_ms,
                last_telemetry.timing_pressure,
                last_telemetry.timing_reason,
                last_telemetry.preferred_extra_distance,
                last_telemetry.pass_generation,
                last_telemetry.pass_phase,
                last_telemetry.action_sequence,
                last_telemetry.last_input_result,
                last_combat.owner,
                last_combat.last_action_source,
                last_combat.last_input_result,
                last_combat.auto_spam_actual_rps,
                last_combat.auto_spam_armed,
                last_combat.closest_player_distance,
            );
            auto_parry_trace.write(&trace_state, &trace_details, now, false);
        }
    }
    if !capabilities.combat {
        *last_telemetry = BallTelemetryDto::default();
        reset_combat_event(app, last_combat, emitted_combat_owner, emitted_combat_error);
    }
    let universal_interval =
        cadence.control_interval(false, universal_activity.busy(), false, None);
    if capabilities.universal_tools
        && now.duration_since(*last_universal_update) >= universal_interval
    {
        *last_universal_update = now;
        let input_allowed = auth.is_active() && target_focused && !menu_focused;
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
        let _ = app.emit("app://universal-state", &last_universal);
    }
    if capabilities.universal_tools
        && now.duration_since(*last_universal_emit) >= Duration::from_millis(50)
    {
        *last_universal_emit = now;
        let _ = app.emit("app://universal-state", &last_universal);
        if capabilities.violence_district {
            let _ = app.emit(
                "app://violence-district-state",
                active.violence_district_state(),
            );
        }
    }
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
    GameplayFrame {
        ability_esp_active,
        universal_player_mods,
        combat_settings,
        auto_parry_settings,
        next_tick: runtime_sleep_interval(
            cadence,
            combat_active,
            universal_activity.busy(),
            recorder.is_recording(),
            last_telemetry.conservative_tti_ms,
        ),
    }
}
