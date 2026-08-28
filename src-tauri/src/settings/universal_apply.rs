use super::*;

impl UniversalSettings {
    pub(crate) fn migrate_legacy(&mut self, raw: &serde_json::Value) {
        self.migrate_legacy_aimbot(raw.pointer("/universal/aimbot"));
        if raw.pointer("/universal/combat_v2").is_none() {
            self.combat_v2.migrate_legacy(
                &self.aimbot,
                &self.silent_aim,
                &self.triggerbot,
                raw.pointer("/universal/aimbot"),
            );
        }
    }

    pub(crate) fn migrate_legacy_aimbot(&mut self, aimbot: Option<&serde_json::Value>) {
        self.aimbot.migrate_legacy(aimbot);
    }

    pub(crate) fn apply(&mut self, patch: UniversalPatch) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(value) = patch.combat_v2 {
            next.combat_v2.apply(value)?;
        }
        if let Some(value) = patch.aimbot {
            next.aimbot.apply(value)?;
        }
        if let Some(value) = patch.silent_aim {
            next.silent_aim.apply(value)?;
        }
        if let Some(value) = patch.triggerbot {
            next.triggerbot.apply(value)?;
        }
        if let Some(value) = patch.esp {
            next.esp.apply(value)?;
        }
        if let Some(value) = patch.player_mods {
            next.player_mods.apply(value)?;
        }
        if let Some(value) = patch.fastflags {
            next.fastflags.apply(value)?;
        }
        *self = next;
        Ok(())
    }
}

impl UniversalCombatSettingsV2 {
    fn migrate_legacy(
        &mut self,
        aimbot: &UniversalAimbotSettings,
        silent: &UniversalSilentAimSettings,
        trigger: &UniversalTriggerbotSettings,
        raw_aimbot: Option<&serde_json::Value>,
    ) {
        self.schema_version = 2;
        self.runtime_mode = UniversalCombatRuntimeMode::Shadow;
        self.aimbot = UniversalAimbotSettingsV2::from_legacy(aimbot);
        self.silent = UniversalSilentSettings::from_legacy(silent);
        self.trigger = UniversalTriggerSettings::from_legacy(trigger);
        self.migration_notice = legacy_migration_notice(aimbot, raw_aimbot);
    }

    fn apply(&mut self, patch: UniversalCombatV2Patch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.runtime_mode, patch.runtime_mode);
        if let Some(value) = patch.aimbot {
            next.aimbot.apply(value)?;
        }
        if let Some(value) = patch.trigger {
            next.trigger.apply(value)?;
        }
        if let Some(value) = patch.silent {
            next.silent.apply(value)?;
        }
        next.schema_version = 2;
        *self = next;
        Ok(())
    }
}

impl UniversalAimbotSettingsV2 {
    fn from_legacy(value: &UniversalAimbotSettings) -> Self {
        Self {
            binding: BoundFeatureSettings {
                enabled: value.enabled,
                keybind: value.keybind,
                mode: value.mode,
                notify: value.notify,
            },
            targeting: UniversalTargetingSettings::from_legacy_aimbot(value),
            output: UniversalOutputSettings::from_legacy(value),
        }
    }

    fn apply(&mut self, patch: UniversalAimbotV2Patch) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(value) = patch.binding {
            next.binding.apply(value)?;
        }
        if let Some(value) = patch.targeting {
            next.targeting.apply(value)?;
        }
        if let Some(value) = patch.output {
            next.output.apply(value)?;
        }
        *self = next;
        Ok(())
    }
}

