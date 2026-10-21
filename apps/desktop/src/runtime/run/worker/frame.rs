use super::*;

pub(super) struct FrameContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) auth: &'a AuthControl,
    pub(super) options: &'a RuntimeOptions,
    pub(super) overlay: &'a Window,
    pub(super) runtime_metrics: &'a RuntimeMetrics,
    pub(super) active: &'a mut EngineSession,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,

    pub(super) capabilities: GameCapabilities,
    pub(super) game_active: bool,
    pub(super) target_focused: bool,
    pub(super) menu_focused: bool,
    pub(super) bounds: WindowBounds,
    pub(super) now: Instant,
    pub(super) cadence: RuntimeCadence,
    pub(super) game_demand: GameDemand,

    pub(super) recorder: &'a mut GameplayRecorder,
    pub(super) feature_keys: &'a mut FeatureKeys,
    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) auto_parry_trace: &'a mut AutoParryTrace,

    pub(super) last_combat_update: &'a mut Instant,
    pub(super) last_telemetry: &'a mut BallTelemetryDto,
    pub(super) last_combat: &'a mut CombatStateDto,
    pub(super) last_combat_emit: &'a mut Instant,
    pub(super) emitted_combat_error: &'a mut Option<String>,
    pub(super) emitted_combat_owner: &'a mut CombatOwner,
    pub(super) ball_pos_heartbeat: &'a mut BallPosHeartbeat,
    pub(super) last_universal_update: &'a mut Instant,
    pub(super) last_universal: &'a mut UniversalStateDto,
    pub(super) last_universal_emit: &'a mut Instant,

    pub(super) last_ranked_update: &'a mut Instant,
    pub(super) last_players: &'a mut Instant,
    pub(super) last_player_motion: &'a mut Instant,
    pub(super) last_render: &'a mut Instant,
    pub(super) last_metrics: &'a mut Instant,
    pub(super) last_recorder_sample: &'a mut Instant,
    pub(super) last_recorder_emit: &'a mut Instant,
    pub(super) announced_staff: &'a mut HashSet<String>,

    pub(super) last_player_mods: &'a mut PlayerModsStateDto,
    pub(super) last_player_mods_update: &'a mut Instant,
    pub(super) last_player_mods_emit: &'a mut Instant,
    pub(super) last_fastflags: &'a mut FastFlagStateDto,
    pub(super) last_fastflag_update: &'a mut Instant,
    pub(super) last_fastflag_emit: &'a mut Instant,
    pub(super) active_fastflags: &'a mut FastFlagSettings,

    pub(super) last_performance_emit: &'a mut Instant,
    pub(super) high_resolution_timer: Option<&'a HighResolutionTimer>,
    pub(super) tick_deadline: &'a mut Instant,
    pub(super) overlay_visible: &'a mut bool,
}

pub(super) fn run_frame(context: FrameContext<'_>) {

    let FrameContext {
        app,
        state,
        auth,
        options,
        overlay,
        runtime_metrics,
        active,
        active_game,

        capabilities,
        game_active,
        target_focused,
        menu_focused,
        bounds,
        now,
        cadence,
        game_demand,

        recorder,
        feature_keys,
        renderer,
        auto_parry_trace,

        last_combat_update,
        last_telemetry,
        last_combat,
        last_combat_emit,
        emitted_combat_error,
        emitted_combat_owner,
        ball_pos_heartbeat,
        last_universal_update,
        last_universal,
        last_universal_emit,

        last_ranked_update,
        last_players,
        last_player_motion,
        last_render,
        last_metrics,
        last_recorder_sample,
        last_recorder_emit,
        announced_staff,

        last_player_mods,
        last_player_mods_update,
        last_player_mods_emit,
        last_fastflags,
        last_fastflag_update,
        last_fastflag_emit,
        active_fastflags,

        last_performance_emit,
        high_resolution_timer,
        tick_deadline,
        overlay_visible,
    } = context;

    let control_started = Instant::now();
    let GameplayFrame {
        ability_esp_active,
        sample_players,
        universal_changed,
        universal_player_mods,
        combat_settings,
        auto_parry_settings,
        next_tick,
        next_input,
    } = update_gameplay(GameplayContext {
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
    });

    let control_elapsed = control_started.elapsed();
    runtime_metrics.record_lane(RuntimeLane::Control, control_elapsed, next_tick);

    if universal_changed {
        *options.universal_state.write() = last_universal.clone();
    }

    let maintenance_started = Instant::now();
    let urgent = next_tick <= Duration::from_millis(1);
    update_presentation(PresentationContext {
        app,
        state,
        active,
        active_game,

        capabilities,
        combat_settings: combat_settings.as_ref(),
        ability_esp_active,
        sample_players,
        game_active,
        urgent,
        target_focused,

        now,
        last_ranked_update,
        last_players,
        last_player_motion,
        last_render,
        last_metrics,

        renderer,
        bounds,

        recorder,
        last_recorder_sample,
        last_recorder_emit,
        last_telemetry,
        auto_parry_settings: &auto_parry_settings,
        announced_staff,

        cadence,
        game_demand,
        runtime_metrics,
    });

    if !update_modifiers(ModifierContext {
        app,
        state,
        auth,
        active,
        active_game,

        capabilities,
        universal_player_mods: &universal_player_mods,
        settings: combat_settings.as_ref(),
        cadence,
        game_active,
        urgent,
        target_focused,
        menu_focused,
        now,

        last_player_mods,
        last_player_mods_update,
        last_player_mods_emit,

        last_fastflags,
        last_fastflag_update,
        last_fastflag_emit,
        active_fastflags,
    }) {

        record_maintenance(runtime_metrics, maintenance_started, cadence);
        let interval = combat_wake_interval(next_tick, next_input, Instant::now());
        wait_for_next_tick(high_resolution_timer, tick_deadline, interval);
        return;

    }

    record_maintenance(runtime_metrics, maintenance_started, cadence);

    if now.duration_since(*last_performance_emit) >= live_metric_interval {

        *last_performance_emit = now;
        publish_runtime_performance(
            app,
            state,
            options,
            renderer,
            cadence,
            last_universal,
            recorder.dropped_samples(),
            active.roblox_fps,
            active.ping_ms,
            auto_parry_trace,
        );

    }

    let show_overlay = target_focused && game_active;
    set_presentation_visible(renderer, show_overlay);
    sync_overlay_visibility(overlay, state, show_overlay, overlay_visible);
    let interval = combat_wake_interval(next_tick, next_input, Instant::now());
    wait_for_next_tick(high_resolution_timer, tick_deadline, interval);

}
