use super::*;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AppSettings {
    pub application: ApplicationSettings,
    pub blade_ball: BladeBallSettings,
    pub universal: UniversalSettings,
    pub violence_district: ViolenceDistrictSettings,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BoundFeaturePatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PlayerModsPatch {
    pub walkspeed_enabled: Option<bool>,
    pub walkspeed: Option<f32>,
    pub jump_power_enabled: Option<bool>,
    pub jump_power: Option<f32>,
    pub camera_fov_enabled: Option<bool>,
    pub camera_fov_degrees: Option<f32>,
    pub noclip_enabled: Option<bool>,
    pub fly_enabled: Option<bool>,
    pub fly_speed: Option<f32>,
    pub spinbot_enabled: Option<bool>,
    pub spinbot_speed: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SettingsPatch {
    pub application: Option<ApplicationPatch>,
    pub blade_ball: Option<BladeBallPatch>,
    pub universal: Option<UniversalPatch>,
    pub violence_district: Option<ViolenceDistrictPatch>,
}
