impl TriggerbotSettings {
    pub(crate) fn apply(&mut self, patch: TriggerbotPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.keybind, patch.keybind);
        set(&mut next.mode, patch.mode);
        set(&mut next.notify, patch.notify);
        set(&mut next.parry_type, patch.parry_type);
        set(&mut next.reaction_time_ms, patch.reaction_time_ms);
        set(&mut next.no_click_on_spawn, patch.no_click_on_spawn);
        set(&mut next.minimum_speed, patch.minimum_speed);
        set(
            &mut next.auto_turn_off_auto_parry,
            patch.auto_turn_off_auto_parry,
        );
        apply_bound(&mut next.singularity_detection, patch.singularity_detection)?;
        apply_bound(&mut next.dribble_detection, patch.dribble_detection)?;
        set(
            &mut next.randomized_reaction_time,
            patch.randomized_reaction_time,
        );
        set(&mut next.min_reaction_time_ms, patch.min_reaction_time_ms);
        set(&mut next.max_reaction_time_ms, patch.max_reaction_time_ms);
        validate_key("triggerbot keybind", next.keybind)?;
        if next.reaction_time_ms > 2_000 {
            return Err("triggerbot reaction time must be between 0 and 2000 ms".to_string());
        }
        validate_float("triggerbot minimum speed", next.minimum_speed, 0.0, 5_000.0)?;
        if next.min_reaction_time_ms > 2_000 || next.max_reaction_time_ms > 2_000 {
            return Err("random reaction time must be between 0 and 2000 ms".to_string());
        }
        if next.min_reaction_time_ms > next.max_reaction_time_ms {
            return Err("minimum reaction time cannot exceed maximum".to_string());
        }
        next.singularity_detection
            .validate("triggerbot singularity detection")?;
        next.dribble_detection
            .validate("triggerbot dribble detection")?;
        *self = next;
        Ok(())
    }
}

impl AbilityTriggerbotSettings {
    pub(crate) fn apply(&mut self, patch: AbilityTriggerbotPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.keybind, patch.keybind);
        set(&mut next.mode, patch.mode);
        set(&mut next.notify, patch.notify);
        set(&mut next.reaction_time_ms, patch.reaction_time_ms);
        set(&mut next.no_click_on_spawn, patch.no_click_on_spawn);
        set(&mut next.minimum_speed, patch.minimum_speed);
        apply_bound(&mut next.singularity_detection, patch.singularity_detection)?;
        set(
            &mut next.randomized_reaction_time,
            patch.randomized_reaction_time,
        );
        set(&mut next.min_reaction_time_ms, patch.min_reaction_time_ms);
        set(&mut next.max_reaction_time_ms, patch.max_reaction_time_ms);
        validate_key("ability triggerbot keybind", next.keybind)?;
        if next.reaction_time_ms > 2_000 {
            return Err(
                "ability triggerbot reaction time must be between 0 and 2000 ms".to_string(),
            );
        }
        validate_float(
            "ability triggerbot minimum speed",
            next.minimum_speed,
            0.0,
            5_000.0,
        )?;
        if next.min_reaction_time_ms > 2_000 || next.max_reaction_time_ms > 2_000 {
            return Err(
                "ability triggerbot random reaction time must be between 0 and 2000 ms".to_string(),
            );
        }
        if next.min_reaction_time_ms > next.max_reaction_time_ms {
            return Err(
                "ability triggerbot minimum reaction time cannot exceed maximum".to_string(),
            );
        }
        next.singularity_detection
            .validate("ability triggerbot singularity detection")?;
        *self = next;
        Ok(())
    }
}

