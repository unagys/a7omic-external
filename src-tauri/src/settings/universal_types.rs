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
    pub thickness: f32,
    pub opacity: f32,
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
            thickness: 1.0,
            opacity: 1.0,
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
    pub ignore_friends: bool,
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
            ignore_friends: false,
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
    pub fire_chance: u8,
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
            fire_chance: 100,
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
