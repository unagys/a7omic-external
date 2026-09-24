use super::*;

impl CombatDispatcher {
    pub(super) fn update_mouse_calibration(&mut self, frame: &CombatFrame) {
        let Some(sample) = self.calibration.take() else {
            return;
        };
        if sample.process != frame.process
            || sample.settings_revision != frame.settings_revision
            || sample.camera_address != frame.camera_address
        {
            return;
        }
        let Some((yaw, pitch)) = camera_angles(frame.camera_rotation) else {
            return;
        };
        if sample.x_counts != 0 {
            let observed = wrap_degrees(yaw - sample.yaw_degrees).abs()
                / sample.x_counts.unsigned_abs() as f32;
            if (0.001..=10.0).contains(&observed) {
                self.degrees_per_count.x = self.degrees_per_count.x * 0.8 + observed * 0.2;
                self.calibration_ready = true;
            }
        }
        if sample.y_counts != 0 {
            let observed =
                (pitch - sample.pitch_degrees).abs() / sample.y_counts.unsigned_abs() as f32;
            if (0.001..=10.0).contains(&observed) {
                self.degrees_per_count.y = self.degrees_per_count.y * 0.8 + observed * 0.2;
                self.calibration_ready = true;
            }
        }
    }

    pub(super) fn dispatch_mouse(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        backend: &mut impl CombatDispatchBackend,
        aim: AimDecision,
    ) -> Result<bool, String> {
        if !frame.capabilities.relative_mouse {
            return Err("relative mouse capability is unavailable".to_string());
        }
        let (yaw_error, pitch_error) = angular_error(frame, aim.world_point)
            .ok_or_else(|| "mouse target angle is invalid".to_string())?;
        let smoothing = settings.aimbot.output.smoothing;
        let (requested_x, requested_y) =
            if smoothing.method == UniversalSmoothingMethod::CriticalSpring {
                (
                    critical_spring_step(
                        yaw_error,
                        &mut self.mouse_spring_velocity.x,
                        frame.control_interval,
                        smoothing.response_x_ms,
                    ),
                    critical_spring_step(
                        -pitch_error,
                        &mut self.mouse_spring_velocity.y,
                        frame.control_interval,
                        smoothing.response_y_ms,
                    ),
                )
            } else {
                self.mouse_spring_velocity = Vec2::default();
                (
                    smooth_scalar(
                        yaw_error,
                        frame.control_interval,
                        smoothing.method,
                        smoothing.response_x_ms,
                        smoothing.max_angular_rate_degrees_per_second,
                    ),
                    smooth_scalar(
                        -pitch_error,
                        frame.control_interval,
                        smoothing.method,
                        smoothing.response_y_ms,
                        smoothing.max_angular_rate_degrees_per_second,
                    ),
                )
            };
        let (x_step, x_rate) = limit_axis_step(
            requested_x,
            self.last_mouse_rate.x,
            frame.control_interval,
            smoothing.method,
            smoothing.max_angular_rate_degrees_per_second,
            smoothing.max_angular_acceleration_degrees_per_second_squared,
        );
        let (y_step, y_rate) = limit_axis_step(
            requested_y,
            self.last_mouse_rate.y,
            frame.control_interval,
            smoothing.method,
            smoothing.max_angular_rate_degrees_per_second,
            smoothing.max_angular_acceleration_degrees_per_second_squared,
        );
        let initial_cap = if self.calibration_ready {
            f32::MAX
        } else {
            __MAX_INITIAL_MOUSE_COUNTS
        };
        let raw_x = (x_step / self.degrees_per_count.x.max(0.001) + self.mouse_remainder.x)
            .clamp(-initial_cap, initial_cap);
        let raw_y = (y_step / self.degrees_per_count.y.max(0.001) + self.mouse_remainder.y)
            .clamp(-initial_cap, initial_cap);
        let x = raw_x.round() as i32;
        let y = raw_y.round() as i32;
        self.mouse_remainder = Vec2 {
            x: raw_x - x as f32,
            y: raw_y - y as f32,
        };
        if x == 0 && y == 0 {
            return Ok(false);
        }
        let (yaw, pitch) = camera_angles(frame.camera_rotation)
            .ok_or_else(|| "camera rotation is invalid".to_string())?;
        backend.send_mouse_move(x, y)?;
        self.last_mouse_rate = Vec2 {
            x: x_rate,
            y: y_rate,
        };
        self.calibration = Some(MouseCalibrationSample {
            process: frame.process,
            settings_revision: frame.settings_revision,
            camera_address: frame.camera_address,
            yaw_degrees: yaw,
            pitch_degrees: pitch,
            x_counts: x,
            y_counts: y,
        });
        Ok(true)
    }

