impl AutoParrySettings {
    pub(crate) fn apply(&mut self, patch: AutoParryPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.keybind, patch.keybind);
        set(&mut next.mode, patch.mode);
        set(&mut next.notify, patch.notify);
        set(&mut next.parry_type, patch.parry_type);
        set(&mut next.game_parry_key, patch.game_parry_key);
        set(&mut next.preparry_enabled, patch.preparry_enabled);
        set(&mut next.kill_pre_parry, patch.kill_pre_parry);
        set(
            &mut next.kill_pre_parry_minimum_speed,
            patch.kill_pre_parry_minimum_speed,
        );
        set(&mut next.accuracy, patch.accuracy);
        set(&mut next.dot_protection, patch.dot_protection);
        apply_bound(&mut next.singularity_check, patch.singularity_check)?;
        set(&mut next.curve_multiplier, patch.curve_multiplier);
        apply_bound(&mut next.cooldown_protection, patch.cooldown_protection)?;
        set(&mut next.humanizer_enabled, patch.humanizer_enabled);
        set(&mut next.humanizer_keybind, patch.humanizer_keybind);
        set(&mut next.humanizer_mode, patch.humanizer_mode);
        set(&mut next.humanizer_notify, patch.humanizer_notify);
        set(
            &mut next.humanizer_distance_min,
            patch.humanizer_distance_min,
        );
        set(
            &mut next.humanizer_distance_max,
            patch.humanizer_distance_max,
        );
        set(&mut next.auto_curve_enabled, patch.auto_curve_enabled);
        set(&mut next.auto_curve_keybind, patch.auto_curve_keybind);
        set(&mut next.auto_curve_mode, patch.auto_curve_mode);
        set(&mut next.auto_curve_notify, patch.auto_curve_notify);
        set(&mut next.camera_sensitivity, patch.camera_sensitivity);
        set(&mut next.curve_mode, patch.curve_mode);
        set(&mut next.hotkey_mode, patch.hotkey_mode);
        set(&mut next.curve_angle, patch.curve_angle);
        set(&mut next.backwards_y, patch.backwards_y);
        set(&mut next.accelerated_y, patch.accelerated_y);
        apply_bound(
            &mut next.randomized_curve_multiplier,
            patch.randomized_curve_multiplier,
        )?;
        set(&mut next.min_curve_multiplier, patch.min_curve_multiplier);
        set(&mut next.max_curve_multiplier, patch.max_curve_multiplier);
        set(&mut next.dribble_mode, patch.dribble_mode);
        apply_bound(&mut next.dribble_detection, patch.dribble_detection)?;
        apply_bound(&mut next.bounty_detection, patch.bounty_detection)?;
        apply_bound(
            &mut next.aerodynamic_slash_detection,
            patch.aerodynamic_slash_detection,
        )?;
        apply_bound(&mut next.telekinesis_detection, patch.telekinesis_detection)?;
        apply_bound(&mut next.freeze_detection, patch.freeze_detection)?;
        apply_bound(&mut next.martyrdom_detection, patch.martyrdom_detection)?;
        apply_bound(&mut next.anti_phantom, patch.anti_phantom)?;
        set(&mut next.anti_phantom_mode, patch.anti_phantom_mode);
        if let Some(tuning) = patch.tuning {
            next.tuning.apply(tuning)?;
        }
        next.validate()?;
        *self = next;
        Ok(())
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        for (label, key) in [
            ("auto parry keybind", self.keybind),
            ("game parry key", self.game_parry_key),
            ("humanizer keybind", self.humanizer_keybind),
            ("auto curve keybind", self.auto_curve_keybind),
        ] {
            if !(1..=254).contains(&key) {
                return Err(format!("{label} must be a valid virtual key"));
            }
        }
        validate_float(
            "kill pre parry minimum speed",
            self.kill_pre_parry_minimum_speed,
            0.0,
            5_000.0,
        )?;
        validate_float("parry accuracy multiplier", self.accuracy, 0.0, 2.0)?;
        if !(-20..=30).contains(&self.humanizer_distance_min)
            || !(-20..=30).contains(&self.humanizer_distance_max)
        {
            return Err("humanizer distance must be between -20 and 30 studs".to_string());
        }
        if self.humanizer_distance_min > self.humanizer_distance_max {
            return Err("humanizer distance minimum cannot exceed maximum".to_string());
        }
        if !self.camera_sensitivity.is_finite() || !(0.1..=10.0).contains(&self.camera_sensitivity)
        {
            return Err("camera sensitivity must be between 0.1 and 10".to_string());
        }
        if !(-180..=180).contains(&self.curve_angle) {
            return Err("curve angle must be between -180 and 180".to_string());
        }
        if !(-100..=100).contains(&self.backwards_y) || !(-100..=100).contains(&self.accelerated_y)
        {
            return Err("curve Y level must be between -100 and 100".to_string());
        }
        validate_float("curve multiplier", self.curve_multiplier, 0.1, 5.0)?;
        validate_float(
            "minimum curve multiplier",
            self.min_curve_multiplier,
            0.1,
            5.0,
        )?;
        validate_float(
            "maximum curve multiplier",
            self.max_curve_multiplier,
            0.1,
            5.0,
        )?;
        if self.min_curve_multiplier > self.max_curve_multiplier {
            return Err("minimum curve multiplier cannot exceed maximum".to_string());
        }
        if self.dribble_mode == DribbleMode::ValidatedBinding {
            return Err("dribble mode requires a validated runtime binding".to_string());
        }
        if self.dribble_detection.enabled {
            return Err("legacy dribble detection is unavailable; use dribble mode".to_string());
        }
        self.tuning.validate()?;

