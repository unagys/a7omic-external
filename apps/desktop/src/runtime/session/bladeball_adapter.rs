use crate::games::bladeball::esp;
use crate::offsets;
use crate::process::WindowBounds;
use crate::settings::AppSettings;
use crate::shared::frame::RenderFrame;
use crate::shared::math::Mat4;

use super::engine::anti_phantom_destination;
use super::*;

#[allow(non_upper_case_globals)]
const game_fps_fresh_ms: u128 = 250;

fn frame_matrix(process: &dyn ProcessIo, render_engine: usize, settings: &AppSettings) -> Result<Mat4, String> {

    if !settings.esp.enabled
        && !settings.ball_stats.debug_target
        && !settings.ball_stats.parry_visualizer
        && !(settings.assist.binding.enabled && settings.assist.dribble_detection)
    {
        return Ok(Mat4::default());
    }
    let address = render_engine
        .checked_add(offsets::visual_engine::view_matrix())
        .ok_or("view matrix address overflow")?;

    read_value(process, address).map_err(string_error)

}

fn combat_frame_fps(
    fps: Option<f32>,
    sampled_at: Option<std::time::Instant>,
    now: std::time::Instant,
) -> (f32, &'static str) {

    if let Some(fps) = fps.filter(|fps| fps.is_finite() && *fps > 1.0)
        && sampled_at.is_some_and(|sampled| {

            now.saturating_duration_since(sampled).as_millis() <= game_fps_fresh_ms

        })
    {
        (fps, "game")
    } else {
        (60.0, "fallback_60")
    }

}

impl EngineSession {
    pub(crate) fn set_diagnostic_capture(&mut self, enabled: bool) {

        self.combat.set_diagnostic_capture(enabled);

    }

    pub(crate) fn diagnostic_balls(&self) -> &[BallTelemetryDto] {

        self.combat.diagnostic_balls()

    }

    pub(crate) fn next_spam_input(
        &self,
        settings: &AppSettings,
        activity: CombatActivity,
        now: std::time::Instant,
    ) -> Option<std::time::Instant> {

        self.combat.next_spam_input(settings, activity, now)

    }

    pub(crate) fn set_assist_refresh(&mut self, hz: f32) {

        self.combat.set_assist_refresh(hz);

    }

    pub fn build_frame(&mut self, settings: &AppSettings, bounds: WindowBounds) -> Result<RenderFrame, String> {

        let players = self.services.players.snapshot();
        let matrix = frame_matrix(&self.process, self.addresses.render_engine, settings)?;
        let mut frame = esp::build_frame(
            &players.players,
            self.roblox_fps.filter(|fps| {
                fps.is_finite()
                    && *fps >= 0.0
                    && self
                        .roblox_fps_sampled_at
                        .is_some_and(|sampled| sampled.elapsed().as_millis() <= game_fps_fresh_ms)
            }),
            self.ping_ms,
            &self.ball_telemetry,
            self.ball_peak_speed,
            matrix,
            settings,
            bounds,
        );
        let now_ms = crate::shared::time::unix_ms();
        crate::games::bladeball::assist::draw_detection(
            &mut frame.commands,
            &players.players,
            matrix,
            bounds,
            self.combat.assist_state(),
            &settings.assist,
            now_ms,
        );
        crate::games::bladeball::assist::draw(
            &mut frame.commands,
            bounds.width as f32,
            bounds.height as f32,
            self.combat.assist_state(),
            &settings.assist,
            now_ms,
        );
        let visualizer_enabled = settings.ball_stats.parry_visualizer;
        if visualizer_enabled && self.local_position.sampled_at().is_some() {
            self.parry_visualizer.draw(
                &mut frame.commands,
                self.local_position.position,
                matrix,
                bounds,
                &self.ball_telemetry,
                now_ms,
            );
        } else if !visualizer_enabled {
            self.parry_visualizer.hide();
        }
        let target = self.combat.cursor_target().filter(|target| {
            settings.ball_stats.debug_target
                && target.projected
                && now_ms.saturating_sub(target.sampled_at_ms) <= crate::games::bladeball::target::target_max_age_ms
        });
        if let Some((target, player)) = target.and_then(|target| {
            players
                .players
                .iter()
                .find(|player| {
                    target.matches(player)
                        && player.health > 0.0
                        && now_ms.saturating_sub(player.updated_at_ms)
                            <= crate::games::bladeball::target::target_max_age_ms
                })
                .map(|player| (target, player))
        }) {

            self.target_outline.submit(target, player, matrix, bounds);
            frame.commands.extend(self.target_outline.commands(target, bounds));

        } else {
            self.target_outline.clear();
        }
        crate::games::bladeball::assist::draw_flash(
            &mut frame.commands,
            bounds.width as f32,
            bounds.height as f32,
            self.combat.assist_state(),
            &settings.assist,
            now_ms,
        );
        Ok(frame)

    }

