use super::*;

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
