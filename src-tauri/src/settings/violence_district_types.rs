use super::*;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictBoxMode {
    #[default]
    Full,
    Corner,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictVisualSettings {
    pub esp: bool,
    pub survivor_esp: bool,
    pub killer_esp: bool,
    pub box_enabled: bool,
    pub box_mode: ViolenceDistrictBoxMode,
    pub name: bool,
    pub player_distance: bool,
    pub health_bar: bool,
    pub skeleton: bool,
    pub skeleton_thickness: f32,
    pub tracer: bool,
    pub role: bool,
    pub downed_indicator: bool,
    pub player_max_distance: f32,
    pub survivor_color: String,
    pub downed_survivor_color: String,
    pub killer_color: String,
    pub box_thickness: f32,
    pub tracer_thickness: f32,
    pub text_size: f32,
    pub text_outline: bool,
    pub esp_opacity: f32,
    pub generators: bool,
    pub pallets: bool,
    pub windows: bool,
    pub exit_gates: bool,
    pub hooks: bool,
    pub hatch: bool,
    pub world_distance: bool,
    pub generator_progress: bool,
    pub generator_color: String,
    pub pallet_color: String,
    pub window_color: String,
    pub exit_gate_color: String,
    pub hook_color: String,
    pub hatch_color: String,
    pub full_bright: bool,
    pub no_fog: bool,
    pub no_blur: bool,
}

impl Default for ViolenceDistrictVisualSettings {
    fn default() -> Self {
        Self {
            esp: false,
            survivor_esp: false,
            killer_esp: false,
            box_enabled: false,
            box_mode: ViolenceDistrictBoxMode::Full,
            name: false,
            player_distance: false,
            health_bar: false,
            skeleton: false,
            skeleton_thickness: 1.5,
            tracer: false,
            role: false,
            downed_indicator: false,
            player_max_distance: 1_000.0,
            survivor_color: "#57C786".to_string(),
            downed_survivor_color: "#E5AC55".to_string(),
            killer_color: "#E66B61".to_string(),
            box_thickness: 1.5,
            tracer_thickness: 1.5,
            text_size: 14.0,
            text_outline: true,
            esp_opacity: 100.0,
            generators: false,
            pallets: false,
            windows: false,
            exit_gates: false,
            hooks: false,
            hatch: false,
            world_distance: false,
            generator_progress: false,
            generator_color: "#E5AC55".to_string(),
            pallet_color: "#35D7B3".to_string(),
            window_color: "#F2F2F2".to_string(),
            exit_gate_color: "#478AF7".to_string(),
            hook_color: "#E66B61".to_string(),
            hatch_color: "#A77BFF".to_string(),
            full_bright: false,
            no_fog: false,
            no_blur: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictAlertSettings {
    pub generator_completed: bool,
    pub survivor_downed: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictJumpMode {
    #[default]
    Disabled,
    Power,
    Height,
}

fn deserialize_jump_power<'de, D>(deserializer: D) -> Result<f32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum JumpPowerValue {
        Value(f32),
        Legacy(bool),
    }

    Ok(match JumpPowerValue::deserialize(deserializer)? {
        JumpPowerValue::Value(value) => value,
        JumpPowerValue::Legacy(_) => 50.0,
    })
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictPlayerSettings {
    pub auto_sprint: bool,
    pub walk_speed: bool,
    pub speed: f32,
    pub jump_mode: ViolenceDistrictJumpMode,
    #[serde(deserialize_with = "deserialize_jump_power")]
    pub jump_power: f32,
    pub jump_height: f32,
    pub no_slow: bool,
    pub no_stun: bool,
    pub no_fall_damage: bool,
    pub auto_wiggle: bool,
    pub fov: f32,
    pub no_camera_shake: bool,
    pub third_person: bool,
}

impl Default for ViolenceDistrictPlayerSettings {
    fn default() -> Self {
        Self {
            auto_sprint: false,
            walk_speed: false,
            speed: 32.0,
            jump_mode: ViolenceDistrictJumpMode::Disabled,
            jump_power: 50.0,
            jump_height: 7.2,
            no_slow: false,
            no_stun: false,
            no_fall_damage: false,
            auto_wiggle: false,
            fov: 70.0,
            no_camera_shake: false,
            third_person: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictWorldSettings {
    pub auto_generator: bool,
    pub auto_skill_check: bool,
    pub skill_check_delay_ms: u16,
    pub perfect_skill_check: bool,
    pub generator_range: f32,
    pub auto_self_heal: bool,
    pub auto_heal_teammates: bool,
    pub heal_range: f32,
    pub auto_heal_skill_check: bool,
    pub auto_unhook: bool,
    pub auto_self_unhook: bool,
    pub unhook_range: f32,
    pub auto_pallet: bool,
    pub pallet_range: f32,
    pub auto_vault: bool,
    pub vault_range: f32,
    pub auto_open_exit_gate: bool,
    pub exit_gate_range: f32,
}

impl Default for ViolenceDistrictWorldSettings {
    fn default() -> Self {
        Self {
            auto_generator: false,
            auto_skill_check: false,
            skill_check_delay_ms: 40,
            perfect_skill_check: false,
            generator_range: 12.0,
            auto_self_heal: false,
            auto_heal_teammates: false,
            heal_range: 10.0,
            auto_heal_skill_check: false,
            auto_unhook: false,
            auto_self_unhook: false,
            unhook_range: 10.0,
            auto_pallet: false,
            pallet_range: 10.0,
            auto_vault: false,
            vault_range: 8.0,
            auto_open_exit_gate: false,
            exit_gate_range: 15.0,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictSettings {
    pub alerts: ViolenceDistrictAlertSettings,
    pub player: ViolenceDistrictPlayerSettings,
    pub visuals: ViolenceDistrictVisualSettings,
    pub world: ViolenceDistrictWorldSettings,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictAlertPatch {
    pub generator_completed: Option<bool>,
    pub survivor_downed: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViolenceDistrictVisualPatch {
    pub esp: Option<bool>,
    pub survivor_esp: Option<bool>,
    pub killer_esp: Option<bool>,
    pub box_enabled: Option<bool>,
    pub box_mode: Option<ViolenceDistrictBoxMode>,
    pub name: Option<bool>,
    pub player_distance: Option<bool>,
    pub health_bar: Option<bool>,
    pub skeleton: Option<bool>,
    pub skeleton_thickness: Option<f32>,
    pub tracer: Option<bool>,
    pub role: Option<bool>,
    pub downed_indicator: Option<bool>,
    pub player_max_distance: Option<f32>,
    pub survivor_color: Option<String>,
    pub downed_survivor_color: Option<String>,
    pub killer_color: Option<String>,
    pub box_thickness: Option<f32>,
    pub tracer_thickness: Option<f32>,
    pub text_size: Option<f32>,
    pub text_outline: Option<bool>,
    pub esp_opacity: Option<f32>,
    pub generators: Option<bool>,
    pub pallets: Option<bool>,
    pub windows: Option<bool>,
    pub exit_gates: Option<bool>,
    pub hooks: Option<bool>,
    pub hatch: Option<bool>,
    pub world_distance: Option<bool>,
    pub generator_progress: Option<bool>,
    pub generator_color: Option<String>,
    pub pallet_color: Option<String>,
    pub window_color: Option<String>,
    pub exit_gate_color: Option<String>,
    pub hook_color: Option<String>,
    pub hatch_color: Option<String>,
    pub full_bright: Option<bool>,
    pub no_fog: Option<bool>,
    pub no_blur: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictPlayerPatch {
    pub auto_sprint: Option<bool>,
    pub walk_speed: Option<bool>,
    pub speed: Option<f32>,
    pub jump_mode: Option<ViolenceDistrictJumpMode>,
    pub jump_power: Option<f32>,
    pub jump_height: Option<f32>,
    pub no_slow: Option<bool>,
    pub no_stun: Option<bool>,
    pub no_fall_damage: Option<bool>,
    pub auto_wiggle: Option<bool>,
    pub fov: Option<f32>,
    pub no_camera_shake: Option<bool>,
    pub third_person: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct ViolenceDistrictWorldPatch {
    pub auto_generator: Option<bool>,
    pub auto_skill_check: Option<bool>,
    pub skill_check_delay_ms: Option<u16>,
    pub perfect_skill_check: Option<bool>,
    pub generator_range: Option<f32>,
    pub auto_self_heal: Option<bool>,
    pub auto_heal_teammates: Option<bool>,
    pub heal_range: Option<f32>,
    pub auto_heal_skill_check: Option<bool>,
    pub auto_unhook: Option<bool>,
    pub auto_self_unhook: Option<bool>,
    pub unhook_range: Option<f32>,
    pub auto_pallet: Option<bool>,
    pub pallet_range: Option<f32>,
    pub auto_vault: Option<bool>,
    pub vault_range: Option<f32>,
    pub auto_open_exit_gate: Option<bool>,
    pub exit_gate_range: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViolenceDistrictPatch {
    pub alerts: Option<ViolenceDistrictAlertPatch>,
    pub player: Option<ViolenceDistrictPlayerPatch>,
    pub visuals: Option<ViolenceDistrictVisualPatch>,
    pub world: Option<ViolenceDistrictWorldPatch>,
}
