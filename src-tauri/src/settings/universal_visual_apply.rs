use super::*;

impl UniversalEspSettings {
    pub(crate) fn apply(&mut self, patch: UniversalEspPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.arrow_distance, patch.arrow_distance);
        set(&mut next.arrow_opacity, patch.arrow_opacity);
        set(&mut next.arrow_size, patch.arrow_size);
        set(&mut next.box_fill_opacity, patch.box_fill_opacity);
        set(&mut next.box_filled, patch.box_filled);
        set(&mut next.box_outline, patch.box_outline);
        set(&mut next.box_thickness, patch.box_thickness);
        set(&mut next.box_type, patch.box_type);
        set(&mut next.fixed_height, patch.fixed_height);
        set(&mut next.sizing_type, patch.sizing_type);
        set(&mut next.chams_enabled, patch.chams_enabled);
        set(&mut next.chams_fill, patch.chams_fill);
        set(&mut next.chams_fill_opacity, patch.chams_fill_opacity);
        set_color(
            &mut next.chams_hidden_fill_color,
            patch.chams_hidden_fill_color,
        )?;
        set(&mut next.chams_outline, patch.chams_outline);
        set(&mut next.chams_outline_opacity, patch.chams_outline_opacity);
        set_color(
            &mut next.chams_target_fill_color,
            patch.chams_target_fill_color,
        )?;
        set_color(&mut next.chams_team_fill_color, patch.chams_team_fill_color)?;
        set(&mut next.chams_through_walls, patch.chams_through_walls);
        set(&mut next.direction_length, patch.direction_length);
        set(&mut next.enemy_esp, patch.enemy_esp);
        set(&mut next.enabled, patch.enabled);
        set(&mut next.fade_distance, patch.fade_distance);
        set(&mut next.font, patch.font);
        set(&mut next.font_size, patch.font_size);
        set(&mut next.glow, patch.glow);
        set_color(&mut next.glow_color, patch.glow_color)?;
        set(&mut next.glow_thickness, patch.glow_thickness);
        set(&mut next.head_dot, patch.head_dot);
        set(&mut next.head_dot_glow, patch.head_dot_glow);
        set_color(&mut next.head_dot_glow_color, patch.head_dot_glow_color)?;
        set(&mut next.head_dot_glow_size, patch.head_dot_glow_size);
        set(&mut next.ignore_friends, patch.ignore_friends);
        set(&mut next.team_check, patch.team_check);
        set(&mut next.wallcheck, patch.wallcheck);
        set(&mut next.render_bots, patch.render_bots);
        set(&mut next.self_esp, patch.self_esp);
        set(&mut next.max_distance, patch.max_distance);
        set_color(&mut next.visible_color, patch.visible_color)?;
        set_color(&mut next.text_color, patch.text_color)?;
        set_color(&mut next.not_visible_color, patch.not_visible_color)?;
        set(&mut next.box_enabled, patch.box_enabled);
        set(&mut next.name, patch.name);
        set(&mut next.display_name, patch.display_name);
        set(&mut next.offscreen_style, patch.offscreen_style);
        set(&mut next.health_bar, patch.health_bar);
        set_color(&mut next.health_bar_color, patch.health_bar_color)?;
        set(&mut next.health_based_color, patch.health_based_color);
        set_color(&mut next.health_high_color, patch.health_high_color)?;
        set_color(&mut next.health_low_color, patch.health_low_color)?;
        set(&mut next.health_text, patch.health_text);
        set(&mut next.health_text_position, patch.health_text_position);
        set(&mut next.distance, patch.distance);
        set(&mut next.weapons, patch.weapons);
        set(&mut next.skeleton, patch.skeleton);
        set(&mut next.tracers, patch.tracers);
        set(&mut next.indicator, patch.indicator);
        set(&mut next.joint_dots, patch.joint_dots);
        set(&mut next.look_direction, patch.look_direction);
        set(&mut next.prediction_dot, patch.prediction_dot);
        set(&mut next.profile_picture, patch.profile_picture);
        set(&mut next.skeleton_thickness, patch.skeleton_thickness);
        set(&mut next.snapline, patch.snapline);
        set_color(&mut next.target_color, patch.target_color)?;
        set(&mut next.target_highlight, patch.target_highlight);
        set(&mut next.target_line, patch.target_line);
        set(&mut next.target_part_dot, patch.target_part_dot);
        set_color(&mut next.team_color, patch.team_color)?;
        set(&mut next.team_esp, patch.team_esp);
        set(&mut next.team_label, patch.team_label);
        set(&mut next.text_background, patch.text_background);
        set_color(&mut next.text_background_color, patch.text_background_color)?;
        set(&mut next.text_gradient, patch.text_gradient);
        set_color(&mut next.text_gradient_color, patch.text_gradient_color)?;
        set(&mut next.text_outline, patch.text_outline);
        set(&mut next.text_shadow, patch.text_shadow);
        set(&mut next.tracer_origin, patch.tracer_origin);
        set(&mut next.tracer_thickness, patch.tracer_thickness);
        validate_float(
            "Universal ESP maximum distance",
            next.max_distance,
            1.0,
            20_000.0,
        )?;
        next.fade_distance = next.fade_distance.min(next.max_distance);
        validate_float(
            "Universal ESP fade distance",
            next.fade_distance,
            0.0,
            next.max_distance,
        )?;
        validate_float("Universal ESP box thickness", next.box_thickness, 0.5, 5.0)?;
        validate_float(
            "Universal ESP box fill opacity",
            next.box_fill_opacity,
            0.0,
            1.0,
        )?;
        validate_float(
            "Universal ESP skeleton thickness",
            next.skeleton_thickness,
            0.5,
            5.0,
        )?;
        validate_float(
            "Universal ESP tracer thickness",
            next.tracer_thickness,
            0.5,
            5.0,
        )?;
        validate_float(
            "Universal ESP direction length",
            next.direction_length,
            4.0,
            100.0,
        )?;
        validate_float("Universal ESP arrow size", next.arrow_size, 6.0, 32.0)?;
        validate_float(
            "Universal ESP arrow distance",
            next.arrow_distance,
            12.0,
            120.0,
        )?;
        validate_float("Universal ESP arrow opacity", next.arrow_opacity, 0.05, 1.0)?;
        validate_float("Universal ESP font size", next.font_size, 8.0, 24.0)?;
        validate_float("Universal ESP fixed height", next.fixed_height, 24.0, 320.0)?;
        validate_float(
            "Universal ESP glow thickness",
            next.glow_thickness,
            1.0,
            12.0,
        )?;
        validate_float(
            "Universal ESP head dot glow size",
            next.head_dot_glow_size,
            3.0,
            24.0,
        )?;
        validate_float(
            "Universal chams fill opacity",
            next.chams_fill_opacity,
            0.05,
            1.0,
        )?;
        validate_float(
            "Universal chams outline opacity",
            next.chams_outline_opacity,
            0.05,
            1.0,
        )?;
        if !matches!(next.box_type.as_str(), "corner" | "full" | "cube") {
            return Err("Universal ESP box type must be corner, full, or cube".to_string());
        }
        if !matches!(next.sizing_type.as_str(), "projected" | "fixed") {
            return Err("Universal ESP sizing type must be projected or fixed".to_string());
        }
        if !matches!(
            next.health_text_position.as_str(),
            "top" | "bottom" | "left" | "right"
        ) {
            return Err(
                "Universal ESP health text position must be top, bottom, left, or right"
                    .to_string(),
            );
        }
        if !matches!(
            next.offscreen_style.as_str(),
            "avatar_chip" | "minimal_chevron" | "segmented_arc"
        ) {
            return Err(
                "Universal ESP offscreen style must be avatar_chip, minimal_chevron, or segmented_arc"
                    .to_string(),
            );
        }
        if !matches!(next.tracer_origin.as_str(), "bottom" | "center" | "mouse") {
            return Err("Universal ESP tracer origin must be bottom, center, or mouse".to_string());
        }
        if !matches!(next.font.as_str(), "inter" | "inter_medium" | "monospace") {
            return Err("Universal ESP font must be inter, inter_medium, or monospace".to_string());
        }
        *self = next;
        Ok(())
    }
}

