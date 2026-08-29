use super::*;

pub(super) fn legacy_hit_part_mode(part: UniversalAimPart) -> UniversalHitPartMode {
    match part {
        UniversalAimPart::Random => UniversalHitPartMode::RandomLocked,
        UniversalAimPart::ClosestPart => UniversalHitPartMode::ClosestPart,
        _ => UniversalHitPartMode::Fixed,
    }
}

pub(super) fn legacy_lead_ms(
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

pub(super) fn legacy_response_ms(smoothness: f32, sensitivity: f32) -> f32 {
    let old_factor = ((1.0 - smoothness.clamp(0.0, 0.99)) * sensitivity.clamp(0.1, 5.0) * 0.1)
        .clamp(0.001, 0.999);
    (-0.004 / (1.0 - old_factor).ln() * 1_000.0).clamp(1.0, 2_000.0)
}

pub(super) fn legacy_migration_notice(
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

pub(super) fn validate_confidence_thresholds(
    value: &UniversalMotionSettings,
) -> Result<(), String> {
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
