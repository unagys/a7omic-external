use super::*;

#[cfg(debug_assertions)]
use super::trace;

mod frame;

pub(super) use frame::update_gameplay;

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
    pub(super) sample_players: bool,
    pub(super) universal_changed: bool,
    pub(super) universal_player_mods: PlayerModsSettings,
    pub(super) combat_settings: Arc<AppSettings>,
    pub(super) auto_parry_settings: AutoParrySettings,
    pub(super) next_tick: Duration,
    pub(super) next_input: Option<Instant>,
}

pub(super) fn player_samples_needed(
    capabilities: GameCapabilities,
    settings: &AppSettings,
    combat_requested: bool,
    ability_esp_active: bool,
    recording: bool,
    menu_open: bool,
) -> bool {

    if capabilities.universal_tools {
        return true;
    }
    if !capabilities.combat {
        return false;
    }
    let stats = &settings.ball_stats;

    combat_requested
        || ability_esp_active
        || recording
        || menu_open
        || settings.esp.enabled
        || settings.application.preferences.behavior.staff_detection
        || settings.ranked_tracker.enabled
        || stats.debug_target
        || stats.parry_visualizer
        || stats.targeting
        || stats.speed
        || stats.peak_speed
        || stats.distance
        || stats.dot
        || stats.curve_check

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

pub(super) fn combat_input_ready(fps: Option<f32>, menu_open: bool) -> bool {

    // unavailable telemetry is distinct from a verified frame-counter stall.
    !menu_open && fps.is_none_or(|fps| fps.is_finite() && fps > 0.0)

}