        for (label, feature) in [
            ("singularity check", &self.singularity_check),
            ("cooldown protection", &self.cooldown_protection),
            (
                "randomized curve multiplier",
                &self.randomized_curve_multiplier,
            ),
            ("dribble detection", &self.dribble_detection),
            ("bounty detection", &self.bounty_detection),
            (
                "aerodynamic slash detection",
                &self.aerodynamic_slash_detection,
            ),
            ("telekinesis detection", &self.telekinesis_detection),
            ("freeze detection", &self.freeze_detection),
            ("martyrdom detection", &self.martyrdom_detection),
            ("anti phantom", &self.anti_phantom),
        ] {
            feature.validate(label)?;
        }
        Ok(())
    }
}

impl AutoParryTuningSettings {
    pub(crate) fn apply(&mut self, patch: AutoParryTuningPatch) -> Result<(), String> {
        set(&mut self.minimum_lead_ms, patch.minimum_lead_ms);
        set(&mut self.maximum_lead_ms, patch.maximum_lead_ms);
        set(&mut self.lag_minimum_lead_ms, patch.lag_minimum_lead_ms);
        set(&mut self.lag_maximum_lead_ms, patch.lag_maximum_lead_ms);
        set(&mut self.fast_lead_start_speed, patch.fast_lead_start_speed);
        set(&mut self.fast_lead_base_ms, patch.fast_lead_base_ms);
        set(
            &mut self.fast_lead_per_speed_ms,
            patch.fast_lead_per_speed_ms,
        );
        set(&mut self.lag_lead_bonus_ms, patch.lag_lead_bonus_ms);
        set(&mut self.close_clash_distance, patch.close_clash_distance);
        set(
            &mut self.close_clash_full_distance,
            patch.close_clash_full_distance,
        );
        set(
            &mut self.close_clash_base_bonus_ms,
            patch.close_clash_base_bonus_ms,
        );
        set(
            &mut self.close_clash_speed_bonus_ms,
            patch.close_clash_speed_bonus_ms,
        );
        set(
            &mut self.contact_override_speed,
            patch.contact_override_speed,
        );
        set(&mut self.clash_minimum_radius, patch.clash_minimum_radius);
        set(&mut self.clash_maximum_radius, patch.clash_maximum_radius);
        set(
            &mut self.target_reentry_distance,
            patch.target_reentry_distance,
        );
        set(&mut self.pass_radial_minimum, patch.pass_radial_minimum);
        set(&mut self.recovery_enabled, patch.recovery_enabled);
        set(&mut self.recovery_delay_ms, patch.recovery_delay_ms);
        set(
            &mut self.recovery_normal_delay_ms,
            patch.recovery_normal_delay_ms,
        );
        set(&mut self.recovery_deadline_ms, patch.recovery_deadline_ms);
        set(&mut self.recovery_distance, patch.recovery_distance);
        self.validate()
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        for (label, value) in [
            ("minimum lead", self.minimum_lead_ms),
            ("maximum lead", self.maximum_lead_ms),
            ("lag minimum lead", self.lag_minimum_lead_ms),
            ("lag maximum lead", self.lag_maximum_lead_ms),
            ("fast lead base", self.fast_lead_base_ms),
            ("lag lead bonus", self.lag_lead_bonus_ms),
            ("close clash base bonus", self.close_clash_base_bonus_ms),
            ("close clash speed bonus", self.close_clash_speed_bonus_ms),
            ("recovery deadline", self.recovery_deadline_ms),
        ] {
            validate_float(label, value, 0.0, 1_000.0)?;
        }
        for (label, value) in [
            ("fast lead start speed", self.fast_lead_start_speed),
            ("contact override speed", self.contact_override_speed),
        ] {
            validate_float(label, value, 0.0, 2_000.0)?;
        }
        validate_float("fast lead per speed", self.fast_lead_per_speed_ms, 0.0, 5.0)?;
        for (label, value) in [
            ("close clash distance", self.close_clash_distance),
            ("close clash full distance", self.close_clash_full_distance),
            ("clash minimum radius", self.clash_minimum_radius),
            ("clash maximum radius", self.clash_maximum_radius),
            ("target reentry distance", self.target_reentry_distance),
            ("pass radial minimum", self.pass_radial_minimum),
            ("recovery distance", self.recovery_distance),
        ] {
            validate_float(label, value, 0.0, 200.0)?;
        }
        if self.minimum_lead_ms > self.maximum_lead_ms
            || self.lag_minimum_lead_ms > self.lag_maximum_lead_ms
        {
            return Err("minimum lead cannot exceed maximum lead".to_string());
        }
        if self.close_clash_full_distance > self.close_clash_distance {
            return Err("full clash distance cannot exceed close clash distance".to_string());
        }
        if self.clash_minimum_radius > self.clash_maximum_radius {
            return Err("minimum clash radius cannot exceed maximum clash radius".to_string());
        }
        if self.recovery_delay_ms > 1_000 || self.recovery_normal_delay_ms > 1_000 {
            return Err("recovery delay must be between 0 and 1000 ms".to_string());
        }
        Ok(())
    }
}