    pub(crate) fn observe_parry_visualizer(&mut self, diagnostics: &crate::services::input::InputDiagnostics) {

        self.parry_visualizer.observe(diagnostics);

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/bladeball_adapter/inline_tests.rs"]
mod tests;

impl EngineSession {
    pub fn update_combat(
        &mut self,
        settings: &AppSettings,
        activity: CombatActivity,
        guards: CombatGuards,
        input_allowed: bool,
        poll_interval_ms: f32,
        now: std::time::Instant,
    ) -> Result<CombatUpdate, String> {

        self.bladeball_debug_target = settings.ball_stats.debug_target && input_allowed;
        let players = self.services.players.snapshot();
        let select_cursor = activity.assist
            || activity.auto_parry
            || activity.triggerbot
            || activity.ability_triggerbot
            || activity.auto_spam
            || activity.manual_spam
            || settings.ball_stats.debug_target;
        let projection = if input_allowed && select_cursor {
            self.process.client_bounds().and_then(|bounds| {
                self.cursor_viewport
                    .sample(&self.process_session.process, self.process_session.addresses.render_engine, bounds, now)
                    .ok()
                    .and_then(|viewport| {

                        if viewport.anchor_mode == crate::games::universal::engine::ViewportAnchorMode::Free
                            && viewport.cursor.is_none()
                        {
                            return None;
                        }
                        Some((viewport.matrix, bounds, viewport.anchor))

                    })
            })
        } else {
            None
        };
        let selected = self.combat.select_cursor_target(
            &players.players,
            self.addresses.workspace,
            self.addresses.local_player,
            self.local_root_address,
            settings.team_check,
            activity,
            input_allowed,
            &self.ball_telemetry,
            projection,
            crate::shared::time::unix_ms(),
        );
        self.combat.set_cursor_target(self.addresses.workspace, self.local_root_address, selected);
        let closest_player_distance = players
            .players
            .iter()
            .filter(|player| !settings.team_check || !player.teammate)
            .filter_map(|player| player.distance)
            .filter(|distance| distance.is_finite())
            .min_by(f32::total_cmp);
        let (game_fps, frame_source) = combat_frame_fps(self.roblox_fps, self.roblox_fps_sampled_at, now);
        self.combat.set_local_caster(
            (guards.auto_parry.telekinesis_detection || guards.auto_parry.bounty_detection)
                .then(|| players.players.iter()
                    .find(|player| player.address == self.process_session.addresses.local_player)
                    .cloned().map(std::sync::Arc::new))
                .flatten(),
        );
        let mut update = self.combat.update(
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.local_player,
            self.ping_ms,
            Some(game_fps),
            settings,
            activity,
            guards,
            &players,
            closest_player_distance,
            input_allowed,
            poll_interval_ms,
            now,
        )?;
        update.ball.presentation_fps = self.render_fps;
        update.ball.presentation_fps_age_ms = self
            .render_fps_sampled_at
            .map(|sampled| now.saturating_duration_since(sampled).as_secs_f32() * 1_000.0);
        update.ball.game_fps = self.roblox_fps;
        update.ball.game_fps_age_ms = self
            .roblox_fps_sampled_at
            .map(|sampled| now.saturating_duration_since(sampled).as_secs_f32() * 1_000.0);
        update.ball.lead_frame_source = frame_source.to_string();
        update.ball.auto_curve_configured = settings.auto_parry.auto_curve_enabled;
        update.ball.auto_curve_hotkey_mode = settings.auto_parry.hotkey_mode;
        update.ball.auto_curve_binding_mode = Some(
            match settings.auto_parry.auto_curve_mode {

                crate::settings::FeatureMode::Hold => "hold",
                crate::settings::FeatureMode::Toggle => "toggle",

            }
            .to_string(),
        );
        if update.anti_phantom_teleport {

            let result = update
                .ball
                .position
                .ok_or_else(|| "anti phantom selected ball position is unavailable".to_string())
                .and_then(|ball_position| {

                    self.teleport_near_phantom_ball(ball_position, input_allowed)

                });
            update.ball.decision = if result.is_ok() {
                "phantom_teleported"
            } else {
                "phantom_teleport_failed"
            }
            .to_string();
            update.combat = self.combat.record_anti_phantom_teleport(result);

        }
        let display_speed = update.ball.stable_speed.or(update.ball.speed);
        if update.ball.ball_id != self.ball_peak_id {

            self.ball_peak_id = update.ball.ball_id.clone();
            self.ball_peak_speed = display_speed;

        } else if let Some(speed) = display_speed
            && self.ball_peak_speed.is_none_or(|peak| speed > peak)
        {
            self.ball_peak_speed = Some(speed);
        }
        self.ball_telemetry = update.ball.clone();
        Ok(update)

    }

    fn teleport_near_phantom_ball(&self, ball_position: Vec3, input_allowed: bool) -> Result<(), String> {

        if !input_allowed || !self.process.target_foreground().unwrap_or(false) {
            return Err("anti phantom teleport lost the foreground input gate".to_string());
        }
        let local_player = Instance::new(&self.process, self.addresses.local_player);
        let character = local_player
            .model()
            .map_err(string_error)?
            .ok_or_else(|| "anti phantom local character is unavailable".to_string())?;
        let root = character
            .find_child("HumanoidRootPart")
            .map_err(string_error)?
            .ok_or_else(|| "anti phantom local root is unavailable".to_string())?;
        let primitive = root
            .primitive()
            .map_err(string_error)?
            .ok_or_else(|| "anti phantom local root primitive is unavailable".to_string())?;
        let position_address = primitive
            .checked_add(offsets::primitive::position())
            .ok_or_else(|| "anti phantom position address overflow".to_string())?;
        let rotation_address = primitive
            .checked_add(offsets::primitive::rotation())
            .ok_or_else(|| "anti phantom rotation address overflow".to_string())?;
        let local_position = self.process.read::<Vec3>(position_address).map_err(string_error)?;
        let rotation = self.process.read::<crate::shared::math::Mat3>(rotation_address).map_err(string_error)?;
        let destination = anti_phantom_destination(ball_position, local_position)
            .ok_or_else(|| "anti phantom teleport vector is invalid".to_string())?;

        if !self.process.target_foreground().unwrap_or(false) {
            return Err("anti phantom teleport lost focus before write".to_string());
        }
        self.process.write(position_address, &destination).map_err(string_error)?;
        let read_back = self.process.read::<Vec3>(position_address).map_err(string_error)?;
        let preserved_rotation =
            self.process.read::<crate::shared::math::Mat3>(rotation_address).map_err(string_error)?;
        if read_back != destination || preserved_rotation != rotation {
            return Err("anti phantom teleport read-back did not preserve the requested transform".to_string());
        }

        Ok(())

    }

    pub fn clear_combat_input(&mut self) {

        self.combat.clear_input();
        self.target_outline.clear();

    }

    pub(crate) fn clear_cursor_target(&mut self) {

        self.combat.set_cursor_target(0, 0, None);
        self.target_outline.clear();

    }

    pub(crate) fn combat_input_diagnostics(&mut self) -> crate::services::input::InputDiagnostics {

        self.combat.input_diagnostics()

    }

    pub(crate) fn set_combat_input_guard(
        &mut self,
        revision: u64,
        guard: std::sync::Arc<dyn Fn() -> bool + Send + Sync>,
    ) {

        self.combat.set_input_guard(revision, guard);

    }
}