    pub(super) fn dispatch_camera(
        &mut self,
        frame: &CombatFrame,
        settings: &UniversalCombatSettingsV2,
        backend: &mut impl CombatDispatchBackend,
        aim: AimDecision,
    ) -> Result<bool, String> {
        if !frame.capabilities.camera_read || !frame.capabilities.camera_write {
            return Err("camera write capability is unavailable".to_string());
        }
        if frame.camera_address == 0 {
            return Err("current camera is unavailable".to_string());
        }
        let rotation_address = frame
            .camera_address
            .checked_add(offsets::camera::rotation())
            .ok_or_else(|| "camera rotation address overflowed".to_string())?;
        let current = backend.read_mat3(rotation_address)?;
        let desired = look_at_rotation(frame.camera_position, aim.world_point)
            .ok_or_else(|| "camera target direction is invalid".to_string())?;
        let current_quaternion = quaternion_from_matrix(current)
            .ok_or_else(|| "current camera rotation is invalid".to_string())?;
        let desired_quaternion = quaternion_from_matrix(desired)
            .ok_or_else(|| "target camera rotation is invalid".to_string())?;
        let angle = rotation_error_degrees(current, desired).unwrap_or_default();
        if angle <= 0.0001 {
            return Ok(false);
        }
        let smoothing = settings.aimbot.output.smoothing;
        let method = if aim.output == UniversalCombatOutputMode::CameraSnap {
            UniversalSmoothingMethod::Snap
        } else {
            smoothing.method
        };
        let (yaw_error, pitch_error) =
            angular_error_for_rotation(frame.camera_position, current, aim.world_point)
                .ok_or_else(|| "camera target angle is invalid".to_string())?;
        let response = camera_response_ms(
            yaw_error,
            pitch_error,
            smoothing.response_x_ms,
            smoothing.response_y_ms,
        );
        let requested_step = if method == UniversalSmoothingMethod::CriticalSpring {
            critical_spring_step(
                angle,
                &mut self.camera_spring_velocity,
                frame.control_interval,
                response,
            )
        } else {
            self.camera_spring_velocity = 0.0;
            smooth_scalar(
                angle,
                frame.control_interval,
                method,
                response,
                smoothing.max_angular_rate_degrees_per_second,
            )
        }
        .abs()
        .min(angle);
        let seconds = frame.control_interval.as_secs_f32().clamp(0.000_001, 0.05);
        let requested_rate = requested_step / seconds;
        let maximum_rate = smoothing.max_angular_rate_degrees_per_second.max(0.0);
        let acceleration = smoothing
            .max_angular_acceleration_degrees_per_second_squared
            .max(0.0);
        let rate = if method == UniversalSmoothingMethod::Snap {
            requested_rate
        } else if self.last_camera_at.is_some() {
            let requested_rate = requested_rate.min(maximum_rate);
            self.last_camera_rate
                + (requested_rate - self.last_camera_rate)
                    .clamp(-acceleration * seconds, acceleration * seconds)
        } else {
            requested_rate.min(maximum_rate)
        }
        .max(0.0);
        let step = (rate * seconds).min(angle);
        let amount = (step / angle).clamp(0.0, 1.0);
        let rotation =
            matrix_from_quaternion(slerp(current_quaternion, desired_quaternion, amount));
        backend.write_mat3(rotation_address, rotation)?;
        let written = backend.read_mat3(rotation_address)?;
        if matrix_distance(written, rotation) > __READBACK_EPSILON {
            return Err("camera write readback did not match".to_string());
        }
        self.last_camera_rate = step / seconds;
        self.last_camera_at = Some(backend.now_qpc());
        Ok(true)
    }
}
