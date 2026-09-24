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
        process: Option<&TargetProcess>,
        camera: Option<CameraAccess<'_>>,
        settings: &UniversalAimbotSettings,
        active: bool,
        prediction_active: bool,
        shake_active: bool,
        input_allowed: bool,
        intent_max_age: Duration,
        now: Instant,
        part_seed: u64,
    ) {
        if !active {
            self.clear_aim_lock();
            self.last_aim_update = None;
            self.mouse_remainder = Vec2::default();
            self.reacquire_blocked = false;
            self.state.aimbot_status = "disabled".to_string();
            return;
        }
        if settings.wallcheck && !self.state.wallcheck_supported {
            self.clear_aim_lock();
            self.last_aim_update = None;
            self.mouse_remainder = Vec2::default();
            self.state.aimbot_status = "wallcheck_unavailable".to_string();
            return;
        }

        let mut effective = settings.clone();
        effective.prediction_enabled = prediction_active;
        effective.shake_enabled = shake_active;
        let previous_lock = self.aim_lock;
        let selected = self.select_aimbot_target(
            players,
            local_position,
            matrix,
            bounds,
            crosshair,
            &effective,
            now,
            part_seed,
        );

        let Some(selected) = selected else {
            self.state.aimbot_status = if self.reacquire_blocked {
                "reacquire_blocked"
            } else {
                "no_target"
            }
            .to_string();
            self.last_aim_update = None;
            self.mouse_remainder = Vec2::default();
            return;
        };

        if previous_lock != self.aim_lock {
            self.last_aim_update = None;
            self.mouse_remainder = Vec2::default();
        }
        self.state.aimbot_target = Some(selected.player.name.clone());
        self.state.aimbot_target_bone = Some(selected.bone);
        self.state.aimbot_screen_distance = Some(selected.screen_distance);
        self.state.aimbot_prediction_point = Some(selected.predicted_screen);
        if !input_allowed {
            self.last_aim_update = None;
            self.mouse_remainder = Vec2::default();
            self.state.aimbot_status = "input_blocked".to_string();
            return;
        }
        if !pointer_intent_ready(process, now, intent_max_age) {
            self.last_aim_update = None;
            self.mouse_remainder = Vec2::default();
            self.state.aimbot_status = "stale_or_unfocused".to_string();
            self.state.aimbot_input_result =
                Some("pointer intent dropped before dispatch".to_string());
            return;
        }
        if self.aimbot_backoff_until.is_some_and(|until| now < until) {
            self.state.aimbot_status = "input_backoff".to_string();
            return;
        }

        let elapsed = self
            .last_aim_update
            .map(|last| now.saturating_duration_since(last))
            .unwrap_or(Duration::from_millis(4));
        self.last_aim_update = Some(now);

        match effective.output_mode {
            UniversalOutputMode::CameraSnap | UniversalOutputMode::CameraSmooth => {
                let Some(camera) = camera else {
                    self.state.aimbot_status = "camera_unavailable".to_string();
                    self.state.aimbot_input_result =
                        Some("current camera could not be resolved".to_string());
                    return;
                };
                match aim_camera(
                    camera,
                    selected.predicted_world,
                    if effective.output_mode == UniversalOutputMode::CameraSnap {
                        0.0
                    } else {
                        effective.smoothness
                    },
                    elapsed,
                ) {
                    Ok(()) => {
                        self.aimbot_backoff_until = None;
                        self.state.aimbot_status = match effective.output_mode {
                            UniversalOutputMode::CameraSnap => "camera_snapped",
                            _ => "camera_smoothed",
                        }
                        .to_string();
                        self.state.aimbot_input_result =
                            Some("camera rotation written".to_string());
                    }
                    Err(error) => {
                        self.aimbot_backoff_until = Some(now + __INPUT_BACKOFF);
                        self.state.aimbot_status = "camera_error".to_string();
                        self.state.aimbot_input_result = Some(error);
                    }
                }
            }
            UniversalOutputMode::Mouse => {
                self.move_mouse_aim(
                    selected.predicted_screen,
                    crosshair,
                    &effective,
                    now,
                    elapsed,
                );
            }
        }
    }

    fn move_mouse_aim(
        &mut self,
        target: Vec2,
        crosshair: Vec2,
        settings: &UniversalAimbotSettings,
        now: Instant,
        elapsed: Duration,
    ) {
        let mut target = target;
        if settings.shake_enabled {
            let phase = now.duration_since(self.started).as_secs_f32() * settings.shake_speed;
            let target_x =
                phase.sin() * settings.shake_x + (phase * 1.3).cos() * settings.shake_x * 0.5;
            let target_y = (phase * 0.8).cos() * settings.shake_y
                + (phase * 1.7).sin() * settings.shake_y * 0.3;
            let blend = time_normalized_factor(
                (settings.shake_smoothness / 100.0).clamp(0.0, 1.0),
                elapsed,
            );
            self.shake_offset.x += (target_x - self.shake_offset.x) * blend;
            self.shake_offset.y += (target_y - self.shake_offset.y) * blend;
            target.x += self.shake_offset.x;
            target.y += self.shake_offset.y;
        }

        let factor_x = smooth_axis_factor_dt(
            settings.smoothing_enabled,
            settings.smoothness,
            settings.sensitivity,
            elapsed,
        );
        let factor_y = smooth_axis_factor_dt(
            settings.smoothing_enabled,
            settings.smoothness_y,
            settings.sensitivity,
            elapsed,
        );
        let movement_x = (target.x - crosshair.x) * factor_x + self.mouse_remainder.x;
        let movement_y = (target.y - crosshair.y) * factor_y + self.mouse_remainder.y;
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

pub(crate) fn smooth_axis_factor(enabled: bool, smoothness: f32, sensitivity: f32) -> f32 {
    if !enabled {
        return sensitivity.clamp(0.1, 5.0);
    }
    (1.0 - smoothness.clamp(0.0, 0.99)) * sensitivity.clamp(0.1, 5.0) * 0.1
}

pub(crate) fn smooth_axis_factor_dt(
    enabled: bool,
    smoothness: f32,
    sensitivity: f32,
    elapsed: Duration,
) -> f32 {
    let factor = smooth_axis_factor(enabled, smoothness, sensitivity);
    if enabled {
        time_normalized_factor(factor, elapsed)
    } else {
        factor
    }
}