impl UniversalTriggerSettings {
    fn from_legacy(value: &UniversalTriggerbotSettings) -> Self {
        let targeting = UniversalTargetingSettings {
            team_check: value.team_check,
            wallcheck: value.wallcheck,
            health_check: true,
            forcefield_check: value.forcefield_check,
            render_bots: value.render_bots,
            fov: UniversalFovSettings {
                gate_enabled: value.fov_check,
                radius: value.fov,
                ..Default::default()
            },
            fixed_part: value.target_bone,
            hit_part_mode: legacy_hit_part_mode(value.target_bone),
            sticky: false,
            prediction: UniversalPredictionSettings::from_legacy(
                value.prediction_enabled,
                value.prediction_math_mode,
                value.prediction_type,
                value.prediction_time_x,
                value.prediction_time_y,
                value.prediction_point,
                &value.prediction_point_color,
            ),
            ..Default::default()
        };

        Self {
            binding: BoundFeatureSettings {
                enabled: value.enabled,
                keybind: value.keybind,
                mode: value.mode,
                notify: value.notify,
            },
            targeting,
            hit_test: UniversalTriggerHitTest::SelectedPart,
            precision: UniversalTriggerPrecision::AllowApproximate,
            delay_mode: UniversalTriggerDelayMode::Fixed,
            delay_min_ms: value.delay_ms,
            delay_max_ms: value.delay_ms,
            release_ms: value.release_ms,
            cooldown_ms: 0,
            world_scale: value.hitbox_multiplier,
            screen_padding_px: value.threshold,
            fire_chance: value.hitchance,
        }
    }

    fn apply(&mut self, patch: UniversalTriggerV2Patch) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(value) = patch.binding {
            next.binding.apply(value)?;
        }
        if let Some(value) = patch.targeting {
            next.targeting.apply(value)?;
        }
        set(&mut next.hit_test, patch.hit_test);
        set(&mut next.precision, patch.precision);
        set(&mut next.delay_mode, patch.delay_mode);
        set(&mut next.delay_min_ms, patch.delay_min_ms);
        set(&mut next.delay_max_ms, patch.delay_max_ms);
        set(&mut next.release_ms, patch.release_ms);
        set(&mut next.cooldown_ms, patch.cooldown_ms);
        set(&mut next.world_scale, patch.world_scale);
        set(&mut next.screen_padding_px, patch.screen_padding_px);
        set(&mut next.fire_chance, patch.fire_chance);

        if next.delay_min_ms > 5_000 || next.delay_max_ms > 5_000 {
            return Err("Universal Trigger delay must be between 0 and 5000 ms".to_string());
        }
        if next.delay_min_ms > next.delay_max_ms {
            return Err(
                "Universal Trigger minimum delay must not exceed maximum delay".to_string(),
            );
        }
        if next.release_ms > 250 || next.cooldown_ms > 5_000 {
            return Err("Universal Trigger release or cooldown is out of range".to_string());
        }
        if next.fire_chance > 100 {
            return Err("Universal Trigger fire chance must be between 0 and 100".to_string());
        }
        validate_float("Universal Trigger world scale", next.world_scale, 0.1, 5.0)?;
        validate_float(
            "Universal Trigger screen padding",
            next.screen_padding_px,
            0.0,
            500.0,
        )?;
        *self = next;
        Ok(())
    }
}

impl UniversalSilentSettings {
    fn from_legacy(value: &UniversalSilentAimSettings) -> Self {
        let targeting = UniversalTargetingSettings {
            team_check: value.team_check,
            wallcheck: value.wallcheck,
            health_check: value.health_check,
            render_bots: value.render_bots,
            range: value.range,
            sticky: value.sticky_aim,
            fixed_part: value.target_bone,
            hit_part_mode: legacy_hit_part_mode(value.target_bone),
            motion: UniversalMotionSettings {
                source: if value.resolver {
                    UniversalMotionSource::AutoResolver
                } else {
                    UniversalMotionSource::ReportedVelocity
                },
                ..Default::default()
            },
            fov: UniversalFovSettings {
                circle_visible: value.show_fov_circle,
                radius: value.fov,
                filled: value.fov_filled,
                color: value.fov_color.clone(),
                glow: value.fov_glow,
                glow_color: value.fov_glow_color.clone(),
                ..Default::default()
            },
            prediction: UniversalPredictionSettings::from_legacy(
                value.prediction_enabled,
                value.prediction_math_mode,
                value.prediction_type,
                value.prediction_time_x,
                value.prediction_time_y,
                false,
                "#FFFFFF",
            ),
            ..Default::default()
        };

        Self {
            binding: BoundFeatureSettings {
                enabled: value.enabled,
                keybind: value.keybind,
                mode: value.mode,
                notify: value.notify,
            },
            targeting,
            method: UniversalSilentMethod::PrimitiveClickRedirect,
            hold_mode: UniversalRedirectHoldMode::Manual,
            redirect_hold_ms: value.redirect_hold_ms,
        }
    }

