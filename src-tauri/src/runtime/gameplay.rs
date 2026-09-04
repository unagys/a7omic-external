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
    let result = game.control(settings, now).and_then(|()| {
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
    pub(super) universal_player_mods: PlayerModsSettings,
    pub(super) settings: Arc<AppSettings>,
    pub(super) next_tick: Duration,
}

pub(super) struct GameplayContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) active: &'a mut EngineSession,
    pub(super) target_focused: bool,
    pub(super) menu_focused: bool,
    pub(super) menu_open: bool,
    pub(super) bounds: WindowBounds,
    pub(super) feature_keys: &'a mut FeatureKeys,
    pub(super) now: Instant,
    pub(super) last_universal_update: &'a mut Instant,
    pub(super) last_universal: &'a mut UniversalStateDto,
    pub(super) last_universal_emit: &'a mut Instant,
    pub(super) cadence: RuntimeCadence,
    pub(super) game_demand: GameDemand,
}

pub(super) fn update_gameplay(context: GameplayContext<'_>) -> GameplayFrame {
    let GameplayContext {
        app,
        state,
        auth,
        active,
        target_focused,
        menu_focused,
        menu_open,
        bounds,
        feature_keys,
        now,
        last_universal_update,
        last_universal,
        last_universal_emit,
        cadence,
        game_demand,
    } = context;
    if game_demand.dynamic_world {
        active.refresh_core_positions();
    }
    let (activity, player_mods, settings) =
        update_universal_keys(app, state, feature_keys, game_demand.universal_tools);
    let control_interval = cadence.control_interval(
        game_demand.full_rate_control,
        game_demand.universal_tools && activity.busy(),
        false,
        None,
    );
    if game_demand.universal_tools && now.duration_since(*last_universal_update) >= control_interval
    {
        *last_universal_update = now;
        let input_allowed = auth.is_active() && target_focused && !menu_focused && !menu_open;
        *last_universal = active
            .update_universal(
                &settings.universal,
                feature_keys.settings_revision.unwrap_or_default(),
                activity,
                input_allowed,
                auth.is_active(),
                target_focused,
                menu_open,
                bounds,
                Duration::ZERO,
                cadence.render_interval().saturating_mul(2),
                cadence.render_interval(),
                control_interval,
                now,
            )
            .unwrap_or_else(|error| UniversalStateDto {
                active: true,
                input_allowed,
                aimbot_active: activity.aimbot,
                aimbot_status: "read_error".to_string(),
                aimbot_input_result: Some(error.clone()),
                silent_aim_active: activity.silent_aim,
                silent_aim_status: "read_error".to_string(),
                silent_aim_restore_error: Some(error.clone()),
                triggerbot_active: activity.triggerbot,
                triggerbot_status: "read_error".to_string(),
                triggerbot_input_result: Some(error),
                updated_at_ms: unix_ms(),
                ..Default::default()
            });
    } else if !game_demand.universal_tools {
        *last_universal = UniversalStateDto::default();
    }
    if now.duration_since(*last_universal_emit) >= Duration::from_millis(50) {
        *last_universal_emit = now;
        let _ = app.emit("app://universal-state", &last_universal);
    }
    GameplayFrame {
        universal_player_mods: player_mods,
        settings,
        next_tick: control_interval.min(cadence.render_interval()),
    }
}
