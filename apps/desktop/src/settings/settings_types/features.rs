use super::*;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum PlayerJump {
    Disabled,
    Power(f32),
    Height(f32),
}

impl Default for PlayerJump {
    fn default() -> Self {

        Self::Disabled

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PlayerModsSettings {
    pub walkspeed_enabled: bool,
    pub walkspeed: f32,
    pub walkspeed_floor: bool,
    pub jump: PlayerJump,
    pub infinite_jump_enabled: bool,
    pub anti_fling_enabled: bool,
    pub clear_stun: bool,
    pub fall_guard_enabled: bool,
    pub camera_fov_enabled: bool,
    pub camera_fov_degrees: f32,
    pub noclip_enabled: bool,
    pub fly_enabled: bool,
    pub fly_speed: f32,
    pub float_enabled: bool,
    pub float_height: f32,
    pub spinbot_enabled: bool,
    pub spinbot_speed: f32,
}

impl Default for PlayerModsSettings {
    fn default() -> Self {

        Self {
            walkspeed_enabled: false,
            walkspeed: 32.0,
            walkspeed_floor: false,

            jump: PlayerJump::Disabled,
            infinite_jump_enabled: false,
            anti_fling_enabled: false,
            clear_stun: false,
            fall_guard_enabled: false,

            camera_fov_enabled: false,
            camera_fov_degrees: 70.0,
            noclip_enabled: false,

            fly_enabled: false,
            fly_speed: 50.0,
            float_enabled: false,
            float_height: 0.0,

            spinbot_enabled: false,
            spinbot_speed: 1.0,
        }

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct FastFlagSettings {
    pub continuously_set_fastflags: bool,
    pub custom_values: serde_json::Map<String, serde_json::Value>,
    pub fps_boost: bool,
    pub gray_sky: bool,
    pub lag_ball: bool,
    pub disable_shadows: bool,
    pub disable_shadows_value: i32,
    pub hide_gui: bool,
    pub ping_boost: bool,
    pub low_quality: bool,
    pub low_quality_value: i32,
    pub display_roblox_fps: bool,
    pub excluded_flags: Vec<String>,
    pub fps_ping_boost_streamable: bool,
}

impl Default for FastFlagSettings {
    fn default() -> Self {

        Self {
            continuously_set_fastflags: true,
            custom_values: serde_json::Map::new(),
            fps_boost: false,
            gray_sky: false,
            lag_ball: false,
            disable_shadows: false,
            disable_shadows_value: 1,
            hide_gui: false,
            ping_boost: false,
            low_quality: false,
            low_quality_value: 44,
            display_roblox_fps: false,
            excluded_flags: Vec::new(),
            fps_ping_boost_streamable: false,
        }

    }
}
