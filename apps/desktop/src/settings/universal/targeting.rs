use super::*;

impl UniversalTargetingSettings {
    pub(super) fn from_legacy_aimbot(value: &UniversalAimbotSettings) -> Self {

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

    pub(super) fn apply(&mut self, patch: UniversalTargetingPatch) -> Result<(), String> {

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
        validate_float("Universal targeting switch margin", next.switch_margin, 0.0, 1.0)?;
        if next.switch_dwell_ms > 1_000 || next.break_dwell_ms > 1_000 || next.occlusion_break_ms > 1_000 {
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
