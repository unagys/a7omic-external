use super::*;

const __frame_due_tolerance: Duration = Duration::from_micros(300);

pub(super) fn frame_due(now: Instant, last: &mut Instant, interval: Duration) -> bool {
    let deadline = *last + interval;
    if now < deadline && deadline.duration_since(now) > __frame_due_tolerance {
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
    pub(super) surface_focused: bool,
    pub(super) now: Instant,
    pub(super) last_players: &'a mut Instant,
    pub(super) last_render: &'a mut Instant,
    pub(super) last_metrics: &'a mut Instant,
    pub(super) renderer: &'a mut Option<PresentationWorker>,
    pub(super) bounds: WindowBounds,
    pub(super) announced_staff: &'a mut HashSet<String>,
    pub(super) cadence: RuntimeCadence,
    pub(super) runtime_metrics: &'a RuntimeMetrics,
}

pub(super) fn update_presentation(context: PresentationContext<'_>) {
    let PresentationContext {
        app,
        state,
        active,
        active_game,
        settings,
        surface_focused,
        now,
        last_players,
        last_render,
        last_metrics,
        renderer,
        bounds,
        announced_staff,
        cadence,
        runtime_metrics,
    } = context;
    let mut presentation_error = None;
    if let Some(renderer) = renderer.as_ref() {
        while let Some(event) = renderer.poll_event() {
            match event {
                PresentationEvent::Presented(fps) => active.set_render_fps(fps),
                PresentationEvent::Failed(error) => {
                    presentation_error = Some(error);
                    break;
                }
            }
        }
    }
    if let Some(error) = presentation_error {
        renderer.take();
        record_runtime_result(app, state, Err(format!("overlay render failed: {error}")));
    }
    if now.duration_since(*last_metrics) >= __live_metric_interval {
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
    let update_players = now.duration_since(*last_players) >= __roster_poll_interval;
    let render = surface_focused && frame_due(now, last_render, cadence.render_interval());
    if !surface_focused {
        active.set_render_fps(0.0);
        if let Some(renderer) = renderer.as_mut() {
            record_runtime_result(app, state, renderer.clear().map(|_| ()));
        }
    }
    if render {
        let target_generation = state.read(|current| current.target_generation.clone());
        if let Some(generation) = target_generation.as_deref() {
            crate::services::external_luavm::tick_scheduler_frame(generation, now);
        }
        if let Some(renderer) = renderer.as_mut() {
            let frame = match active_game.as_mut() {
                Some(game) => game
                    .scene(active, settings, bounds)
                    .map(|scene| scene.frame),
                None => Ok(RenderFrame::default()),
            };
            let result = frame.and_then(|mut frame| {
                if let Some(generation) = target_generation.as_deref() {
                    crate::services::external_luavm::append_external_drawings(
                        &mut frame, generation, bounds,
                    );
                }
                runtime_metrics.record_frame(&frame);
                renderer.submit(frame)
            });
            record_runtime_result(app, state, result);
        }
    }
    if update_players {
        *last_players = now;
        let profile = active_game.as_ref().map(|game| game.profile());
        let enrichment = active_game
            .as_ref()
            .and_then(|game| game.player_enrichment(settings));
        active.request_player_scan(settings, profile, enrichment);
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