impl AutoSpamTuningSettings {
    pub(crate) fn apply(&mut self, patch: AutoSpamTuningPatch) -> Result<(), String> {
        set(&mut self.post_parry_grace_ms, patch.post_parry_grace_ms);
        set(
            &mut self.contact_rescue_grace_ms,
            patch.contact_rescue_grace_ms,
        );
        set(
            &mut self.contact_rescue_delay_ms,
            patch.contact_rescue_delay_ms,
        );
        set(
            &mut self.contact_rescue_window_ms,
            patch.contact_rescue_window_ms,
        );
        set(
            &mut self.contact_rescue_distance,
            patch.contact_rescue_distance,
        );
        set(&mut self.clash_player_distance, patch.clash_player_distance);
        set(&mut self.clash_minimum_speed, patch.clash_minimum_speed);
        set(&mut self.clash_maximum_tti_ms, patch.clash_maximum_tti_ms);
        set(&mut self.clash_confirm_speed, patch.clash_confirm_speed);
        set(&mut self.clash_latch_ms, patch.clash_latch_ms);
        set(
            &mut self.source_parry_window_ms,
            patch.source_parry_window_ms,
        );
        self.validate()
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        for (label, value) in [
            ("post parry grace", self.post_parry_grace_ms),
            ("contact rescue grace", self.contact_rescue_grace_ms),
            ("contact rescue delay", self.contact_rescue_delay_ms),
            ("contact rescue window", self.contact_rescue_window_ms),
            ("clash latch", self.clash_latch_ms),
            ("source parry window", self.source_parry_window_ms),
        ] {
            if value > 1_000 {
                return Err(format!("{label} must be between 0 and 1000 ms"));
            }
        }
        for (label, value) in [
            ("contact rescue distance", self.contact_rescue_distance),
            ("clash player distance", self.clash_player_distance),
        ] {
            validate_float(label, value, 0.0, 200.0)?;
        }
        validate_float(
            "clash minimum speed",
            self.clash_minimum_speed,
            0.0,
            2_000.0,
        )?;
        validate_float(
            "clash confirm speed",
            self.clash_confirm_speed,
            0.0,
            2_000.0,
        )?;
        validate_float(
            "clash maximum time to impact",
            self.clash_maximum_tti_ms,
            0.0,
            1_000.0,
        )?;
        if self.contact_rescue_delay_ms > self.contact_rescue_window_ms {
            return Err("contact rescue delay cannot exceed its window".to_string());
        }
        Ok(())
    }
}
use super::*;
