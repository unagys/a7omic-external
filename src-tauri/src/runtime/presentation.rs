use super::*;

pub(super) struct PresentationContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) active: &'a mut EngineSession,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) capabilities: GameCapabilities,
    pub(super) combat_settings: &'a AppSettings,
    pub(super) ability_esp_active: bool,
    pub(super) game_active: bool,
    pub(super) target_focused: bool,
    pub(super) now: Instant,
    pub(super) last_ranked_update: &'a mut Instant,
    pub(super) last_players: &'a mut Instant,
    pub(super) last_player_motion: &'a mut Instant,
    pub(super) last_render: &'a mut Instant,
    pub(super) last_metrics: &'a mut Instant,
    pub(super) last_rendered_at: &'a mut Option<Instant>,
    pub(super) smoothed_fps: &'a mut Option<f32>,
    pub(super) renderer: &'a mut Option<OverlayRenderer>,
    pub(super) bounds: WindowBounds,
    pub(super) recorder: &'a mut GameplayRecorder,
    pub(super) last_recorder_sample: &'a mut Instant,
    pub(super) last_recorder_emit: &'a mut Instant,
    pub(super) last_telemetry: &'a BallTelemetryDto,
    pub(super) auto_parry_settings: &'a AutoParrySettings,
    pub(super) announced_staff: &'a mut HashSet<String>,
}

pub(super) fn update_presentation(context: PresentationContext<'_>) {
    let PresentationContext {
        app,
        state,
        active,
        active_game,
        capabilities,
        combat_settings,
        ability_esp_active,
        game_active,
        target_focused,
        now,
        last_ranked_update,
        last_players,
        last_player_motion,
        last_render,
        last_metrics,
        last_rendered_at,
        smoothed_fps,
        renderer,
        bounds,
        recorder,
        last_recorder_sample,
        last_recorder_emit,
        last_telemetry,
        auto_parry_settings,
        announced_staff,
    } = context;
    if capabilities.ranked && now.duration_since(*last_ranked_update) >= Duration::from_millis(500)
    {
        *last_ranked_update = now;
        let ranked = active.update_ranked_tracker(combat_settings);
        let _ = app.emit("app://ranked-tracker-state", ranked);
    }

    let update_players = game_active && now.duration_since(*last_players) >= ROSTER_POLL_INTERVAL;
    let update_player_motion =
        game_active && now.duration_since(*last_player_motion) >= MOTION_POLL_INTERVAL;
    let render = game_active
        && target_focused
        && now.duration_since(*last_render) >= Duration::from_millis(16);
    if now.duration_since(*last_metrics) >= Duration::from_millis(250) {
        *last_metrics = now;
        active.update_metrics();
    }
    if !target_focused {
        *last_rendered_at = None;
        *smoothed_fps = None;
        active.set_render_fps(0.0);
    }
    if update_players || update_player_motion || render {
        let mut settings = state.read(|current| current.settings.clone());
        settings.esp.ability_esp = ability_esp_active;
        if recorder.is_recording() {
            settings.esp.ability_esp = true;
        }
        if update_players {
            *last_players = now;
            let result = active.update_players(&settings);
            if result.is_ok() {
                sync_staff_notices(app, active, settings.misc.staff_detection, announced_staff);
            }
            record_runtime_result(app, state, result);
        }
        if update_player_motion {
            *last_player_motion = now;
            active.refresh_positions();
        }
        if render {
            *last_render = now;
            let result = if let Some(renderer) = renderer.as_mut() {
                let frame = match active_game.as_mut() {
                    Some(game) => game.render(active, &settings, bounds),
                    None => Ok(RenderFrame::default()),
                };
                frame.and_then(|frame| renderer.render(&frame))
            } else {
                Ok(())
            };
            if result.is_ok()
                && renderer.is_some()
                && let Some(fps) = sample_fps(last_rendered_at, smoothed_fps, Instant::now())
            {
                active.set_render_fps(fps);
            }
            record_runtime_result(app, state, result);
        }
    }
    if capabilities.recorder
        && recorder.is_recording()
        && now.duration_since(*last_recorder_sample) >= Duration::from_millis(8)
    {
        *last_recorder_sample = now;
        if let Err(error) = recorder.observe(
            last_telemetry,
            active.recorder_world(),
            target_focused,
            auto_parry_settings.game_parry_key,
            auto_parry_settings.parry_type == ParryType::Mouse,
        ) {
            let _ = recorder.stop(Some(active));
            recorder.set_error(error.clone());
            state.update(|current| current.error = Some(format!("recording failed: {error}")));
            emit(app, state);
        }
    }
    if now.duration_since(*last_recorder_emit) >= Duration::from_millis(250) {
        *last_recorder_emit = now;
        let _ = app.emit("app://recorder-state", recorder.state());
    }
}
