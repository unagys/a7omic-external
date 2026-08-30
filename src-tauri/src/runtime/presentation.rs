use super::*;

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
    pub(super) settings: &'a AppSettings,
    pub(super) target_focused: bool,
    pub(super) now: Instant,
    pub(super) last_players: &'a mut Instant,
    pub(super) last_player_motion: &'a mut Instant,
    pub(super) last_render: &'a mut Instant,
    pub(super) last_metrics: &'a mut Instant,
    pub(super) last_rendered_at: &'a mut Option<Instant>,
    pub(super) smoothed_fps: &'a mut Option<f32>,
    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) bounds: WindowBounds,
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
        settings,
        target_focused,
        now,
        last_players,
        last_player_motion,
        last_render,
        last_metrics,
        last_rendered_at,
        smoothed_fps,
        renderer,
        bounds,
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
    if now.duration_since(*last_metrics) >= __LIVE_METRIC_INTERVAL {
        *last_metrics = now;
        active.update_metrics();
    }
    match active.poll_player_scan() {
        Ok(Some(snapshot)) => {
            if let Some(game) = active_game.as_mut() {
                if let Err(error) = game.player_roster_committed(settings, &snapshot) {
                    record_runtime_result(app, state, Err(error));
                }
            }
            sync_staff_notices(
                app,
                state,
                active,
                settings.application.preferences.behavior.staff_detection,
                announced_staff,
            );
        }
        Ok(None) => {}
        Err(error) => record_runtime_result(app, state, Err(error)),
    }
    let update_players = now.duration_since(*last_players) >= ROSTER_POLL_INTERVAL;
    let update_player_motion = game_demand.full_skeleton
        && frame_due(now, last_player_motion, cadence.render_interval());
    let render = target_focused && frame_due(now, last_render, cadence.render_interval());
    if !target_focused {
        *last_rendered_at = None;
        *smoothed_fps = None;
        active.set_render_fps(0.0);
    }
    if render {
        let render_started = Instant::now();
        let result = if let Some(renderer) = renderer.as_ref() {
            let frame = match active_game.as_mut() {
                Some(game) => game.scene(active, settings, bounds).map(|scene| scene.frame),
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
    if update_player_motion {
        active.refresh_positions();
    }
    if update_players {
        *last_players = now;
        let enrichment = active_game
            .as_ref()
            .and_then(|game| game.player_enrichment(settings));
        active.request_player_scan(settings, enrichment);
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
