use super::*;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalScoreWeights {
    pub fov: f32,
    pub distance: f32,
    pub health: f32,
}

impl Default for UniversalScoreWeights {
    fn default() -> Self {
        Self {
            fov: 0.65,
            distance: 0.25,
            health: 0.10,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalFovSettings {
    pub gate_enabled: bool,
    pub circle_visible: bool,
    pub unit: UniversalFovUnit,
    pub radius: f32,
    pub anchor: UniversalFovAnchor,
    pub filled: bool,
    pub color: String,
    pub glow: bool,
    pub glow_color: String,
    pub glow_thickness: f32,
    pub break_scale: f32,
}

impl Default for UniversalFovSettings {
    fn default() -> Self {
        Self {
            gate_enabled: true,
            circle_visible: true,
            unit: UniversalFovUnit::Pixels,
            radius: 150.0,
            anchor: UniversalFovAnchor::Auto,
            filled: false,
            color: "#FFFFFF".to_string(),
            glow: false,
            glow_color: "#4E8CFF".to_string(),
            glow_thickness: 2.0,
            break_scale: 1.25,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalProjectileSettings {
    pub available: bool,
    pub launch_speed: f32,
    pub gravity: f32,
    pub launch_delay_ms: f32,
    pub radius: f32,
    pub max_flight_ms: f32,
}

impl Default for UniversalProjectileSettings {
    fn default() -> Self {
        Self {
            available: false,
            launch_speed: 0.0,
            gravity: 196.2,
            launch_delay_ms: 0.0,
            radius: 0.0,
            max_flight_ms: 2_000.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalPredictionSettings {
    pub enabled: bool,
    pub motion_model: UniversalMotionModel,
    pub lead_mode: UniversalLeadMode,
    pub manual_horizontal_ms: f32,
    pub manual_vertical_ms: f32,
    pub network_model: UniversalNetworkModel,
    pub network_ratio: f32,
    pub user_bias_ms: f32,
    pub max_effective_ms: f32,
    pub projectile: UniversalProjectileSettings,
    pub debug_point: bool,
    pub debug_point_color: String,
}

impl Default for UniversalPredictionSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            motion_model: UniversalMotionModel::ConstantVelocity,
            lead_mode: UniversalLeadMode::AutoLatency,
            manual_horizontal_ms: 0.0,
            manual_vertical_ms: 0.0,
            network_model: UniversalNetworkModel::Unknown,
            network_ratio: 0.0,
            user_bias_ms: 0.0,
            max_effective_ms: 250.0,
            projectile: UniversalProjectileSettings::default(),
            debug_point: false,
            debug_point_color: "#FFFFFF".to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalMotionSettings {
    pub source: UniversalMotionSource,
    pub history_samples: u8,
    pub history_window_ms: u16,
    pub recent_half_life_ms: f32,
    pub residual_threshold_studs: f32,
    pub teleport_distance_studs: f32,
    pub teleport_speed_studs_per_second: f32,
    pub raw_fallback_confidence: f32,
    pub history_confidence: f32,
    pub acceleration_confidence: f32,
}

impl Default for UniversalMotionSettings {
    fn default() -> Self {
        Self {
            source: UniversalMotionSource::AutoResolver,
            history_samples: 24,
            history_window_ms: 250,
            recent_half_life_ms: 80.0,
            residual_threshold_studs: 1.5,
            teleport_distance_studs: 12.0,
            teleport_speed_studs_per_second: 300.0,
            raw_fallback_confidence: 0.50,
            history_confidence: 0.70,
            acceleration_confidence: 0.85,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalTargetingSettings {
    pub priority: UniversalTargetPriority,
    pub weights: UniversalScoreWeights,
    pub hit_part_mode: UniversalHitPartMode,
    pub fixed_part: UniversalAimPart,
    pub air_part_enabled: bool,
    pub air_part: UniversalAimPart,
    pub team_check: bool,
    pub wallcheck: bool,
    pub health_check: bool,
    pub forcefield_check: bool,
    pub render_bots: bool,
    pub range: f32,
    pub sticky: bool,
    pub dont_reacquire: bool,
    pub switch_margin: f32,
    pub switch_dwell_ms: u16,
    pub break_dwell_ms: u16,
    pub occlusion_break_ms: u16,
    pub fov: UniversalFovSettings,
    pub prediction: UniversalPredictionSettings,
    pub motion: UniversalMotionSettings,
}

impl Default for UniversalTargetingSettings {
    fn default() -> Self {
        Self {
            priority: UniversalTargetPriority::ClosestToCrosshair,
            weights: UniversalScoreWeights::default(),
            hit_part_mode: UniversalHitPartMode::Fixed,
            fixed_part: UniversalAimPart::Head,
            air_part_enabled: true,
            air_part: UniversalAimPart::UpperTorso,
            team_check: true,
            wallcheck: false,
            health_check: true,
            forcefield_check: false,
            render_bots: true,
            range: 1_000.0,
            sticky: true,
            dont_reacquire: false,
            switch_margin: 0.12,
            switch_dwell_ms: 75,
            break_dwell_ms: 100,
            occlusion_break_ms: 50,
            fov: UniversalFovSettings::default(),
            prediction: UniversalPredictionSettings::default(),
            motion: UniversalMotionSettings::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalSmoothingSettings {
    pub method: UniversalSmoothingMethod,
    pub response_x_ms: f32,
    pub response_y_ms: f32,
    pub max_angular_rate_degrees_per_second: f32,
    pub max_angular_acceleration_degrees_per_second_squared: f32,
}

impl Default for UniversalSmoothingSettings {
    fn default() -> Self {
        Self {
            method: UniversalSmoothingMethod::Exponential,
            response_x_ms: 90.0,
            response_y_ms: 110.0,
            max_angular_rate_degrees_per_second: 720.0,
            max_angular_acceleration_degrees_per_second_squared: 6_000.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalOutputSettings {
    pub mode: UniversalCombatOutputMode,
    pub smoothing: UniversalSmoothingSettings,
    pub sensitivity: f32,
    pub shake_enabled: bool,
    pub shake_speed: f32,
    pub shake_x: f32,
    pub shake_y: f32,
}

impl Default for UniversalOutputSettings {
    fn default() -> Self {
        Self {
            mode: UniversalCombatOutputMode::MouseRelative,
            smoothing: UniversalSmoothingSettings::default(),
            sensitivity: 1.0,
            shake_enabled: false,
            shake_speed: 8.0,
            shake_x: 0.0,
            shake_y: 0.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalAimbotSettingsV2 {
    pub binding: BoundFeatureSettings,
    pub targeting: UniversalTargetingSettings,
    pub output: UniversalOutputSettings,
}

impl Default for UniversalAimbotSettingsV2 {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings {
                enabled: false,
                keybind: 2,
                mode: FeatureMode::Hold,
                notify: false,
            },
            targeting: UniversalTargetingSettings::default(),
            output: UniversalOutputSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalTriggerSettings {
    pub binding: BoundFeatureSettings,
    pub targeting: UniversalTargetingSettings,
    pub hit_test: UniversalTriggerHitTest,
    pub precision: UniversalTriggerPrecision,
    pub delay_mode: UniversalTriggerDelayMode,
    pub delay_min_ms: u16,
    pub delay_max_ms: u16,
    pub release_ms: u16,
    pub cooldown_ms: u16,
    pub world_scale: f32,
    pub screen_padding_px: f32,
    pub fire_chance: u8,
}

impl Default for UniversalTriggerSettings {
    fn default() -> Self {
        let mut targeting = UniversalTargetingSettings::default();
        targeting.fov.radius = 120.0;
        targeting.forcefield_check = true;
        targeting.sticky = false;

        Self {
            binding: BoundFeatureSettings {
                enabled: false,
                keybind: 0,
                mode: FeatureMode::Hold,
                notify: false,
            },
            targeting,
            hit_test: UniversalTriggerHitTest::SelectedPart,
            precision: UniversalTriggerPrecision::AllowApproximate,
            delay_mode: UniversalTriggerDelayMode::Fixed,
            delay_min_ms: 0,
            delay_max_ms: 0,
            release_ms: 0,
            cooldown_ms: 0,
            world_scale: 1.0,
            screen_padding_px: 0.0,
            fire_chance: 100,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalSilentSettings {
    pub binding: BoundFeatureSettings,
    pub targeting: UniversalTargetingSettings,
    pub method: UniversalSilentMethod,
    pub hold_mode: UniversalRedirectHoldMode,
    pub redirect_hold_ms: u16,
}

impl Default for UniversalSilentSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings {
                enabled: false,
                keybind: 69,
                mode: FeatureMode::Hold,
                notify: false,
            },
            targeting: UniversalTargetingSettings::default(),
            method: UniversalSilentMethod::PrimitiveClickRedirect,
            hold_mode: UniversalRedirectHoldMode::Auto,
            redirect_hold_ms: 16,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalCombatSettingsV2 {
    pub schema_version: u16,
    pub runtime_mode: UniversalCombatRuntimeMode,
    pub aimbot: UniversalAimbotSettingsV2,
    pub trigger: UniversalTriggerSettings,
    pub silent: UniversalSilentSettings,
    pub migration_notice: Option<UniversalMigrationNotice>,
}

impl Default for UniversalCombatSettingsV2 {
    fn default() -> Self {
        Self {
            schema_version: 2,
            runtime_mode: UniversalCombatRuntimeMode::Shadow,
            aimbot: UniversalAimbotSettingsV2::default(),
            trigger: UniversalTriggerSettings::default(),
            silent: UniversalSilentSettings::default(),
            migration_notice: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalAimbotSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
    pub output_mode: UniversalOutputMode,
    pub aim_logic: UniversalAimLogic,
    pub sticky_aim: bool,
    pub dont_reacquire: bool,
    pub team_check: bool,
    pub wallcheck: bool,
    pub health_check: bool,
    pub render_bots: bool,
    pub fov: f32,
    pub range: f32,
    pub smoothing_enabled: bool,
    pub smoothness: f32,
    pub smoothness_y: f32,
    pub sensitivity: f32,
    pub resolver: bool,
    pub target_bone: UniversalAimPart,
    pub airpart_enabled: bool,
    pub air_target_bone: UniversalAimPart,
    pub prediction_enabled: bool,
    pub prediction_keybind: u16,
    pub prediction_mode: FeatureMode,
    pub prediction_notify: bool,
    pub prediction_type: UniversalPredictionType,
    pub prediction_math_mode: UniversalPredictionMathMode,
    pub prediction_time_x: f32,
    pub prediction_time_y: f32,
    pub prediction_only_fov: bool,
    pub prediction_point: bool,
    pub prediction_point_color: String,
    pub dampen_fall: bool,
    pub dampen_fall_multiplier: f32,
    pub fall_multiplier_enabled: bool,
    pub fall_multiplier_value: f32,
    pub invert_fall: bool,
    pub invert_fall_multiplier: f32,
    pub shake_enabled: bool,
    pub shake_keybind: u16,
    pub shake_mode: FeatureMode,
    pub shake_notify: bool,
    pub shake_speed: f32,
    pub shake_smoothness: f32,
    pub shake_x: f32,
    pub shake_y: f32,
    pub show_fov_circle: bool,
    pub fov_filled: bool,
    pub fov_color: String,
    pub fov_glow: bool,
    pub fov_glow_color: String,
    pub fov_glow_thickness: f32,
}

impl Default for UniversalAimbotSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            keybind: 2,
            mode: FeatureMode::Hold,
            notify: false,
            output_mode: UniversalOutputMode::Mouse,
            aim_logic: UniversalAimLogic::ClosestToFov,
            sticky_aim: true,
            dont_reacquire: false,
            team_check: true,
            wallcheck: false,
            health_check: true,
            render_bots: true,
            fov: 150.0,
            range: 1_000.0,
            smoothing_enabled: true,
            smoothness: 0.8,
            smoothness_y: 0.8,
            sensitivity: 1.0,
            resolver: false,
            target_bone: UniversalAimPart::Head,
            airpart_enabled: true,
            air_target_bone: UniversalAimPart::UpperTorso,
            prediction_enabled: false,
            prediction_keybind: 0,
            prediction_mode: FeatureMode::Hold,
            prediction_notify: false,
            prediction_type: UniversalPredictionType::Linear,
            prediction_math_mode: UniversalPredictionMathMode::Multiply,
            prediction_time_x: 0.0,
            prediction_time_y: 0.0,
            prediction_only_fov: true,
            prediction_point: false,
            prediction_point_color: "#FFFFFF".to_string(),
            dampen_fall: false,
            dampen_fall_multiplier: 0.5,
            fall_multiplier_enabled: false,
            fall_multiplier_value: 1.0,
            invert_fall: false,
            invert_fall_multiplier: 1.0,
            shake_enabled: false,
            shake_keybind: 0,
            shake_mode: FeatureMode::Hold,
            shake_notify: false,
            shake_speed: 8.0,
            shake_smoothness: 1.0,
            shake_x: 0.0,
            shake_y: 0.0,
            show_fov_circle: true,
            fov_filled: false,
            fov_color: "#FFFFFF".to_string(),
            fov_glow: false,
            fov_glow_color: "#4E8CFF".to_string(),
            fov_glow_thickness: 2.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalSilentAimSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
    pub team_check: bool,
    pub wallcheck: bool,
    pub health_check: bool,
    pub sticky_aim: bool,
    pub render_bots: bool,
    pub range: f32,
    pub target_bone: UniversalAimPart,
    pub resolver: bool,
    pub prediction_enabled: bool,
    pub prediction_type: UniversalPredictionType,
    pub prediction_math_mode: UniversalPredictionMathMode,
    pub prediction_time_x: f32,
    pub prediction_time_y: f32,
    pub show_fov_circle: bool,
    pub fov: f32,
    pub fov_filled: bool,
    pub fov_color: String,
    pub fov_glow: bool,
    pub fov_glow_color: String,
    pub redirect_hold_ms: u16,
}

impl Default for UniversalSilentAimSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            keybind: 69,
            mode: FeatureMode::Hold,
            notify: false,
            team_check: true,
            wallcheck: false,
            health_check: true,
            sticky_aim: true,
            render_bots: true,
            range: 1_000.0,
            target_bone: UniversalAimPart::Head,
            resolver: false,
            prediction_enabled: false,
            prediction_type: UniversalPredictionType::Linear,
            prediction_math_mode: UniversalPredictionMathMode::Divide,
            prediction_time_x: 0.0,
            prediction_time_y: 0.0,
            show_fov_circle: true,
            fov: 150.0,
            fov_filled: false,
            fov_color: "#FFFFFF".to_string(),
            fov_glow: false,
            fov_glow_color: "#4E8CFF".to_string(),
            redirect_hold_ms: 16,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalTriggerbotSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
    pub delay_ms: u16,
    pub release_ms: u16,
    pub hitbox_multiplier: f32,
    pub fov: f32,
    pub fov_check: bool,
    pub threshold: f32,
    pub hitchance: u8,
    pub team_check: bool,
    pub wallcheck: bool,
    pub forcefield_check: bool,
    pub render_bots: bool,
    pub target_bone: UniversalAimPart,
    pub prediction_enabled: bool,
    pub prediction_keybind: u16,
    pub prediction_mode: FeatureMode,
    pub prediction_notify: bool,
    pub prediction_type: UniversalPredictionType,
    pub prediction_math_mode: UniversalPredictionMathMode,
    pub prediction_time_x: f32,
    pub prediction_time_y: f32,
    pub prediction_only_fov: bool,
    pub prediction_point: bool,
    pub prediction_point_color: String,
}

impl Default for UniversalTriggerbotSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            keybind: 0,
            mode: FeatureMode::Hold,
            notify: false,
            delay_ms: 0,
            release_ms: 0,
            hitbox_multiplier: 1.0,
            fov: 120.0,
            fov_check: true,
            threshold: 12.0,
            hitchance: 100,
            team_check: true,
            wallcheck: false,
            forcefield_check: true,
            render_bots: true,
            target_bone: UniversalAimPart::Head,
            prediction_enabled: false,
            prediction_keybind: 0,
            prediction_mode: FeatureMode::Hold,
            prediction_notify: false,
            prediction_type: UniversalPredictionType::Linear,
            prediction_math_mode: UniversalPredictionMathMode::Multiply,
            prediction_time_x: 0.0,
            prediction_time_y: 0.0,
            prediction_only_fov: true,
            prediction_point: false,
            prediction_point_color: "#FFFFFF".to_string(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalEspSettings {
    pub enabled: bool,
    pub team_check: bool,
    pub wallcheck: bool,
    pub render_bots: bool,
    pub max_distance: f32,
    pub visible_color: String,
    pub text_color: String,
    pub not_visible_color: String,
    pub box_enabled: bool,
    pub name: bool,
    pub display_name: bool,
    pub health_bar: bool,
    pub health_bar_color: String,
    pub health_text: bool,
    pub distance: bool,
    pub weapons: bool,
    pub skeleton: bool,
    pub tracers: bool,
    pub indicator: bool,
}

impl Default for UniversalEspSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            team_check: true,
            wallcheck: false,
            render_bots: true,
            max_distance: 1_000.0,
            visible_color: "#FFFFFF".to_string(),
            text_color: "#FFFFFF".to_string(),
            not_visible_color: "#FF4D5A".to_string(),
            box_enabled: true,
            name: true,
            display_name: false,
            health_bar: true,
            health_bar_color: "#38D477".to_string(),
            health_text: false,
            distance: true,
            weapons: false,
            skeleton: false,
            tracers: false,
            indicator: false,
        }
    }
}