impl UniversalUtilitiesSettings {
    pub(crate) fn apply(&mut self, patch: UniversalUtilitiesPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.array_list_enabled, patch.array_list_enabled);
        set(
            &mut next.damage_reticles_enabled,
            patch.damage_reticles_enabled,
        );
        set(&mut next.lag_notifier_enabled, patch.lag_notifier_enabled);
        set(&mut next.music_player_enabled, patch.music_player_enabled);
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
        validate_waypoints(&next.waypoints)?;
        next.crosshair.validate()?;
        *self = next;
        Ok(())
    }
}

fn validate_waypoints(waypoints: &[UniversalWaypointSettings]) -> Result<(), String> {
    if waypoints.len() > 32 {
        return Err("Universal waypoints are limited to 32 entries".to_string());
    }
    let mut ids = std::collections::HashSet::with_capacity(waypoints.len());
    for waypoint in waypoints {
        let id = uuid::Uuid::parse_str(&waypoint.id)
            .map_err(|_| "Universal waypoint ID is invalid".to_string())?
            .hyphenated()
            .to_string();
        if waypoint.id != id || !ids.insert(id) {
            return Err("Universal waypoint IDs must be unique canonical UUIDs".to_string());
        }
        let name = waypoint.name.trim();
        if name != waypoint.name
            || name.is_empty()
            || name.chars().count() > 48
            || name.chars().any(char::is_control)
        {
            return Err("Universal waypoint name is invalid".to_string());
        }
        if waypoint.place_id == 0 || waypoint.created_at_ms == 0 {
            return Err("Universal waypoint metadata is invalid".to_string());
        }
        if ![
            waypoint.position.x,
            waypoint.position.y,
            waypoint.position.z,
        ]
        .into_iter()
        .all(|value| value.is_finite() && value.abs() <= 10_000_000.0)
        {
            return Err("Universal waypoint position is invalid".to_string());
        }
    }

    Ok(())
}