    fn apply(&mut self, patch: UniversalSilentV2Patch) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(value) = patch.binding {
            next.binding.apply(value)?;
        }
        if let Some(value) = patch.targeting {
            next.targeting.apply(value)?;
        }
        set(&mut next.method, patch.method);
        set(&mut next.hold_mode, patch.hold_mode);
        set(&mut next.redirect_hold_ms, patch.redirect_hold_ms);
        if next.redirect_hold_ms > 50 {
            return Err("Universal Silent redirect hold must be between 0 and 50 ms".to_string());
        }
        *self = next;
        Ok(())
    }
}

impl UniversalTargetingSettings {
    fn from_legacy_aimbot(value: &UniversalAimbotSettings) -> Self {
        Self {
            priority: match value.aim_logic {
                UniversalAimLogic::ClosestPlayer => UniversalTargetPriority::ClosestDistance,
                UniversalAimLogic::ClosestToFov => UniversalTargetPriority::ClosestToCrosshair,
            },
            hit_part_mode: legacy_hit_part_mode(value.target_bone),
            fixed_part: value.target_bone,
            air_part_enabled: value.airpart_enabled,
            air_part: value.air_target_bone,
            team_check: value.team_check,
            wallcheck: value.wallcheck,
            health_check: value.health_check,
            render_bots: value.render_bots,
            range: value.range,
            sticky: value.sticky_aim,
            dont_reacquire: value.dont_reacquire,
            fov: UniversalFovSettings {
                circle_visible: value.show_fov_circle,
                radius: value.fov,
                filled: value.fov_filled,
                color: value.fov_color.clone(),
                glow: value.fov_glow,
                glow_color: value.fov_glow_color.clone(),
                glow_thickness: value.fov_glow_thickness,
                ..Default::default()
            },
            prediction: UniversalPredictionSettings::from_legacy(
                value.prediction_enabled,
                value.prediction_math_mode,
                value.prediction_type,
                value.prediction_time_x,
                value.prediction_time_y,
                value.prediction_point,
                &value.prediction_point_color,
            ),
            motion: UniversalMotionSettings {
                source: if value.resolver {
                    UniversalMotionSource::AutoResolver
                } else {
                    UniversalMotionSource::ReportedVelocity
                },
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn apply(&mut self, patch: UniversalTargetingPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.priority, patch.priority);
        if let Some(value) = patch.weights {
            next.weights.apply(value)?;
        }
        set(&mut next.hit_part_mode, patch.hit_part_mode);
        set(&mut next.fixed_part, patch.fixed_part);
        set(&mut next.air_part_enabled, patch.air_part_enabled);
        set(&mut next.air_part, patch.air_part);
        set(&mut next.team_check, patch.team_check);
        set(&mut next.wallcheck, patch.wallcheck);
        set(&mut next.health_check, patch.health_check);
        set(&mut next.forcefield_check, patch.forcefield_check);
        set(&mut next.render_bots, patch.render_bots);
        set(&mut next.range, patch.range);
        set(&mut next.sticky, patch.sticky);
        set(&mut next.dont_reacquire, patch.dont_reacquire);
        set(&mut next.switch_margin, patch.switch_margin);
        set(&mut next.switch_dwell_ms, patch.switch_dwell_ms);
        set(&mut next.break_dwell_ms, patch.break_dwell_ms);
        set(&mut next.occlusion_break_ms, patch.occlusion_break_ms);
        if let Some(value) = patch.fov {
            next.fov.apply(value)?;
        }
        if let Some(value) = patch.prediction {
            next.prediction.apply(value)?;
        }
        if let Some(value) = patch.motion {
            next.motion.apply(value)?;
        }

        validate_float("Universal targeting range", next.range, 1.0, 10_000.0)?;
        validate_float(
            "Universal targeting switch margin",
            next.switch_margin,
            0.0,
            1.0,
        )?;
        if next.switch_dwell_ms > 1_000
            || next.break_dwell_ms > 1_000
            || next.occlusion_break_ms > 1_000
        {
            return Err("Universal targeting dwell must be between 0 and 1000 ms".to_string());
        }
        *self = next;
        Ok(())
    }
}

impl UniversalScoreWeights {
    fn apply(&mut self, patch: UniversalScoreWeightsPatch) -> Result<(), String> {
        set(&mut self.fov, patch.fov);
        set(&mut self.distance, patch.distance);
        set(&mut self.health, patch.health);
        validate_float("Universal FOV score weight", self.fov, 0.0, 1.0)?;
        validate_float("Universal distance score weight", self.distance, 0.0, 1.0)?;
        validate_float("Universal health score weight", self.health, 0.0, 1.0)?;
        let total = self.fov + self.distance + self.health;
        if total <= f32::EPSILON {
            return Err("Universal target score weights must have a non-zero total".to_string());
        }
        self.fov /= total;
        self.distance /= total;
        self.health /= total;
        Ok(())
    }
}

impl UniversalFovSettings {
    fn apply(&mut self, patch: UniversalFovPatch) -> Result<(), String> {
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
        validate_float("Universal FOV break scale", self.break_scale, 1.0, 4.0)?;
        Ok(())
    }
}

impl UniversalPredictionSettings {
    fn from_legacy(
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

    fn apply(&mut self, patch: UniversalPredictionPatch) -> Result<(), String> {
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
    fn apply(&mut self, patch: UniversalProjectilePatch) -> Result<(), String> {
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
    fn apply(&mut self, patch: UniversalMotionPatch) -> Result<(), String> {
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
    fn from_legacy(value: &UniversalAimbotSettings) -> Self {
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

    fn apply(&mut self, patch: UniversalOutputPatch) -> Result<(), String> {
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
    fn from_legacy(value: &UniversalAimbotSettings) -> Self {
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

    fn apply(&mut self, patch: UniversalSmoothingPatch) -> Result<(), String> {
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

fn legacy_hit_part_mode(part: UniversalAimPart) -> UniversalHitPartMode {
    match part {
        UniversalAimPart::Random => UniversalHitPartMode::RandomLocked,
        UniversalAimPart::ClosestPart => UniversalHitPartMode::ClosestPart,
        _ => UniversalHitPartMode::Fixed,
    }
}

fn legacy_lead_ms(
    math: UniversalPredictionMathMode,
    prediction_type: UniversalPredictionType,
    value: f32,
) -> Option<f32> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let scalar = value / 100.0;
    let seconds = match math {
        UniversalPredictionMathMode::Multiply => scalar,
        UniversalPredictionMathMode::Divide if scalar > f32::EPSILON => scalar.recip(),
        UniversalPredictionMathMode::Divide => 0.0,
    };
    let seconds = match prediction_type {
        UniversalPredictionType::Linear => seconds,
        UniversalPredictionType::Exponential => seconds * seconds,
    };
    (seconds.is_finite() && seconds >= 0.0).then_some(seconds * 1_000.0)
}

fn legacy_response_ms(smoothness: f32, sensitivity: f32) -> f32 {
    let old_factor = ((1.0 - smoothness.clamp(0.0, 0.99)) * sensitivity.clamp(0.1, 5.0) * 0.1)
        .clamp(0.001, 0.999);
    (-0.004 / (1.0 - old_factor).ln() * 1_000.0).clamp(1.0, 2_000.0)
}

fn legacy_migration_notice(
    aimbot: &UniversalAimbotSettings,
    raw: Option<&serde_json::Value>,
) -> Option<UniversalMigrationNotice> {
    let horizontal = legacy_lead_ms(
        aimbot.prediction_math_mode,
        aimbot.prediction_type,
        aimbot.prediction_time_x,
    );
    let vertical = legacy_lead_ms(
        aimbot.prediction_math_mode,
        aimbot.prediction_type,
        aimbot.prediction_time_y,
    );
    if horizontal.is_some_and(|value| value > 250.0) || vertical.is_some_and(|value| value > 250.0)
    {
        return Some(UniversalMigrationNotice::LegacyLeadOutOfRange);
    }
    let fall_model_removed = raw.is_some_and(|value| {
        value
            .get("dampen_fall")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
            || value
                .get("fall_multiplier_enabled")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
            || value
                .get("invert_fall")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
    });
    fall_model_removed.then_some(UniversalMigrationNotice::LegacyFallModelRemoved)
}

fn validate_confidence_thresholds(value: &UniversalMotionSettings) -> Result<(), String> {
    validate_float(
        "Universal raw fallback confidence",
        value.raw_fallback_confidence,
        0.0,
        1.0,
    )?;
    validate_float(
        "Universal history confidence",
        value.history_confidence,
        0.0,
        1.0,
    )?;
    validate_float(
        "Universal acceleration confidence",
        value.acceleration_confidence,
        0.0,
        1.0,
    )?;
    if value.raw_fallback_confidence > value.history_confidence
        || value.history_confidence > value.acceleration_confidence
    {
        return Err("Universal motion confidence thresholds must be ordered".to_string());
    }
    Ok(())
}

impl UniversalAimbotSettings {
    pub(crate) fn migrate_legacy(&mut self, aimbot: Option<&serde_json::Value>) {
        if aimbot.is_some_and(|value| value.get("smoothness_y").is_none()) {
            self.smoothness_y = self.smoothness;
        }
        if aimbot.is_some_and(|value| value.get("sensitivity").is_none()) {
            self.sensitivity = aimbot
                .and_then(|value| value.get("smoothness_multiplier"))
                .and_then(serde_json::Value::as_f64)
                .map(|value| value as f32)
                .unwrap_or(self.sensitivity);
        }
        if aimbot.is_some_and(|value| value.get("output_mode").is_none()) {
            self.output_mode = if aimbot
                .and_then(|value| value.get("rage_method_enabled"))
                .and_then(serde_json::Value::as_bool)
                == Some(true)
            {
                UniversalOutputMode::CameraSnap
            } else if aimbot
                .and_then(|value| value.get("aiming_method"))
                .and_then(serde_json::Value::as_str)
                == Some("memory")
            {
                UniversalOutputMode::CameraSmooth
            } else {
                UniversalOutputMode::Mouse
            };
        }
    }
    pub(crate) fn apply(&mut self, patch: UniversalAimbotPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.keybind, patch.keybind);
        set(&mut next.mode, patch.mode);
        set(&mut next.notify, patch.notify);
        set(&mut next.output_mode, patch.output_mode);
        set(&mut next.aim_logic, patch.aim_logic);
        set(&mut next.sticky_aim, patch.sticky_aim);
        set(&mut next.dont_reacquire, patch.dont_reacquire);
        set(&mut next.team_check, patch.team_check);
        set(&mut next.wallcheck, patch.wallcheck);
        set(&mut next.health_check, patch.health_check);
        set(&mut next.render_bots, patch.render_bots);
        set(&mut next.fov, patch.fov);
        set(&mut next.range, patch.range);
        set(&mut next.smoothing_enabled, patch.smoothing_enabled);
        set(&mut next.smoothness, patch.smoothness);
        set(&mut next.smoothness_y, patch.smoothness_y);
        set(&mut next.resolver, patch.resolver);
        set(&mut next.sensitivity, patch.sensitivity);
        set(&mut next.target_bone, patch.target_bone);
        set(&mut next.airpart_enabled, patch.airpart_enabled);
        set(&mut next.air_target_bone, patch.air_target_bone);
        set(&mut next.prediction_enabled, patch.prediction_enabled);
        set(&mut next.prediction_keybind, patch.prediction_keybind);
        set(&mut next.prediction_mode, patch.prediction_mode);
        set(&mut next.prediction_notify, patch.prediction_notify);
        set(&mut next.prediction_type, patch.prediction_type);
        set(&mut next.prediction_math_mode, patch.prediction_math_mode);
        set(&mut next.prediction_time_x, patch.prediction_time_x);
        set(&mut next.prediction_time_y, patch.prediction_time_y);
        set(&mut next.prediction_only_fov, patch.prediction_only_fov);
        set(&mut next.prediction_point, patch.prediction_point);
        set_color(
            &mut next.prediction_point_color,
            patch.prediction_point_color,
        )?;
        set(&mut next.dampen_fall, patch.dampen_fall);
        set(
            &mut next.dampen_fall_multiplier,
            patch.dampen_fall_multiplier,
        );
        set(
            &mut next.fall_multiplier_enabled,
            patch.fall_multiplier_enabled,
        );
        set(&mut next.fall_multiplier_value, patch.fall_multiplier_value);
        set(&mut next.invert_fall, patch.invert_fall);
        set(
            &mut next.invert_fall_multiplier,
            patch.invert_fall_multiplier,
        );
        set(&mut next.shake_enabled, patch.shake_enabled);
        set(&mut next.shake_keybind, patch.shake_keybind);
        set(&mut next.shake_mode, patch.shake_mode);
        set(&mut next.shake_notify, patch.shake_notify);
        set(&mut next.shake_speed, patch.shake_speed);
        set(&mut next.shake_smoothness, patch.shake_smoothness);
        set(&mut next.shake_x, patch.shake_x);
        set(&mut next.shake_y, patch.shake_y);
        set(&mut next.show_fov_circle, patch.show_fov_circle);
        set(&mut next.fov_filled, patch.fov_filled);
        set_color(&mut next.fov_color, patch.fov_color)?;
        set(&mut next.fov_glow, patch.fov_glow);
        set_color(&mut next.fov_glow_color, patch.fov_glow_color)?;
        set(&mut next.fov_glow_thickness, patch.fov_glow_thickness);

        validate_optional_key("Universal Aimbot keybind", next.keybind)?;
        validate_optional_key(
            "Universal Aimbot prediction keybind",
            next.prediction_keybind,
        )?;
        validate_optional_key("Universal Aimbot shake keybind", next.shake_keybind)?;
        validate_float("Universal Aimbot FOV", next.fov, 1.0, 2_000.0)?;
        validate_float("Universal Aimbot range", next.range, 1.0, 10_000.0)?;
        validate_float("Universal Aimbot smoothness", next.smoothness, 0.0, 0.99)?;
        validate_float(
            "Universal Aimbot vertical smoothness",
            next.smoothness_y,
            0.0,
            0.99,
        )?;
        validate_float("Universal Aimbot sensitivity", next.sensitivity, 0.1, 5.0)?;
        validate_float(
            "Universal Aimbot horizontal prediction",
            next.prediction_time_x,
            0.0,
            100.0,
        )?;
        validate_float(
            "Universal Aimbot vertical prediction",
            next.prediction_time_y,
            0.0,
            100.0,
        )?;
        validate_float(
            "Universal Aimbot fall dampening",
            next.dampen_fall_multiplier,
            0.01,
            100.0,
        )?;
        validate_float(
            "Universal Aimbot fall multiplier",
            next.fall_multiplier_value,
            0.0,
            100.0,
        )?;
        validate_float(
            "Universal Aimbot inverted fall multiplier",
            next.invert_fall_multiplier,
            0.0,
            100.0,
        )?;
        validate_float("Universal Aimbot shake speed", next.shake_speed, 0.0, 50.0)?;
        validate_float(
            "Universal Aimbot shake smoothness",
            next.shake_smoothness,
            0.0,
            100.0,
        )?;
        validate_float(
            "Universal Aimbot horizontal shake",
            next.shake_x,
            0.0,
            100.0,
        )?;
        validate_float("Universal Aimbot vertical shake", next.shake_y, 0.0, 100.0)?;
        validate_float(
            "Universal Aimbot FOV glow thickness",
            next.fov_glow_thickness,
            0.0,
            12.0,
        )?;
        *self = next;
        Ok(())
    }
}

impl UniversalSilentAimSettings {
    pub(crate) fn apply(&mut self, patch: UniversalSilentAimPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.keybind, patch.keybind);
        set(&mut next.mode, patch.mode);
        set(&mut next.notify, patch.notify);
        set(&mut next.team_check, patch.team_check);
        set(&mut next.wallcheck, patch.wallcheck);
        set(&mut next.health_check, patch.health_check);
        set(&mut next.sticky_aim, patch.sticky_aim);
        set(&mut next.render_bots, patch.render_bots);
        set(&mut next.range, patch.range);
        set(&mut next.target_bone, patch.target_bone);
        set(&mut next.resolver, patch.resolver);
        set(&mut next.prediction_enabled, patch.prediction_enabled);
        set(&mut next.prediction_type, patch.prediction_type);
        set(&mut next.prediction_math_mode, patch.prediction_math_mode);
        set(&mut next.prediction_time_x, patch.prediction_time_x);
        set(&mut next.prediction_time_y, patch.prediction_time_y);
        set(&mut next.show_fov_circle, patch.show_fov_circle);
        set(&mut next.fov, patch.fov);
        set(&mut next.fov_filled, patch.fov_filled);
        set_color(&mut next.fov_color, patch.fov_color)?;
        set(&mut next.fov_glow, patch.fov_glow);
        set_color(&mut next.fov_glow_color, patch.fov_glow_color)?;
        set(&mut next.redirect_hold_ms, patch.redirect_hold_ms);

        validate_optional_key("Universal Silent Aim keybind", next.keybind)?;
        validate_float("Universal Silent Aim range", next.range, 1.0, 10_000.0)?;
        validate_float("Universal Silent Aim FOV", next.fov, 1.0, 2_000.0)?;
        validate_float(
            "Universal Silent Aim horizontal prediction",
            next.prediction_time_x,
            0.0,
            100.0,
        )?;
        validate_float(
            "Universal Silent Aim vertical prediction",
            next.prediction_time_y,
            0.0,
            100.0,
        )?;
        if next.redirect_hold_ms > 50 {
            return Err(
                "Universal Silent Aim redirect hold must be between 0 and 50 ms".to_string(),
            );
        }
        *self = next;
        Ok(())
    }
}

impl UniversalTriggerbotSettings {
    pub(crate) fn apply(&mut self, patch: UniversalTriggerbotPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.keybind, patch.keybind);
        set(&mut next.mode, patch.mode);
        set(&mut next.notify, patch.notify);
        set(&mut next.delay_ms, patch.delay_ms);
        set(&mut next.release_ms, patch.release_ms);
        set(&mut next.hitbox_multiplier, patch.hitbox_multiplier);
        set(&mut next.fov, patch.fov);
        set(&mut next.fov_check, patch.fov_check);
        set(&mut next.threshold, patch.threshold);
        set(&mut next.hitchance, patch.hitchance);
        set(&mut next.team_check, patch.team_check);
        set(&mut next.wallcheck, patch.wallcheck);
        set(&mut next.forcefield_check, patch.forcefield_check);
        set(&mut next.render_bots, patch.render_bots);
        set(&mut next.target_bone, patch.target_bone);
        set(&mut next.prediction_enabled, patch.prediction_enabled);
        set(&mut next.prediction_keybind, patch.prediction_keybind);
        set(&mut next.prediction_mode, patch.prediction_mode);
        set(&mut next.prediction_notify, patch.prediction_notify);
        set(&mut next.prediction_type, patch.prediction_type);
        set(&mut next.prediction_math_mode, patch.prediction_math_mode);
        set(&mut next.prediction_time_x, patch.prediction_time_x);
        set(&mut next.prediction_time_y, patch.prediction_time_y);
        set(&mut next.prediction_only_fov, patch.prediction_only_fov);
        set(&mut next.prediction_point, patch.prediction_point);
        set_color(
            &mut next.prediction_point_color,
            patch.prediction_point_color,
        )?;

        validate_optional_key("Universal Triggerbot keybind", next.keybind)?;
        validate_optional_key(
            "Universal Triggerbot prediction keybind",
            next.prediction_keybind,
        )?;
        if next.delay_ms > 5_000 {
            return Err("Universal Triggerbot delay must be between 0 and 5000 ms".to_string());
        }
        if next.release_ms > 250 {
            return Err("Universal Triggerbot release must be between 0 and 250 ms".to_string());
        }
        if next.hitchance > 100 {
            return Err("Universal Triggerbot hitchance must be between 0 and 100".to_string());
        }
        validate_float("Universal Triggerbot FOV", next.fov, 1.0, 2_000.0)?;
        validate_float("Universal Triggerbot threshold", next.threshold, 1.0, 500.0)?;
        validate_float(
            "Universal Triggerbot hitbox multiplier",
            next.hitbox_multiplier,
            0.1,
            5.0,
        )?;
        validate_float(
            "Universal Triggerbot horizontal prediction",
            next.prediction_time_x,
            0.0,
            100.0,
        )?;
        validate_float(
            "Universal Triggerbot vertical prediction",
            next.prediction_time_y,
            0.0,
            100.0,
        )?;
        *self = next;
        Ok(())
    }
}
