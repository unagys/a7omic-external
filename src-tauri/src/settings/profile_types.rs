use super::*;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalModifierSettings {
    pub binding: BoundFeatureSettings,
    pub value: f32,
}

impl UniversalModifierSettings {
    fn with_value(value: f32) -> Self {
        Self {
            binding: BoundFeatureSettings::default(),
            value,
        }
    }
}

impl Default for UniversalModifierSettings {
    fn default() -> Self {
        Self::with_value(0.0)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalPlayerModsSettings {
    pub walkspeed: UniversalModifierSettings,
    pub jump_power: UniversalModifierSettings,
    pub infinite_jump: BoundFeatureSettings,
    pub anti_fling: BoundFeatureSettings,
    pub camera_fov: UniversalModifierSettings,
    pub noclip: BoundFeatureSettings,
    pub fly: UniversalModifierSettings,
    pub spinbot: UniversalModifierSettings,
}

impl Default for UniversalPlayerModsSettings {
    fn default() -> Self {
        Self {
            walkspeed: UniversalModifierSettings::with_value(32.0),
            jump_power: UniversalModifierSettings::with_value(50.0),
            infinite_jump: BoundFeatureSettings::default(),
            anti_fling: BoundFeatureSettings::default(),
            camera_fov: UniversalModifierSettings::with_value(70.0),
            noclip: BoundFeatureSettings::default(),
            fly: UniversalModifierSettings::with_value(50.0),
            spinbot: UniversalModifierSettings::with_value(1.0),
        }
    }
}

impl UniversalPlayerModsSettings {
    pub(crate) fn as_player_mods(&self) -> PlayerModsSettings {
        PlayerModsSettings {
            walkspeed_enabled: self.walkspeed.binding.enabled,
            walkspeed: self.walkspeed.value,
            walkspeed_floor: false,
            jump: if self.jump_power.binding.enabled {
                PlayerJump::Power(self.jump_power.value)
            } else {
                PlayerJump::Disabled
            },
            infinite_jump_enabled: self.infinite_jump.enabled,
            anti_fling_enabled: self.anti_fling.enabled,
            clear_stun: false,
            fall_guard_enabled: false,
            camera_fov_enabled: self.camera_fov.binding.enabled,
            camera_fov_degrees: self.camera_fov.value,
            noclip_enabled: self.noclip.enabled,
            fly_enabled: self.fly.binding.enabled,
            fly_speed: self.fly.value,
            spinbot_enabled: self.spinbot.binding.enabled,
            spinbot_speed: self.spinbot.value,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalWorldValueSettings {
    pub enabled: bool,
    pub value: f32,
}

impl Default for UniversalWorldValueSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            value: 0.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalWorldColorSettings {
    pub enabled: bool,
    pub color: String,
}

impl Default for UniversalWorldColorSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            color: "#808080".to_string(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalFogSettings {
    pub enabled: bool,
    pub start: f32,
    pub end: f32,
    pub color: String,
}

impl Default for UniversalFogSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            start: 0.0,
            end: 1_000.0,
            color: "#C0C0C0".to_string(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalWorldSettings {
    pub time: UniversalWorldValueSettings,
    pub brightness: UniversalWorldValueSettings,
    pub ambient: UniversalWorldColorSettings,
    pub fog: UniversalFogSettings,
    pub exposure: UniversalWorldValueSettings,
}

impl Default for UniversalWorldSettings {
    fn default() -> Self {
        Self {
            time: UniversalWorldValueSettings {
                value: 12.0,
                ..Default::default()
            },
            brightness: UniversalWorldValueSettings {
                value: 2.0,
                ..Default::default()
            },
            ambient: UniversalWorldColorSettings::default(),
            fog: UniversalFogSettings::default(),
            exposure: UniversalWorldValueSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalCrosshairSettings {
    pub enabled: bool,
    pub color: String,
    pub dot: bool,
    pub size: f32,
    pub gap: f32,
    pub lines: bool,
    pub opacity: f32,
    pub outline: bool,
    pub outline_color: String,
    pub rotation: f32,
    pub target_color: String,
    pub target_color_enabled: bool,
    pub thickness: f32,
}

impl Default for UniversalCrosshairSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            color: "#FFFFFF".to_string(),
            dot: false,
            size: 4.0,
            gap: 0.0,
            lines: true,
            opacity: 1.0,
            outline: false,
            outline_color: "#000000".to_string(),
            rotation: 0.0,
            target_color: "#FF4D5A".to_string(),
            target_color_enabled: false,
            thickness: 1.0,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalUtilitiesSettings {
    pub crosshair: UniversalCrosshairSettings,
    pub target_hud_enabled: bool,
    pub anti_afk: UniversalAntiAfkSettings,
    pub auto_clicker: UniversalAutoClickerSettings,
    pub freecam: UniversalFreecamSettings,
    pub waypoints: Vec<UniversalWaypointSettings>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct UniversalWaypointSettings {
    pub id: String,
    pub name: String,
    pub place_id: u64,
    pub position: crate::shared::shared_math::Vec3,
    pub created_at_ms: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct UniversalCustomTeamMemberSettings {
    pub user_id: Option<u64>,
    pub name: String,
    pub bot: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct UniversalCustomTeamSettings {
    pub id: String,
    pub name: String,
    pub allied: bool,
    pub members: Vec<UniversalCustomTeamMemberSettings>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalFreecamSettings {
    pub binding: BoundFeatureSettings,
    pub speed: f32,
    pub sensitivity: f32,
}

impl Default for UniversalFreecamSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings::default(),
            speed: 30.0,
            sensitivity: 0.2,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalAntiAfkSettings {
    pub binding: BoundFeatureSettings,
    pub idle_seconds: u32,
    pub key: u16,
}

impl Default for UniversalAntiAfkSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings::default(),
            idle_seconds: 600,
            key: 0x20,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalAutoClickerSettings {
    pub binding: BoundFeatureSettings,
    pub clicks_per_second: u16,
}

impl Default for UniversalAutoClickerSettings {
    fn default() -> Self {
        Self {
            binding: BoundFeatureSettings::default(),
            clicks_per_second: 10,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalFastFlagSettings {
    pub continuously_set_fastflags: bool,
    pub custom_values: serde_json::Map<String, serde_json::Value>,
    pub fps_boost: bool,
    pub gray_sky: bool,
    pub force_region: bool,
    pub lag_ball: bool,
    pub disable_shadows: bool,
    pub disable_shadows_value: i32,
    pub ping_boost: bool,
    pub low_quality: bool,
    pub low_quality_value: i32,
    pub display_roblox_fps: bool,
    pub excluded_flags: Vec<String>,
    pub fps_ping_boost_streamable: bool,
}

impl Default for UniversalFastFlagSettings {
    fn default() -> Self {
        Self {
            continuously_set_fastflags: true,
            custom_values: serde_json::Map::new(),
            fps_boost: false,
            gray_sky: false,
            force_region: false,
            lag_ball: false,
            disable_shadows: false,
            disable_shadows_value: 1,
            ping_boost: false,
            low_quality: false,
            low_quality_value: 44,
            display_roblox_fps: false,
            excluded_flags: Vec::new(),
            fps_ping_boost_streamable: false,
        }
    }
}

impl UniversalFastFlagSettings {
    pub fn as_fastflags(&self) -> FastFlagSettings {
        FastFlagSettings {
            continuously_set_fastflags: self.continuously_set_fastflags,
            custom_values: self.custom_values.clone(),
            fps_boost: self.fps_boost,
            gray_sky: self.gray_sky,
            force_region: self.force_region,
            lag_ball: self.lag_ball,
            disable_shadows: self.disable_shadows,
            disable_shadows_value: self.disable_shadows_value,
            hide_gui: false,
            ping_boost: self.ping_boost,
            low_quality: self.low_quality,
            low_quality_value: self.low_quality_value,
            display_roblox_fps: self.display_roblox_fps,
            excluded_flags: self.excluded_flags.clone(),
            fps_ping_boost_streamable: self.fps_ping_boost_streamable,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct UniversalSettings {
    pub combat_v2: UniversalCombatSettingsV2,
    pub aimbot: UniversalAimbotSettings,
    pub silent_aim: UniversalSilentAimSettings,
    pub triggerbot: UniversalTriggerbotSettings,
    pub esp: UniversalEspSettings,
    pub radar: ViolenceDistrictRadarSettings,
    pub player_mods: UniversalPlayerModsSettings,
    pub world: UniversalWorldSettings,
    pub utilities: UniversalUtilitiesSettings,
    pub custom_teams: Vec<UniversalCustomTeamSettings>,
    pub fastflags: UniversalFastFlagSettings,
}