impl UniversalCrosshairSettings {
    fn apply(&mut self, patch: UniversalCrosshairPatch) -> Result<(), String> {
        let mut next = self.clone();
        set(&mut next.enabled, patch.enabled);
        set_color(&mut next.color, patch.color)?;
        set(&mut next.dot, patch.dot);
        set_color(&mut next.dot_color, patch.dot_color)?;
        set(&mut next.dot_color_enabled, patch.dot_color_enabled);
        set(&mut next.dot_scale, patch.dot_scale);
        set(&mut next.follow_target, patch.follow_target);
        set(&mut next.size, patch.size);
        set(&mut next.gap, patch.gap);
        set(&mut next.lines, patch.lines);
        set(&mut next.opacity, patch.opacity);
        set(&mut next.outline, patch.outline);
        set_color(&mut next.outline_color, patch.outline_color)?;
        set(&mut next.outline_thickness, patch.outline_thickness);
        set(&mut next.rotation, patch.rotation);
        set(&mut next.segments, patch.segments);
        set(&mut next.spin_enabled, patch.spin_enabled);
        set(&mut next.spin_speed, patch.spin_speed);
        set_color(&mut next.target_color, patch.target_color)?;
        set(&mut next.target_color_enabled, patch.target_color_enabled);
        set(&mut next.thickness, patch.thickness);
        next.validate()?;
        *self = next;
        Ok(())
    }

