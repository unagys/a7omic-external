use super::*;

impl UniversalEspSettings {
    pub(crate) fn apply(&mut self, patch: UniversalEspPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.team_check, patch.team_check);
        set(&mut next.wallcheck, patch.wallcheck);
        set(&mut next.render_bots, patch.render_bots);
        set(&mut next.max_distance, patch.max_distance);
        set_color(&mut next.visible_color, patch.visible_color)?;
        set_color(&mut next.text_color, patch.text_color)?;
        set_color(&mut next.not_visible_color, patch.not_visible_color)?;
        set(&mut next.box_enabled, patch.box_enabled);
        set(&mut next.name, patch.name);
        set(&mut next.display_name, patch.display_name);
        set(&mut next.health_bar, patch.health_bar);
        set_color(&mut next.health_bar_color, patch.health_bar_color)?;
        set(&mut next.health_text, patch.health_text);
        set(&mut next.distance, patch.distance);
        set(&mut next.weapons, patch.weapons);
        set(&mut next.skeleton, patch.skeleton);
        set(&mut next.tracers, patch.tracers);
        set(&mut next.indicator, patch.indicator);
        validate_float(
            "Universal ESP maximum distance",
            next.max_distance,
            1.0,
            20_000.0,
        )?;
        *self = next;
        Ok(())
    }
}

impl UniversalUtilitiesSettings {
    pub(crate) fn apply(&mut self, patch: UniversalUtilitiesPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.target_hud_enabled, patch.target_hud_enabled);
        if let Some(crosshair) = patch.crosshair {
            next.crosshair.apply(crosshair)?;
        }
        if let Some(anti_afk) = patch.anti_afk {
            apply_bound(&mut next.anti_afk.binding, anti_afk.binding)?;
            set(&mut next.anti_afk.idle_seconds, anti_afk.idle_seconds);
            set(&mut next.anti_afk.key, anti_afk.key);
        }
        if let Some(auto_clicker) = patch.auto_clicker {
            apply_bound(&mut next.auto_clicker.binding, auto_clicker.binding)?;
            set(
                &mut next.auto_clicker.clicks_per_second,
                auto_clicker.clicks_per_second,
            );
        }
        next.anti_afk.binding.validate("Anti-AFK")?;
        next.auto_clicker.binding.validate("Auto Clicker")?;
        if let Some(freecam) = patch.freecam {
            apply_bound(&mut next.freecam.binding, freecam.binding)?;
            set(&mut next.freecam.speed, freecam.speed);
            set(&mut next.freecam.sensitivity, freecam.sensitivity);
        }
        next.freecam.binding.validate("Freecam")?;
        validate_float("Freecam speed", next.freecam.speed, 1.0, 200.0)?;
        validate_float("Freecam sensitivity", next.freecam.sensitivity, 0.01, 2.0)?;
        if !(60..=900).contains(&next.anti_afk.idle_seconds) {
            return Err("Anti-AFK idle time must be between 60 and 900 seconds".to_string());
        }
        if !(8..=254).contains(&next.anti_afk.key) {
            return Err("Anti-AFK requires a keyboard key".to_string());
        }
        if !(1..=30).contains(&next.auto_clicker.clicks_per_second) {
            return Err("Auto Clicker rate must be between 1 and 30 clicks per second".to_string());
        }
        next.crosshair.validate()?;
        *self = next;
        Ok(())
    }
}

impl UniversalCrosshairSettings {
    fn apply(&mut self, patch: UniversalCrosshairPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.color, patch.color);
        set(&mut next.size, patch.size);
        set(&mut next.gap, patch.gap);
        set(&mut next.thickness, patch.thickness);
        next.validate()?;
        *self = next;
        Ok(())
    }

    fn validate(&mut self) -> Result<(), String> {
        let color = self.color.clone();
        set_color(&mut self.color, Some(color))?;
        validate_float("Universal crosshair size", self.size, 2.0, 30.0)?;
        validate_float("Universal crosshair gap", self.gap, 0.0, 20.0)?;
        validate_float("Universal crosshair thickness", self.thickness, 1.0, 5.0)
    }
}

impl UniversalPlayerModsSettings {
    pub(crate) fn apply(&mut self, patch: UniversalPlayerModsPatch) -> Result<(), String> {
        let mut next = self.clone();
        apply_universal_modifier(
            &mut next.walkspeed,
            patch.walkspeed,
            "Universal walkspeed",
            0.0,
            500.0,
        )?;
        apply_universal_modifier(
            &mut next.jump_power,
            patch.jump_power,
            "Universal jump power",
            0.0,
            500.0,
        )?;
        apply_universal_modifier(
            &mut next.camera_fov,
            patch.camera_fov,
            "Universal camera FOV",
            1.0,
            120.0,
        )?;
        apply_bound(&mut next.noclip, patch.noclip)?;
        apply_universal_modifier(&mut next.fly, patch.fly, "Universal fly speed", 1.0, 500.0)?;
        apply_universal_modifier(
            &mut next.spinbot,
            patch.spinbot,
            "Universal spinbot speed",
            -50.0,
            50.0,
        )?;
        *self = next;
        Ok(())
    }
}

impl UniversalWorldSettings {
    pub(crate) fn apply(&mut self, patch: UniversalWorldPatch) -> Result<(), String> {
        let mut next = self.clone();
        apply_world_value(
            &mut next.time,
            patch.time,
            "Universal world time",
            0.0,
            24.0,
        )?;
        apply_world_value(
            &mut next.brightness,
            patch.brightness,
            "Universal world brightness",
            0.0,
            10.0,
        )?;
        if let Some(ambient) = patch.ambient {
            set(&mut next.ambient.enabled, ambient.enabled);
            set_color(&mut next.ambient.color, ambient.color)?;
        }
        if let Some(fog) = patch.fog {
            set(&mut next.fog.enabled, fog.enabled);
            set(&mut next.fog.start, fog.start);
            set(&mut next.fog.end, fog.end);
            validate_float("Universal fog start", next.fog.start, 0.0, 100_000.0)?;
            validate_float("Universal fog end", next.fog.end, 0.0, 100_000.0)?;
            if next.fog.start > next.fog.end {
                return Err("Universal fog start must not exceed fog end".to_string());
            }
        }
        *self = next;
        Ok(())
    }
}

impl UniversalFastFlagSettings {
    pub(crate) fn apply(&mut self, patch: UniversalFastFlagPatch) -> Result<(), String> {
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

fn apply_universal_modifier(
    target: &mut UniversalModifierSettings,
    patch: Option<UniversalModifierPatch>,
    label: &str,
    minimum: f32,
    maximum: f32,
) -> Result<(), String> {
    let Some(patch) = patch else {
        return Ok(());
    };
    let mut next = target.clone();
    apply_bound(&mut next.binding, patch.binding)?;
    set(&mut next.value, patch.value);
    validate_float(label, next.value, minimum, maximum)?;
    *target = next;
    Ok(())
}

fn apply_world_value(
    target: &mut UniversalWorldValueSettings,
    patch: Option<UniversalWorldValuePatch>,
    label: &str,
    minimum: f32,
    maximum: f32,
) -> Result<(), String> {
    let Some(patch) = patch else {
        return Ok(());
    };
    set(&mut target.enabled, patch.enabled);
    set(&mut target.value, patch.value);
    validate_float(label, target.value, minimum, maximum)
}
