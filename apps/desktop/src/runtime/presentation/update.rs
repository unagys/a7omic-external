use std::borrow::Cow;

use super::*;

pub(in crate::runtime) fn update_presentation(context: PresentationContext<'_>) {

    let PresentationContext {
        app,
        state,
        active,
        active_game,
        capabilities,
        combat_settings,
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
        auto_parry_settings,
        announced_staff,
        cadence,
        game_demand,
        runtime_metrics,
    } = context;
    if let Some(renderer) = renderer.as_ref() {

        renderer.set_cadence(cadence);
        while let Some(event) = renderer.poll_event() {
            match event {

                PresentationEvent::Presented(presented_at) => {

                    crate::services::external_luavm::tick_scheduler_frame(active.target_generation(), presented_at);
                    let fps = runtime_metrics.present_fps();
                    active.set_render_fps(fps);

                }
                PresentationEvent::Failed(error) => {
                    record_runtime_result(app, state, Err(format!("overlay render failed: {error}")));
                }

            }
        }

    }
    let mut maintenance_taken = false;
    if now.duration_since(*last_metrics) >= live_metric_interval {

        *last_metrics = now;
        active.update_metrics();
        maintenance_taken = true;

    }
    if game_active && sample_players {
        match active.poll_player_scan() {

            Ok(true) => sync_staff_notices(
                app,
                state,
                active,
                combat_settings.application.preferences.behavior.staff_detection,
                announced_staff,
            ),
            Ok(false) => {}
            Err(error) => record_runtime_result(app, state, Err(error)),

        }
    }
    let update_players = game_active && sample_players && now.duration_since(*last_players) >= roster_poll_interval;
    let update_player_motion = game_active
        && sample_players
        && game_demand.full_skeleton
        && frame_due(now, last_player_motion, cadence.render_interval());
    let render = game_active && target_focused && frame_due(now, last_render, cadence.render_interval());
    if !target_focused {
        active.set_render_fps(0.0);
    }
    if !target_focused || state.read(|current| current.menu_open) {
        active.clear_cursor_target();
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

                    Some(game) => game.scene(active, settings.as_ref(), bounds).map(|scene| scene.frame),
                    None => Ok(RenderFrame::default()),

                };
                frame.and_then(|mut frame| {

                    crate::services::external_luavm::append_external_drawings(
                        &mut frame,
                        active.target_generation(),
                        bounds,
                    );
                    renderer.submit(frame)

                })

            } else {
                Ok(())
            };
            record_runtime_result(app, state, result);
            runtime_metrics.record_lane(RuntimeLane::Render, render_started.elapsed(), cadence.render_interval());

        }
        if urgent {
            return;
        }
        if update_player_motion {
            active.refresh_positions(capabilities.universal_tools);
        }
        if update_players {

            *last_players = now;
            active.request_player_scan(settings.as_ref(), capabilities.avatar_visuals);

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
