use super::*;

impl UniversalFovSettings {
    pub(super) fn apply(&mut self, patch: UniversalFovPatch) -> Result<(), String> {
        set(&mut self.gate_enabled, patch.gate_enabled);
        set(&mut self.circle_visible, patch.circle_visible);
        set(&mut self.unit, patch.unit);
        set(&mut self.radius, patch.radius);
        set(&mut self.anchor, patch.anchor);
        set(&mut self.filled, patch.filled);
        set_color(&mut self.color, patch.color)?;
        set(&mut self.glow, patch.glow);
        set_color(&mut self.glow_color, patch.glow_color)?;
        set(&mut self.glow_thickness, patch.glow_thickness);
        set(&mut self.thickness, patch.thickness);
        set(&mut self.opacity, patch.opacity);
        set(&mut self.break_scale, patch.break_scale);
        let maximum = match self.unit {
            UniversalFovUnit::Pixels => 2_000.0,
            UniversalFovUnit::Degrees => 89.9,
        };
        validate_float("Universal FOV radius", self.radius, 0.1, maximum)?;
        validate_float(
            "Universal FOV glow thickness",
            self.glow_thickness,
            0.0,
            12.0,
        )?;
        validate_float("Universal FOV thickness", self.thickness, 0.5, 8.0)?;
        validate_float("Universal FOV opacity", self.opacity, 0.0, 1.0)?;
        validate_float("Universal FOV break scale", self.break_scale, 1.0, 4.0)?;
        Ok(())
    }
}

impl UniversalPredictionSettings {
    pub(super) fn from_legacy(
        enabled: bool,
        math: UniversalPredictionMathMode,
        prediction_type: UniversalPredictionType,
        horizontal: f32,
        vertical: f32,
        debug_point: bool,
        debug_color: &str,
    ) -> Self {
        let horizontal_ms = legacy_lead_ms(math, prediction_type, horizontal);
        let vertical_ms = legacy_lead_ms(math, prediction_type, vertical);
        let convertible = horizontal_ms.is_some_and(|value| value <= 250.0)
            && vertical_ms.is_some_and(|value| value <= 250.0);
        let mut next = Self {
            enabled,
            debug_point,
            debug_point_color: debug_color.to_string(),
            ..Self::default()
        };
        if convertible {
            next.lead_mode = UniversalLeadMode::ManualTime;
            next.manual_horizontal_ms = horizontal_ms.unwrap_or_default();
            next.manual_vertical_ms = vertical_ms.unwrap_or_default();
        }
        next
    }

    pub(super) fn apply(&mut self, patch: UniversalPredictionPatch) -> Result<(), String> {
        set(&mut self.enabled, patch.enabled);
        set(&mut self.motion_model, patch.motion_model);
        set(&mut self.lead_mode, patch.lead_mode);
        set(&mut self.manual_horizontal_ms, patch.manual_horizontal_ms);
        set(&mut self.manual_vertical_ms, patch.manual_vertical_ms);
        set(&mut self.network_model, patch.network_model);
        set(&mut self.network_ratio, patch.network_ratio);
        set(&mut self.user_bias_ms, patch.user_bias_ms);
        set(&mut self.max_effective_ms, patch.max_effective_ms);
        if let Some(value) = patch.projectile {
            self.projectile.apply(value)?;
        }
        set(&mut self.debug_point, patch.debug_point);
        set_color(&mut self.debug_point_color, patch.debug_point_color)?;

        validate_float(
            "Universal horizontal prediction time",
            self.manual_horizontal_ms,
            0.0,
            250.0,
        )?;
        validate_float(
            "Universal vertical prediction time",
            self.manual_vertical_ms,
            0.0,
            250.0,
        )?;
        validate_float("Universal network ratio", self.network_ratio, 0.0, 0.5)?;
        validate_float(
            "Universal prediction bias",
            self.user_bias_ms,
            -250.0,
            250.0,
        )?;
        validate_float(
            "Universal maximum prediction time",
            self.max_effective_ms,
            0.0,
            250.0,
        )?;
        Ok(())
    }
}

impl UniversalProjectileSettings {
    pub(super) fn apply(&mut self, patch: UniversalProjectilePatch) -> Result<(), String> {
        set(&mut self.available, patch.available);
        set(&mut self.launch_speed, patch.launch_speed);
        set(&mut self.gravity, patch.gravity);
        set(&mut self.launch_delay_ms, patch.launch_delay_ms);
        set(&mut self.radius, patch.radius);
        set(&mut self.max_flight_ms, patch.max_flight_ms);
        let minimum_speed = if self.available { 0.01 } else { 0.0 };
        validate_float(
            "Universal projectile launch speed",
            self.launch_speed,
            minimum_speed,
            100_000.0,
        )?;
        validate_float(
            "Universal projectile gravity",
            self.gravity,
            -10_000.0,
            10_000.0,
        )?;
        validate_float(
            "Universal projectile launch delay",
            self.launch_delay_ms,
            0.0,
            2_000.0,
        )?;
        validate_float("Universal projectile radius", self.radius, 0.0, 100.0)?;
        validate_float(
            "Universal projectile maximum flight time",
            self.max_flight_ms,
            10.0,
            2_000.0,
        )?;
        Ok(())
    }
}

