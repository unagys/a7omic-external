use crate::games::bladeball::esp;
use crate::offsets;
use crate::process::WindowBounds;
use crate::settings::AppSettings;
use crate::shared::frame::RenderFrame;
use crate::shared::math::Mat4;

use super::engine::anti_phantom_destination;
use super::*;

impl EngineSession {
    pub fn build_frame(
        &mut self,
        settings: &AppSettings,
        bounds: WindowBounds,
    ) -> Result<RenderFrame, String> {
        let players = self.services.players.snapshot();
        let matrix: Mat4 = self
            .process
            .read(self.addresses.render_engine + offsets::visual_engine::view_matrix())
            .map_err(string_error)?;
        let mut frame = esp::build_frame(
            &players.players,
            self.render_fps,
            self.ping_ms,
            &self.ball_telemetry,
            self.ball_peak_speed,
            matrix,
            settings,
            bounds,
        );
        let now_ms = crate::shared::time::unix_ms();
        if settings.ball_stats.parry_visualizer {
            self.parry_visualizer.draw(
                &mut frame.commands,
                self.local_position,
                matrix,
                bounds,
                &self.ball_telemetry,
                now_ms,
            );
        } else {
            self.parry_visualizer.hide();
        }
        let target = self.combat.cursor_target().filter(|target| {
            settings.ball_stats.debug_target
                && now_ms.saturating_sub(target.sampled_at_ms)
                    <= crate::games::bladeball::__target::__TARGET_MAX_AGE_MS
        });
        if let Some((target, player)) = target.and_then(|target| {
            players
                .players
                .iter()
                .find(|player| {
                    target.matches(player)
                        && player.health > 0.0
                        && now_ms.saturating_sub(player.updated_at_ms)
                            <= crate::games::bladeball::__target::__TARGET_MAX_AGE_MS
                })
                .map(|player| (target, player))
        }) {
            self.target_outline.submit(target, player, matrix, bounds);
            frame
                .commands
                .extend(self.target_outline.commands(target, bounds));
        } else {
            self.target_outline.clear();
        }
        Ok(frame)
    }

    pub(crate) fn observe_parry_visualizer(
        &mut self,
        diagnostics: &crate::games::bladeball::auto_parry::InputDiagnostics,
    ) {
        self.parry_visualizer.observe(diagnostics);
    }
}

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
        let selected = if input_allowed {
            self.process.client_bounds().and_then(|bounds| {
                self.cursor_viewport
                    .sample(
                        &self.process_session.process,
                        self.process_session.addresses.render_engine,
                        bounds,
                        now,
                    )
                    .ok()
                    .and_then(|viewport| {
                        if viewport.anchor_mode
                            == crate::games::universal::engine::ViewportAnchorMode::Free
                            && viewport.cursor.is_none()
                        {
                            return None;
                        }
                        crate::games::bladeball::__target::select_target(
                            &players.players,
                            self.addresses.local_player,
                            viewport.matrix,
                            bounds,
                            viewport.anchor,
                            settings.team_check,
                            self.combat.cursor_target(),
                            crate::shared::time::unix_ms(),
                        )
                    })
            })
        } else {
            None
        };
        self.combat
            .set_cursor_target(self.addresses.workspace, self.local_root_address, selected);
        let closest_player_distance = players
            .players
            .iter()
            .filter(|player| !settings.team_check || !player.teammate)
            .map(|player| player.distance)
            .filter(|distance| distance.is_finite())
            .min_by(f32::total_cmp);
        let mut update = self.combat.update(
            &self.process_session.process,
            self.process_session.addresses.workspace,
            self.process_session.addresses.local_player,
            self.ping_ms,
            self.render_fps,
            settings,
            activity,
            guards,
            &players,
            closest_player_distance,
            input_allowed,
            poll_interval_ms,
            now,
        )?;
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
        update.ball = self.ball_telemetry.clone();
        Ok(update)
    }

    fn teleport_near_phantom_ball(
        &self,
        ball_position: Vec3,
        input_allowed: bool,
    ) -> Result<(), String> {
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
        let local_position = self
            .process
            .read::<Vec3>(position_address)
            .map_err(string_error)?;
        let rotation = self
            .process
            .read::<crate::shared::math::Mat3>(rotation_address)
            .map_err(string_error)?;
        let destination = anti_phantom_destination(ball_position, local_position)
            .ok_or_else(|| "anti phantom teleport vector is invalid".to_string())?;

        if !self.process.target_foreground().unwrap_or(false) {
            return Err("anti phantom teleport lost focus before write".to_string());
        }
        self.process
            .write(position_address, &destination)
            .map_err(string_error)?;
        let read_back = self
            .process
            .read::<Vec3>(position_address)
            .map_err(string_error)?;
        let preserved_rotation = self
            .process
            .read::<crate::shared::math::Mat3>(rotation_address)
            .map_err(string_error)?;
        if read_back != destination || preserved_rotation != rotation {
            return Err(
                "anti phantom teleport read-back did not preserve the requested transform"
                    .to_string(),
            );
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

    pub(crate) fn combat_input_diagnostics(
        &mut self,
    ) -> crate::games::bladeball::auto_parry::InputDiagnostics {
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
