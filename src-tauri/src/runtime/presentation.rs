use super::*;
use std::borrow::Cow;

const __FRAME_DUE_TOLERANCE: Duration = Duration::from_micros(150);

fn frame_due(now: Instant, last: &mut Instant, interval: Duration) -> bool {
    let deadline = *last + interval;
    if now < deadline && deadline.duration_since(now) > __FRAME_DUE_TOLERANCE {
        return false;
    }
    *last = if now > deadline && now.duration_since(deadline) > interval {
        now
    } else {
        deadline
    };
    true
}

pub(super) struct PresentationContext<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) state: &'a SharedState,
    pub(super) active: &'a mut EngineSession,
    pub(super) active_game: &'a mut Option<Box<dyn GameRuntime>>,
    pub(super) capabilities: GameCapabilities,
    pub(super) combat_settings: &'a AppSettings,
    pub(super) ability_esp_active: bool,
    pub(super) game_active: bool,
    pub(super) urgent: bool,
    pub(super) target_focused: bool,
    pub(super) now: Instant,
    pub(super) last_ranked_update: &'a mut Instant,
    pub(super) last_players: &'a mut Instant,
    pub(super) last_player_motion: &'a mut Instant,
    pub(super) last_render: &'a mut Instant,
    pub(super) last_metrics: &'a mut Instant,
    pub(super) last_rendered_at: &'a mut Option<Instant>,
    pub(super) smoothed_fps: &'a mut Option<f32>,
    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) bounds: WindowBounds,
    pub(super) recorder: &'a mut GameplayRecorder,
    pub(super) last_recorder_sample: &'a mut Instant,
    pub(super) last_recorder_emit: &'a mut Instant,
    pub(super) last_telemetry: &'a BallTelemetryDto,
    pub(super) auto_parry_settings: &'a AutoParrySettings,
    pub(super) announced_staff: &'a mut HashSet<String>,
    pub(super) cadence: RuntimeCadence,
    pub(super) game_demand: GameDemand,
    pub(super) runtime_metrics: &'a RuntimeMetrics,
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
        urgent,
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
        cadence,
        game_demand,
        runtime_metrics,
    } = context;
    if let Some(renderer) = renderer.as_ref() {
        while let Some(event) = renderer.poll_event() {
            match event {
                PresentationEvent::Presented(presented_at) => {
                    if let Some(fps) = sample_fps(last_rendered_at, smoothed_fps, presented_at) {
                        active.set_render_fps(fps);
                    }
                }
                PresentationEvent::Failed(error) => {
                    record_runtime_result(
                        app,
                        state,
                        Err(format!("overlay render failed: {error}")),
                    );
                }
            }
        }
    }
    let mut maintenance_taken = false;
    if now.duration_since(*last_metrics) >= __LIVE_METRIC_INTERVAL {
        *last_metrics = now;
        active.update_metrics();
        maintenance_taken = true;
    }
    if game_active {
        match active.poll_player_scan() {
            Ok(true) => sync_staff_notices(
                app,
                state,
                active,
                combat_settings
                    .application
                    .preferences
                    .behavior
                    .staff_detection,
                announced_staff,
            ),
            Ok(false) => {}
            Err(error) => record_runtime_result(app, state, Err(error)),
        }
    }
    let update_players = game_active && now.duration_since(*last_players) >= ROSTER_POLL_INTERVAL;
    let update_player_motion = game_active
        && game_demand.full_skeleton
        && frame_due(now, last_player_motion, cadence.render_interval());
    let render =
        game_active && target_focused && frame_due(now, last_render, cadence.render_interval());
    if !target_focused {
        *last_rendered_at = None;
        *smoothed_fps = None;
        active.set_render_fps(0.0);
    }
    if update_players || update_player_motion || render {
        let ability_esp = ability_esp_active || recorder.is_recording();
        let settings = if combat_settings.esp.ability_esp == ability_esp {
            Cow::Borrowed(combat_settings)
        } else {
            let mut settings = combat_settings.clone();
            settings.esp.ability_esp = ability_esp;
            Cow::Owned(settings)
        };
        if render {
            let render_started = Instant::now();
            let result = if let Some(renderer) = renderer.as_ref() {
                let frame = match active_game.as_mut() {
                    Some(game) => game
                        .scene(active, settings.as_ref(), bounds)
                        .map(|scene| scene.frame),
                    None => Ok(RenderFrame::default()),
                };
                frame.and_then(|frame| renderer.submit(frame))
            } else {
                Ok(())
            };
            record_runtime_result(app, state, result);
            runtime_metrics.record_lane(
                RuntimeLane::Render,
                render_started.elapsed(),
                cadence.render_interval(),
            );
        }
        if urgent {
            return;
        }
        if update_player_motion {
            active.refresh_positions();
        }
        if update_players {
            *last_players = now;
            active.request_player_scan(settings.as_ref());
        }
    }
    if urgent {
        return;
    }
    if !maintenance_taken
        && capabilities.ranked
        && now.duration_since(*last_ranked_update) >= Duration::from_millis(500)
    {
        *last_ranked_update = now;
        let ranked = active.update_ranked_tracker(combat_settings);
        let _ = app.emit("app://ranked-tracker-state", ranked);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_due_keeps_the_phase_inside_the_final_spin_tolerance() {
        let origin = Instant::now();
        let interval = Duration::from_nanos(2_083_333);
        let mut last = origin;

        assert!(frame_due(
            origin + interval - Duration::from_micros(70),
            &mut last,
            interval,
        ));
        assert_eq!(last, origin + interval);
    }
}