impl AutoSpamSettings {
    pub(crate) fn apply(&mut self, patch: AutoSpamPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.keybind, patch.keybind);
        set(&mut next.mode, patch.mode);
        set(&mut next.notify, patch.notify);
        set(&mut next.rps, patch.rps);
        set(&mut next.slashes_fury, patch.slashes_fury);
        set(&mut next.slashes_fury_rps, patch.slashes_fury_rps);
        set(&mut next.parry_type, patch.parry_type);
        set(&mut next.spam_threshold, patch.spam_threshold);
        set(
            &mut next.min_spam_distance_speed_divisor,
            patch.min_spam_distance_speed_divisor,
        );
        set(&mut next.min_spam_distance, patch.min_spam_distance);
        set(&mut next.max_speed_divisor, patch.max_speed_divisor);
        set(&mut next.max_spam_distance, patch.max_spam_distance);
        apply_bound(&mut next.singularity_check, patch.singularity_check)?;
        apply_bound(&mut next.dribble_detection, patch.dribble_detection)?;
        apply_bound(&mut next.pulse_detection, patch.pulse_detection)?;
        if let Some(tuning) = patch.tuning {
            next.tuning.apply(tuning)?;
        }
        validate_spam("auto spam", next.keybind, next.rps)?;
        if !(50..=__SLASHES_FURY_MAX_RPS).contains(&next.slashes_fury_rps) {
            return Err("Slashes of Fury RPS must be between 50 and 500".to_string());
        }
        validate_float("auto spam threshold", next.spam_threshold, 0.1, 10.0)?;
        validate_float(
            "minimum spam distance speed divisor",
            next.min_spam_distance_speed_divisor,
            0.1,
            100.0,
        )?;
        validate_float("minimum spam distance", next.min_spam_distance, 0.0, 500.0)?;
        validate_float("maximum speed divisor", next.max_speed_divisor, 0.1, 100.0)?;
        validate_float("maximum spam distance", next.max_spam_distance, 0.0, 500.0)?;
        next.tuning.validate()?;
        next.singularity_check
            .validate("auto spam singularity check")?;
        next.dribble_detection
            .validate("auto spam dribble detection")?;
        next.pulse_detection.validate("auto spam pulse detection")?;
        *self = next;
        Ok(())
    }
}

impl ManualSpamSettings {
    pub(crate) fn apply(&mut self, patch: ManualSpamPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.keybind, patch.keybind);
        set(&mut next.mode, patch.mode);
        set(&mut next.notify, patch.notify);
        set(&mut next.target_cps, patch.target_cps);
        set(&mut next.parry_type, patch.parry_type);
        validate_key("manual spam keybind", next.keybind)?;
        if !(1..=1_000).contains(&next.target_cps) {
            return Err("manual spam CPS must be between 1 and 1000".to_string());
        }
        *self = next;
        Ok(())
    }
}

impl PlayerModsSettings {
    pub(crate) fn apply(&mut self, patch: PlayerModsPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.walkspeed_enabled, patch.walkspeed_enabled);
        set(&mut next.walkspeed, patch.walkspeed);
        set(&mut next.jump_power_enabled, patch.jump_power_enabled);
        set(&mut next.jump_power, patch.jump_power);
        set(&mut next.camera_fov_enabled, patch.camera_fov_enabled);
        set(&mut next.camera_fov_degrees, patch.camera_fov_degrees);
        set(&mut next.noclip_enabled, patch.noclip_enabled);
        set(&mut next.fly_enabled, patch.fly_enabled);
        set(&mut next.fly_speed, patch.fly_speed);
        set(&mut next.spinbot_enabled, patch.spinbot_enabled);
        set(&mut next.spinbot_speed, patch.spinbot_speed);
        validate_float("walkspeed", next.walkspeed, 0.0, 1_000.0)?;
        validate_float("jump power", next.jump_power, 0.0, 1_000.0)?;
        validate_float("camera FOV", next.camera_fov_degrees, 1.0, 120.0)?;
        validate_float("fly speed", next.fly_speed, 1.0, 1_000.0)?;
        validate_float("spinbot speed", next.spinbot_speed, -50.0, 50.0)?;
        *self = next;
        Ok(())
    }
}