    fn validate(&mut self) -> Result<(), String> {
        let color = self.color.clone();
        set_color(&mut self.color, Some(color))?;
        let dot_color = self.dot_color.clone();
        set_color(&mut self.dot_color, Some(dot_color))?;
        let outline_color = self.outline_color.clone();
        set_color(&mut self.outline_color, Some(outline_color))?;
        let target_color = self.target_color.clone();
        set_color(&mut self.target_color, Some(target_color))?;
        validate_float("Universal crosshair size", self.size, 2.0, 30.0)?;
        validate_float("Universal crosshair gap", self.gap, 0.0, 20.0)?;
        validate_float("Universal crosshair thickness", self.thickness, 1.0, 5.0)?;
        validate_float("Universal crosshair dot scale", self.dot_scale, 0.5, 5.0)?;
        validate_float(
            "Universal crosshair outline thickness",
            self.outline_thickness,
            0.5,
            5.0,
        )?;
        validate_float("Universal crosshair opacity", self.opacity, 0.05, 1.0)?;
        validate_float("Universal crosshair rotation", self.rotation, -180.0, 180.0)?;
        if !(2..=12).contains(&self.segments) {
            return Err("Universal crosshair segments must be between 2 and 12".to_string());
        }
        validate_float(
            "Universal crosshair spin speed",
            self.spin_speed,
            1.0,
            720.0,
        )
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
        apply_bound(&mut next.infinite_jump, patch.infinite_jump)?;
        apply_bound(&mut next.anti_fling, patch.anti_fling)?;
        if let Some(click_tp) = patch.click_tp {
            set(&mut next.click_tp.enabled, click_tp.enabled);
            set(&mut next.click_tp.keybind, click_tp.keybind);
            set(&mut next.click_tp.notify, click_tp.notify);
            set(&mut next.click_tp.max_distance, click_tp.max_distance);
            validate_float(
                "Universal click teleport distance",
                next.click_tp.max_distance,
                25.0,
                10_000.0,
            )?;
        }
        if let Some(hitbox) = patch.hitbox_extender {
            set(&mut next.hitbox_extender.enabled, hitbox.enabled);
            set(&mut next.hitbox_extender.visualize, hitbox.visualize);
            set(&mut next.hitbox_extender.team_check, hitbox.team_check);
            set(&mut next.hitbox_extender.health_check, hitbox.health_check);
            set(&mut next.hitbox_extender.size, hitbox.size);
            set(&mut next.hitbox_extender.part, hitbox.part);
            set_color(&mut next.hitbox_extender.color, hitbox.color)?;
            validate_float(
                "Universal hitbox size",
                next.hitbox_extender.size,
                1.0,
                50.0,
            )?;
        }
        if let Some(backtrack) = patch.backtrack {
            apply_bound(&mut next.backtrack.binding, backtrack.binding)?;
            set(&mut next.backtrack.use_tick, backtrack.use_tick);
            set(&mut next.backtrack.interval_ms, backtrack.interval_ms);
            set(&mut next.backtrack.visualize, backtrack.visualize);
            set_color(&mut next.backtrack.color, backtrack.color)?;
            if !(25..=1_000).contains(&next.backtrack.interval_ms) {
                return Err(
                    "Universal backtrack interval must be between 25 and 1000 ms".to_string(),
                );
            }
        }
        if let Some(hovering) = patch.target_hovering {
            apply_bound(&mut next.target_hovering.binding, hovering.binding)?;
            set(
                &mut next.target_hovering.display_circle,
                hovering.display_circle,
            );
            set_color(&mut next.target_hovering.color, hovering.color)?;
            set(&mut next.target_hovering.radius, hovering.radius);
            set(&mut next.target_hovering.speed, hovering.speed);
            set(&mut next.target_hovering.team_check, hovering.team_check);
            set(
                &mut next.target_hovering.health_check,
                hovering.health_check,
            );
            validate_float(
                "Universal target hovering radius",
                next.target_hovering.radius,
                2.0,
                100.0,
            )?;
            validate_float(
                "Universal target hovering speed",
                next.target_hovering.speed,
                1.0,
                720.0,
            )?;
        }
        if let Some(desync) = patch.desync {
            apply_bound(&mut next.desync.binding, desync.binding)?;
            set(
                &mut next.desync.remove_walk_animation,
                desync.remove_walk_animation,
            );
            set(
                &mut next.desync.display_server_position,
                desync.display_server_position,
            );
            set(
                &mut next.desync.reset_on_desync_off,
                desync.reset_on_desync_off,
            );
            set(&mut next.desync.use_tick, desync.use_tick);
            set(&mut next.desync.interval_ms, desync.interval_ms);
            if !(25..=1_000).contains(&next.desync.interval_ms) {
                return Err("Universal desync interval must be between 25 and 1000 ms".to_string());
            }
        }
        if let Some(timer) = patch.timer {
            apply_bound(&mut next.timer.binding, timer.binding)?;
            set(&mut next.timer.multiply, timer.multiply);
            validate_float("Universal timer multiplier", next.timer.multiply, 1.0, 8.0)?;
            if (next.timer.multiply - next.timer.multiply.round()).abs() > f32::EPSILON {
                return Err(
                    "Universal timer multiplier must be a whole value from 1 through 8".to_string(),
                );
            }
        }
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
            &mut next.float,
            patch.float,
            "Universal float height",
            -100.0,
            100.0,
        )?;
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
            set_color(&mut next.fog.color, fog.color)?;
            validate_float("Universal fog start", next.fog.start, 0.0, 100_000.0)?;
            validate_float("Universal fog end", next.fog.end, 0.0, 100_000.0)?;
            if next.fog.start > next.fog.end {
                return Err("Universal fog start must not exceed fog end".to_string());
            }
        }
        apply_world_value(
            &mut next.exposure,
            patch.exposure,
            "Universal world exposure",
            -5.0,
            5.0,
        )?;
        if let Some(sky) = patch.sky {
            set(&mut next.sky.enabled, sky.enabled);
            set(&mut next.sky.skybox_bk, sky.skybox_bk);
            set(&mut next.sky.skybox_dn, sky.skybox_dn);
            set(&mut next.sky.skybox_ft, sky.skybox_ft);
            set(&mut next.sky.skybox_lf, sky.skybox_lf);
            set(&mut next.sky.skybox_rt, sky.skybox_rt);
            set(&mut next.sky.skybox_up, sky.skybox_up);
        }
        validate_sky_asset_id("Universal sky back", &next.sky.skybox_bk)?;
        validate_sky_asset_id("Universal sky down", &next.sky.skybox_dn)?;
        validate_sky_asset_id("Universal sky front", &next.sky.skybox_ft)?;
        validate_sky_asset_id("Universal sky left", &next.sky.skybox_lf)?;
        validate_sky_asset_id("Universal sky right", &next.sky.skybox_rt)?;
        validate_sky_asset_id("Universal sky up", &next.sky.skybox_up)?;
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
        set(&mut next.custom_values, patch.custom_values);
        set(&mut next.fps_boost, patch.fps_boost);
        set(&mut next.gray_sky, patch.gray_sky);
        set(&mut next.lag_ball, patch.lag_ball);
        set(&mut next.disable_shadows, patch.disable_shadows);
        set(&mut next.disable_shadows_value, patch.disable_shadows_value);
        set(&mut next.ping_boost, patch.ping_boost);
        set(&mut next.low_quality, patch.low_quality);
        set(&mut next.low_quality_value, patch.low_quality_value);
        set(&mut next.display_roblox_fps, patch.display_roblox_fps);
        set(&mut next.excluded_flags, patch.excluded_flags);
        set(
            &mut next.fps_ping_boost_streamable,
            patch.fps_ping_boost_streamable,
        );
        validate_fastflag_values(next.disable_shadows_value, next.low_quality_value)?;
        validate_custom_fastflags(&next.custom_values, &next.excluded_flags)?;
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

fn validate_sky_asset_id(label: &str, value: &str) -> Result<(), String> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > 20
        || !value.bytes().all(|byte| byte.is_ascii_digit())
        || value
            .parse::<u64>()
            .ok()
            .filter(|value| *value > 0)
            .is_none()
    {
        return Err(format!("{label} asset ID must be a positive integer"));
    }
    Ok(())
}
