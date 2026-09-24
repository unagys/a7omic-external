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
        set(&mut next.custom_values, patch.custom_values);
        set(&mut next.excluded_flags, patch.excluded_flags);
        validate_fastflag_values(next.disable_shadows_value, next.low_quality_value)?;
        crate::services::fastflags::validate_values(&next.custom_values, &next.excluded_flags)?;
        *self = next;
        Ok(())
    }
}

impl UniversalUtilitiesSettings {
    pub(crate) fn apply(&mut self, patch: UniversalUtilitiesPatch) -> Result<(), String> {
        set(&mut self.array_list_enabled, patch.array_list_enabled);
        set(&mut self.damage_reticles_enabled, patch.damage_reticles_enabled);
        set(&mut self.lag_notifier_enabled, patch.lag_notifier_enabled);
        set(&mut self.music_player_enabled, patch.music_player_enabled);
        set(&mut self.target_hud_enabled, patch.target_hud_enabled);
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
