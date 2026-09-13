use super::*;

impl UniversalSettings {
    pub(crate) fn migrate_legacy(&mut self, raw: &serde_json::Value) {
        self.migrate_legacy_aimbot(raw.pointer("/universal/aimbot"));
        self.migrate_legacy_esp(raw.pointer("/universal/esp"));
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

    pub(crate) fn migrate_legacy_esp(&mut self, esp: Option<&serde_json::Value>) {
        let Some(esp) = esp else {
            return;
        };
        if esp.get("team_esp").is_none()
            && let Some(team_check) = esp.get("team_check").and_then(serde_json::Value::as_bool)
        {
            self.esp.team_esp = !team_check;
        }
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
        if let Some(value) = patch.radar {
            next.radar.apply(value)?;
        }
        if let Some(value) = patch.player_mods {
            next.player_mods.apply(value)?;
        }
        if let Some(value) = patch.world {
            next.world.apply(value)?;
        }
        next.utilities.apply(patch.utilities.unwrap_or_default())?;
        if let Some(value) = patch.npcs {
            next.npcs = value;
        }
        if let Some(value) = patch.fastflags {
            next.fastflags.apply(value)?;
        }
        next.validate_custom_npcs()?;
        next.validate_custom_teams()?;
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
            fire_chance: 100,
            method: UniversalSilentMethod::PrimitiveClickRedirect,
            hold_mode: UniversalRedirectHoldMode::Manual,
            redirect_hold_ms: value.redirect_hold_ms,
        }
    }

    pub(crate) fn apply(&mut self, patch: UniversalSilentV2Patch) -> Result<(), String> {
        let mut next = self.clone();
        if let Some(value) = patch.binding {
            next.binding.apply(value)?;
        }
        if let Some(value) = patch.targeting {
            next.targeting.apply(value)?;
        }
        set(&mut next.fire_chance, patch.fire_chance);
        set(&mut next.method, patch.method);
        set(&mut next.hold_mode, patch.hold_mode);
        set(&mut next.redirect_hold_ms, patch.redirect_hold_ms);
        if next.redirect_hold_ms > 50 {
            return Err("Universal Silent redirect hold must be between 0 and 50 ms".to_string());
        }
        if next.fire_chance > 100 {
            return Err("Universal Silent fire chance must be between 0 and 100".to_string());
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
        set(&mut next.ignore_friends, patch.ignore_friends);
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
