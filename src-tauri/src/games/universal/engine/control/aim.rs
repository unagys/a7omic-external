use super::*;

impl UniversalEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_aimbot(
        &mut self,
        players: &[PlayerData],
        local_position: Vec3,
        matrix: Mat4,
        bounds: WindowBounds,
        crosshair: Vec2,
        camera: Option<CameraAccess<'_>>,
        settings: &UniversalAimbotSettings,
        active: bool,
        prediction_active: bool,
        shake_active: bool,
        input_allowed: bool,
        now: Instant,
        part_seed: u64,
    ) {
        if !active {
            self.sticky_target = None;
            self.reacquire_blocked = false;
            self.state.aimbot_status = "disabled".to_string();
            return;
        }
        if settings.wallcheck {
            self.sticky_target = None;
            self.state.aimbot_status = "wallcheck_unavailable".to_string();
            return;
        }

        let mut effective = settings.clone();
        effective.prediction_enabled = prediction_active;
        effective.shake_enabled = shake_active;
        let sticky = settings
            .sticky_aim
            .then_some(self.sticky_target)
            .flatten()
            .and_then(|id| {
                players
                    .iter()
                    .find(|player| player.address == id)
                    .and_then(|player| {
                        project_target(
                            player,
                            local_position,
                            matrix,
                            bounds,
                            &effective,
                            crosshair,
                            false,
                            part_seed,
                        )
                    })
            });
        let selected = sticky.or_else(|| {
            if settings.dont_reacquire && self.reacquire_blocked {
                None
            } else {
                players
                    .iter()
                    .filter_map(|player| {
                        project_target(
                            player,
                            local_position,
                            matrix,
                            bounds,
                            &effective,
                            crosshair,
                            true,
                            part_seed,
                        )
                    })
                    .min_by(|left, right| {
                        aim_metric(left, settings.aim_logic)
                            .total_cmp(&aim_metric(right, settings.aim_logic))
                            .then_with(|| left.player.address.cmp(&right.player.address))
                    })
            }
        });

        let Some(selected) = selected else {
            if self.sticky_target.take().is_some() && settings.dont_reacquire {
                self.reacquire_blocked = true;
            }
            self.state.aimbot_status = if self.reacquire_blocked {
                "reacquire_blocked"
            } else {
                "no_target"
            }
            .to_string();
            return;
        };

        self.sticky_target = Some(selected.player.address);
        self.state.aimbot_target = Some(selected.player.name.clone());
        self.state.aimbot_screen_distance = Some(selected.screen_distance);
        self.state.aimbot_prediction_point = Some(selected.predicted_screen);
        if !input_allowed {
            self.state.aimbot_status = "input_blocked".to_string();
            return;
        }
        if self.aimbot_backoff_until.is_some_and(|until| now < until) {
            self.state.aimbot_status = "input_backoff".to_string();
            return;
        }

        match effective.aiming_method {
            UniversalAimingMethod::Memory => {
                let Some(camera) = camera else {
                    self.state.aimbot_status = "camera_unavailable".to_string();
                    self.state.aimbot_input_result =
                        Some("current camera could not be resolved".to_string());
                    return;
                };
                match aim_camera(camera, selected.predicted_world, effective.smoothness) {
                    Ok(()) => {
                        self.aimbot_backoff_until = None;
                        self.state.aimbot_status = "memory_aimed".to_string();
                        self.state.aimbot_input_result =
                            Some("camera rotation written".to_string());
                    }
                    Err(error) => {
                        self.aimbot_backoff_until = Some(now + __INPUT_BACKOFF);
                        self.state.aimbot_status = "memory_error".to_string();
                        self.state.aimbot_input_result = Some(error);
                    }
                }
            }
            UniversalAimingMethod::Mouse => {
                self.move_mouse_aim(selected.predicted_screen, crosshair, &effective, now);
            }
        }
    }

    fn move_mouse_aim(
        &mut self,
        target: Vec2,
        crosshair: Vec2,
        settings: &UniversalAimbotSettings,
        now: Instant,
    ) {
        let mut target = target;
        if settings.shake_enabled {
            let phase = now.duration_since(self.started).as_secs_f32() * settings.shake_speed;
            let target_x =
                phase.sin() * settings.shake_x + (phase * 1.3).cos() * settings.shake_x * 0.5;
            let target_y = (phase * 0.8).cos() * settings.shake_y
                + (phase * 1.7).sin() * settings.shake_y * 0.3;
            let blend = (settings.shake_smoothness / 100.0).clamp(0.0, 1.0);
            self.shake_offset.x += (target_x - self.shake_offset.x) * blend;
            self.shake_offset.y += (target_y - self.shake_offset.y) * blend;
            target.x += self.shake_offset.x;
            target.y += self.shake_offset.y;
        }

        let smoothness = settings.smoothness.clamp(0.0, 0.8);
        let factor = (1.0 - smoothness) * settings.smoothness_multiplier * 0.1;
        let movement_x = (target.x - crosshair.x) * factor + self.mouse_remainder.x;
        let movement_y = (target.y - crosshair.y) * factor + self.mouse_remainder.y;
        if (target.x - crosshair.x).abs() < 1.0 && (target.y - crosshair.y).abs() < 1.0 {
            self.mouse_remainder = Vec2::default();
            self.state.aimbot_status = "aligned".to_string();
            self.state.aimbot_input_result = Some("no relative movement needed".to_string());
            return;
        }
        let delta_x = movement_x.trunc() as i32;
        let delta_y = movement_y.trunc() as i32;
        self.mouse_remainder.x = movement_x - delta_x as f32;
        self.mouse_remainder.y = movement_y - delta_y as f32;
        if delta_x == 0 && delta_y == 0 {
            self.state.aimbot_status = "subpixel".to_string();
            self.state.aimbot_input_result =
                Some("movement accumulated below one pixel".to_string());
            return;
        }
        match self.input.send_input(InputRequest::MoveMouse {
            x: delta_x,
            y: delta_y,
        }) {
            Ok(InputDispatchReceipt::MouseMoved) => {
                self.aimbot_backoff_until = None;
                self.state.aimbot_status = "moved".to_string();
                self.state.aimbot_input_result = Some(format!("relative move {delta_x},{delta_y}"));
            }
            Ok(_) => {
                self.aimbot_backoff_until = Some(now + __INPUT_BACKOFF);
                self.state.aimbot_status = "input_error".to_string();
                self.state.aimbot_input_result =
                    Some("input dispatcher returned the wrong receipt".to_string());
            }
            Err(error) => {
                self.aimbot_backoff_until = Some(now + __INPUT_BACKOFF);
                self.state.aimbot_status = "input_error".to_string();
                self.state.aimbot_input_result = Some(error);
            }
        }
    }
}