impl UniversalMotionSettings {
    pub(super) fn apply(&mut self, patch: UniversalMotionPatch) -> Result<(), String> {
        set(&mut self.source, patch.source);
        set(&mut self.history_samples, patch.history_samples);
        set(&mut self.history_window_ms, patch.history_window_ms);
        set(&mut self.recent_half_life_ms, patch.recent_half_life_ms);
        set(
            &mut self.residual_threshold_studs,
            patch.residual_threshold_studs,
        );
        set(
            &mut self.teleport_distance_studs,
            patch.teleport_distance_studs,
        );
        set(
            &mut self.teleport_speed_studs_per_second,
            patch.teleport_speed_studs_per_second,
        );
        set(
            &mut self.raw_fallback_confidence,
            patch.raw_fallback_confidence,
        );
        set(&mut self.history_confidence, patch.history_confidence);
        set(
            &mut self.acceleration_confidence,
            patch.acceleration_confidence,
        );
        if !(4..=64).contains(&self.history_samples) {
            return Err("Universal motion history must contain 4 to 64 samples".to_string());
        }
        if !(24..=1_000).contains(&self.history_window_ms) {
            return Err("Universal motion history window must be 24 to 1000 ms".to_string());
        }
        validate_float(
            "Universal motion half life",
            self.recent_half_life_ms,
            1.0,
            1_000.0,
        )?;
        validate_float(
            "Universal motion residual threshold",
            self.residual_threshold_studs,
            0.01,
            100.0,
        )?;
        validate_float(
            "Universal motion teleport distance",
            self.teleport_distance_studs,
            0.1,
            1_000.0,
        )?;
        validate_float(
            "Universal motion teleport speed",
            self.teleport_speed_studs_per_second,
            1.0,
            100_000.0,
        )?;
        validate_confidence_thresholds(self)?;
        Ok(())
    }
}

impl UniversalOutputSettings {
    pub(super) fn from_legacy(value: &UniversalAimbotSettings) -> Self {
        Self {
            mode: match value.output_mode {
                UniversalOutputMode::Mouse => UniversalCombatOutputMode::MouseRelative,
                UniversalOutputMode::CameraSmooth => UniversalCombatOutputMode::CameraSmooth,
                UniversalOutputMode::CameraSnap => UniversalCombatOutputMode::CameraSnap,
            },
            smoothing: UniversalSmoothingSettings::from_legacy(value),
            sensitivity: value.sensitivity,
            shake_enabled: value.shake_enabled,
            shake_speed: value.shake_speed,
            shake_x: value.shake_x,
            shake_y: value.shake_y,
        }
    }

    pub(super) fn apply(&mut self, patch: UniversalOutputPatch) -> Result<(), String> {
        set(&mut self.mode, patch.mode);
        if let Some(value) = patch.smoothing {
            self.smoothing.apply(value)?;
        }
        set(&mut self.sensitivity, patch.sensitivity);
        set(&mut self.shake_enabled, patch.shake_enabled);
        set(&mut self.shake_speed, patch.shake_speed);
        set(&mut self.shake_x, patch.shake_x);
        set(&mut self.shake_y, patch.shake_y);
        validate_float("Universal output sensitivity", self.sensitivity, 0.1, 5.0)?;
        validate_float("Universal output shake speed", self.shake_speed, 0.0, 50.0)?;
        validate_float(
            "Universal output horizontal shake",
            self.shake_x,
            0.0,
            100.0,
        )?;
        validate_float("Universal output vertical shake", self.shake_y, 0.0, 100.0)?;
        Ok(())
    }
}

impl UniversalSmoothingSettings {
    pub(super) fn from_legacy(value: &UniversalAimbotSettings) -> Self {
        let response_x_ms = legacy_response_ms(value.smoothness, value.sensitivity);
        let response_y_ms = legacy_response_ms(value.smoothness_y, value.sensitivity);
        Self {
            method: if value.smoothing_enabled {
                UniversalSmoothingMethod::Exponential
            } else {
                UniversalSmoothingMethod::Snap
            },
            response_x_ms,
            response_y_ms,
            ..Self::default()
        }
    }

    pub(super) fn apply(&mut self, patch: UniversalSmoothingPatch) -> Result<(), String> {
        set(&mut self.method, patch.method);
        set(&mut self.response_x_ms, patch.response_x_ms);
        set(&mut self.response_y_ms, patch.response_y_ms);
        set(
            &mut self.max_angular_rate_degrees_per_second,
            patch.max_angular_rate_degrees_per_second,
        );
        set(
            &mut self.max_angular_acceleration_degrees_per_second_squared,
            patch.max_angular_acceleration_degrees_per_second_squared,
        );
        validate_float(
            "Universal horizontal response",
            self.response_x_ms,
            1.0,
            2_000.0,
        )?;
        validate_float(
            "Universal vertical response",
            self.response_y_ms,
            1.0,
            2_000.0,
        )?;
        validate_float(
            "Universal maximum angular rate",
            self.max_angular_rate_degrees_per_second,
            1.0,
            100_000.0,
        )?;
        validate_float(
            "Universal maximum angular acceleration",
            self.max_angular_acceleration_degrees_per_second_squared,
            1.0,
            1_000_000.0,
        )?;
        Ok(())
    }
}
