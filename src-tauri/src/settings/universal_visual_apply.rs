use super::*;

impl UniversalEspSettings {
    pub(crate) fn apply(&mut self, patch: UniversalEspPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set(&mut next.style, patch.style);
        set(&mut next.team_check, patch.team_check);
        set(&mut next.wallcheck, patch.wallcheck);
        set(&mut next.wallcheck_action, patch.wallcheck_action);
        set(&mut next.render_bots, patch.render_bots);
        set(&mut next.max_distance, patch.max_distance);
        set_color(&mut next.visible_color, patch.visible_color)?;
        set_color(&mut next.not_visible_color, patch.not_visible_color)?;
        set(&mut next.box_enabled, patch.box_enabled);
        set(&mut next.box_type, patch.box_type);
        set(&mut next.box_fill, patch.box_fill);
        set_color(&mut next.box_fill_color, patch.box_fill_color)?;
        set(&mut next.box_glow, patch.box_glow);
        set_color(&mut next.box_glow_color, patch.box_glow_color)?;
        set(&mut next.name, patch.name);
        set(&mut next.display_name, patch.display_name);
        set_color(&mut next.name_color, patch.name_color)?;
        set(&mut next.name_position, patch.name_position);
        set(&mut next.health_bar, patch.health_bar);
        set_color(&mut next.health_bar_color, patch.health_bar_color)?;
        set(&mut next.health_bar_position, patch.health_bar_position);
        set(&mut next.health_text, patch.health_text);
        set_color(&mut next.health_text_color, patch.health_text_color)?;
        set(&mut next.health_text_position, patch.health_text_position);
        set(&mut next.distance, patch.distance);
        set_color(&mut next.distance_color, patch.distance_color)?;
        set(&mut next.distance_position, patch.distance_position);
        set(&mut next.weapons, patch.weapons);
        set_color(&mut next.weapon_color, patch.weapon_color)?;
        set(&mut next.weapon_position, patch.weapon_position);
        set(&mut next.skeleton, patch.skeleton);
        set_color(&mut next.skeleton_color, patch.skeleton_color)?;
        set(&mut next.flags, patch.flags);
        set_color(&mut next.flags_color, patch.flags_color)?;
        set(&mut next.flags_position, patch.flags_position);
        set(&mut next.tracers, patch.tracers);
        set_color(&mut next.tracer_color, patch.tracer_color)?;
        set(&mut next.tracer_origin, patch.tracer_origin);
        set(&mut next.tracer_bezier, patch.tracer_bezier);
        set(&mut next.tracer_tension, patch.tracer_tension);
        set(&mut next.tracer_thickness, patch.tracer_thickness);
        set(&mut next.origin_x, patch.origin_x);
        set(&mut next.origin_y, patch.origin_y);
        set(&mut next.china_hat, patch.china_hat);
        set_color(&mut next.china_hat_color, patch.china_hat_color)?;
        set(&mut next.indicator, patch.indicator);
        set_color(&mut next.indicator_color, patch.indicator_color)?;
        set(&mut next.sonar, patch.sonar);
        set_color(&mut next.sonar_color, patch.sonar_color)?;
        set(&mut next.sonar_base_radius, patch.sonar_base_radius);
        set(
            &mut next.sonar_pulse_multiplier,
            patch.sonar_pulse_multiplier,
        );
        set(&mut next.sonar_thickness, patch.sonar_thickness);
        set(&mut next.chams, patch.chams);
        set_color(&mut next.chams_color, patch.chams_color)?;
        set(&mut next.glow, patch.glow);
        set_color(&mut next.glow_color, patch.glow_color)?;
        set(&mut next.glow_value, patch.glow_value);
        set_color(&mut next.external_2_box_color, patch.external_2_box_color)?;
        set_color(
            &mut next.external_2_chams_color,
            patch.external_2_chams_color,
        )?;
        set_color(&mut next.external_2_glow_color, patch.external_2_glow_color)?;
        set_color(
            &mut next.external_2_health_bar_color,
            patch.external_2_health_bar_color,
        )?;
        validate_float(
            "Universal ESP maximum distance",
            next.max_distance,
            1.0,
            20_000.0,
        )?;
        validate_float(
            "Universal ESP tracer tension",
            next.tracer_tension,
            0.0,
            1.0,
        )?;
        validate_float(
            "Universal ESP tracer thickness",
            next.tracer_thickness,
            0.1,
            12.0,
        )?;
        validate_float("Universal ESP origin X", next.origin_x, 0.0, 1.0)?;
        validate_float("Universal ESP origin Y", next.origin_y, 0.0, 1.0)?;
        validate_float(
            "Universal ESP sonar base radius",
            next.sonar_base_radius,
            1.0,
            200.0,
        )?;
        validate_float(
            "Universal ESP sonar pulse multiplier",
            next.sonar_pulse_multiplier,
            0.0,
            5.0,
        )?;
        validate_float(
            "Universal ESP sonar thickness",
            next.sonar_thickness,
            0.1,
            12.0,
        )?;
        validate_float("Universal ESP glow value", next.glow_value, 0.1, 20.0)?;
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