impl FeatureBindingSettings {
    fn apply(&mut self, patch: FeatureBindingPatch, label: &str) -> Result<(), String> {
        set(&mut self.keybind, patch.keybind);
        set(&mut self.mode, patch.mode);
        set(&mut self.notify, patch.notify);
        validate_optional_key(&format!("{label} keybind"), self.keybind)
    }
}

impl PlayerBindingsSettings {
    pub(crate) fn apply(&mut self, patch: PlayerBindingsPatch) -> Result<(), String> {
        let mut next = self.clone();
        for (target, value, label) in [
            (&mut next.walkspeed, patch.walkspeed, "walkspeed"),
            (&mut next.jump_power, patch.jump_power, "jump power"),
            (&mut next.camera_fov, patch.camera_fov, "camera FOV"),
            (&mut next.noclip, patch.noclip, "noclip"),
            (&mut next.fly, patch.fly, "fly"),
            (&mut next.spinbot, patch.spinbot, "spinbot"),
        ] {
            if let Some(value) = value {
                target.apply(value, label)?;
            }
        }
        *self = next;
        Ok(())
    }
}

impl FastFlagSettings {
    pub(crate) fn apply(&mut self, patch: FastFlagPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(
            &mut next.continuously_set_fastflags,
            patch.continuously_set_fastflags,
        );
        set(&mut next.fps_boost, patch.fps_boost);
        set(&mut next.gray_sky, patch.gray_sky);
        set(&mut next.force_region, patch.force_region);
        set(&mut next.lag_ball, patch.lag_ball);
        set(&mut next.disable_shadows, patch.disable_shadows);
        set(&mut next.disable_shadows_value, patch.disable_shadows_value);
        set(&mut next.hide_gui, patch.hide_gui);
        set(&mut next.ping_boost, patch.ping_boost);
        set(&mut next.low_quality, patch.low_quality);
        set(&mut next.low_quality_value, patch.low_quality_value);
        set(&mut next.display_roblox_fps, patch.display_roblox_fps);
        set(
            &mut next.fps_ping_boost_streamable,
            patch.fps_ping_boost_streamable,
        );
        validate_fastflag_values(next.disable_shadows_value, next.low_quality_value)?;
        *self = next;
        Ok(())
    }
}

pub(crate) fn validate_fastflag_values(
    disable_shadows_value: i32,
    low_quality_value: i32,
) -> Result<(), String> {
    if !(0..=21).contains(&disable_shadows_value) {
        return Err("disable shadows value must be between 0 and 21".to_string());
    }
    if !(0..=255).contains(&low_quality_value) {
        return Err("low quality value must be between 0 and 255".to_string());
    }
    Ok(())
}

impl RankedTrackerSettings {
    pub(crate) fn apply(&mut self, patch: RankedTrackerPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.webhook_url, patch.webhook_url);
        next.webhook_url = next.webhook_url.trim().to_string();
        if !next.webhook_url.is_empty()
            && (!next.webhook_url.starts_with("https://") || next.webhook_url.len() > 2_048)
        {
            return Err("ranked tracker webhook must be an HTTPS URL".to_string());
        }
        *self = next;
        Ok(())
    }
}

impl BoundFeatureSettings {
    pub(crate) fn apply(&mut self, patch: BoundFeaturePatch) -> Result<(), String> {
        set(&mut self.enabled, patch.enabled);
        set(&mut self.keybind, patch.keybind);
        set(&mut self.mode, patch.mode);
        set(&mut self.notify, patch.notify);
        self.validate("feature keybind")
    }

    pub(crate) fn validate(&self, label: &str) -> Result<(), String> {
        validate_optional_key(&format!("{label} keybind"), self.keybind)
    }
}

pub(crate) fn apply_bound(
    target: &mut BoundFeatureSettings,
    patch: Option<BoundFeaturePatch>,
) -> Result<(), String> {
    if let Some(patch) = patch {
        let mut next = target.clone();
        next.apply(patch)?;
        *target = next;
    }

    Ok(())
}
use super::*;
