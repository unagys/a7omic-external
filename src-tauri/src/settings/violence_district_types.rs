use super::*;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictBoxMode {
    #[default]
    Full,
    Corner,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictEspPreset {
    Minimal,
    Contextual,
    Focus,
    #[default]
    Detailed,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictVisualSettings {
    pub esp: bool,
    pub esp_preset: ViolenceDistrictEspPreset,
    pub survivor_esp: bool,
    pub survivor_avatar: bool,
    pub survivor_display_name: bool,
    pub killer_esp: bool,
    pub silent_target_esp: bool,
    pub silent_target_color: String,
    pub killer_avatar: bool,
    pub killer_display_name: bool,
    pub facing_direction: bool,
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
    pub equipped_item: bool,
    pub item_readiness: bool,
    pub player_max_distance: f32,
    pub distance_culling: f32,
    pub fade_by_distance: bool,
    pub character_wallcheck: bool,
    pub fade_during_interactions: bool,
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
            esp_preset: ViolenceDistrictEspPreset::Detailed,
            survivor_esp: true,
            survivor_avatar: true,
            survivor_display_name: true,
            killer_esp: true,
            silent_target_esp: true,
            silent_target_color: "#89CFFF".to_string(),
            killer_avatar: true,
            killer_display_name: true,
            facing_direction: true,
            box_enabled: false,
            box_mode: ViolenceDistrictBoxMode::Full,
            name: true,
            player_distance: true,
            health_bar: true,
            skeleton: false,
            skeleton_thickness: 1.5,
            tracer: false,
            role: false,
            downed_indicator: false,
            equipped_item: false,
            item_readiness: false,
            player_max_distance: 1_000.0,
            distance_culling: 1_500.0,
            fade_by_distance: false,
            character_wallcheck: false,
            fade_during_interactions: true,
            survivor_color: "#55E6EA".to_string(),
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
            generator_color: "#478AF7".to_string(),
            pallet_color: "#57C786".to_string(),
            window_color: "#35D4FF".to_string(),
            exit_gate_color: "#478AF7".to_string(),
            hook_color: "#9867E8".to_string(),
            hatch_color: "#A77BFF".to_string(),
            full_bright: false,
            no_fog: false,
            no_blur: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictAlertSettings {
    pub exit_gates_powered: bool,
    pub killer_nearby: bool,
    pub killer_nearby_range: f32,
    pub killer_nearby_rearm_range: f32,
    pub generator_completed: bool,
    pub survivor_downed: bool,
}

impl Default for ViolenceDistrictAlertSettings {
    fn default() -> Self {
        Self {
            exit_gates_powered: false,
            killer_nearby: false,
            killer_nearby_range: 50.0,
            killer_nearby_rearm_range: 60.0,
            generator_completed: false,
            survivor_downed: false,
        }
    }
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
    pub auto_crouch: bool,
    pub crouch_distance: f32,
    pub crouch_key: u16,
    pub auto_sprint: bool,
    pub sprint_key: u16,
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
    pub fov_override: bool,
    pub fov: f32,
    pub no_camera_shake: bool,
    pub third_person: bool,
}

impl Default for ViolenceDistrictPlayerSettings {
    fn default() -> Self {
        Self {
            auto_crouch: false,
            crouch_distance: 12.0,
            crouch_key: 0x43,
            auto_sprint: false,
            sprint_key: 0xA0,
            walk_speed: false,
            speed: 32.0,
            jump_mode: ViolenceDistrictJumpMode::Disabled,
            jump_power: 50.0,
            jump_height: 7.2,
            no_slow: false,
            no_stun: false,
            no_fall_damage: false,
            auto_wiggle: false,
            fov_override: false,
            fov: 70.0,
            no_camera_shake: false,
            third_person: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictParryMode {
    Legit,
    #[default]
    Normal,
    Aggressive,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictTargetMode {
    #[default]
    Nearest,
    ClosestToCrosshair,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictCombatSettings {
    pub flashlight_assist: bool,
    pub flashlight_key: u16,
    pub lunge_assist: bool,
    pub lunge_distance: f32,
    pub auto_carry: bool,
    pub auto_hook: bool,
    pub auto_kick: bool,
    pub auto_break: bool,
    pub auto_attack: bool,
    pub attack_range: f32,
    pub attack_range_indicator: bool,
    pub attack_interval_ms: u16,
    pub auto_parry: bool,
    pub parry_mode: ViolenceDistrictParryMode,
    pub parry_distance: f32,
    pub reaction_delay_ms: u16,
    pub require_facing: bool,
    pub prediction: bool,
    pub prediction_strength: f32,
    pub parry_cooldown_ms: u16,
    pub parry_key: u16,
    pub target_mode: ViolenceDistrictTargetMode,
    pub target_max_distance: f32,
    pub target_fov: f32,
    pub ignore_downed: bool,
    pub target_indicator: bool,
}

impl Default for ViolenceDistrictCombatSettings {
    fn default() -> Self {
        Self {
            flashlight_assist: false,
            flashlight_key: 0x02,
            lunge_assist: false,
            lunge_distance: 18.0,
            auto_carry: false,
            auto_hook: false,
            auto_kick: false,
            auto_break: false,
            auto_attack: false,
            attack_range: 12.0,
            attack_range_indicator: false,
            attack_interval_ms: 2_000,
            auto_parry: false,
            parry_mode: ViolenceDistrictParryMode::Normal,
            parry_distance: 18.0,
            reaction_delay_ms: 40,
            require_facing: true,
            prediction: true,
            prediction_strength: 65.0,
            parry_cooldown_ms: 650,
            parry_key: 0,
            target_mode: ViolenceDistrictTargetMode::Nearest,
            target_max_distance: 150.0,
            target_fov: 120.0,
            ignore_downed: true,
            target_indicator: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillCheckMode {
    Perfect,
    Legit,
    Randomize,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictWorldSettings {
    pub auto_generator: bool,
    pub auto_skill_check: bool,
    pub skill_check_delay_ms: u16,
    pub perfect_skill_check: bool,
    pub skill_check_mode: Option<SkillCheckMode>,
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
            skill_check_mode: None,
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

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictAimMode {
    #[default]
    Off,
    Assist,
    Aimbot,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictAimStyle {
    #[default]
    Legit,
    Blatant,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ViolenceDistrictAimActivation {
    #[default]
    WeaponAim,
    WeaponAimKeybind,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictAimSettings {
    pub mode: ViolenceDistrictAimMode,
    pub style: ViolenceDistrictAimStyle,
    pub activation: ViolenceDistrictAimActivation,
    pub keybind: u16,
    pub show_prediction: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictExternalSettings {
    pub round_status: bool,
    pub scp_esp: bool,
    pub ability_hazard_esp: bool,
    pub chase_assist: bool,
    pub cure_predictor: bool,
    pub hidden_assist: bool,
    pub hidden_key: u16,
    pub stalker_assist: bool,
    pub stalker_key: u16,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ViolenceDistrictSettings {
    pub mouse_free: BoundFeatureSettings,
    pub aim: ViolenceDistrictAimSettings,
    #[serde(default = "default_silent")]
    pub silent_aim: UniversalSilentSettings,
    pub bindings: ViolenceDistrictBindings,
    pub alerts: ViolenceDistrictAlertSettings,
    pub combat: ViolenceDistrictCombatSettings,
    pub external: ViolenceDistrictExternalSettings,
    pub player: ViolenceDistrictPlayerSettings,
    pub visuals: ViolenceDistrictVisualSettings,
    pub world: ViolenceDistrictWorldSettings,
}

impl Default for ViolenceDistrictSettings {
    fn default() -> Self {
        Self {
            mouse_free: Default::default(),
            aim: Default::default(),
            silent_aim: default_silent(),
            bindings: Default::default(),
            alerts: Default::default(),
            combat: Default::default(),
            external: Default::default(),
            player: Default::default(),
            visuals: Default::default(),
            world: Default::default(),
        }
    }
}

pub(crate) fn default_silent() -> UniversalSilentSettings {
    let mut settings = UniversalSilentSettings::default();
    settings.binding.keybind = 0;
    settings.binding.mode = FeatureMode::Toggle;
    settings.targeting.air_part_enabled = false;
    settings.targeting.render_bots = false;
    settings.targeting.fov.circle_visible = false;
    settings
}

#[path = "__vd_patches.rs"]
mod patches;
pub use patches::*;

#[cfg(test)]
mod external_settings_tests {
    use super::*;

    #[test]
    fn verified_external_features_are_default_off() {
        let value = ViolenceDistrictSettings::default().external;

        assert!(!value.chase_assist);
        assert!(!value.stalker_assist);
        assert!(!value.cure_predictor);
        assert!(!value.hidden_assist);
        assert!(!value.ability_hazard_esp);
        assert_eq!(value.stalker_key, 0);
        assert_eq!(value.hidden_key, 0);
    }

    #[test]
    fn old_configs_receive_safe_external_defaults() {
        let value: ViolenceDistrictSettings = serde_json::from_str("{}").expect("settings");

        assert_eq!(value.external, ViolenceDistrictExternalSettings::default());
    }

    #[test]
    fn external_patch_updates_only_the_requested_profile_fields() {
        let mut value = ViolenceDistrictSettings::default();
        let patch: ViolenceDistrictPatch = serde_json::from_value(serde_json::json!({
            "external": {
                "chase_assist": true,
                "hidden_assist": true,
                "hidden_key": 72
            }
        }))
        .expect("patch");

        value.apply(patch).expect("apply patch");

        assert!(value.external.chase_assist);
        assert!(value.external.hidden_assist);
        assert_eq!(value.external.hidden_key, 72);
        assert!(!value.external.stalker_assist);
        assert_eq!(value.external.stalker_key, 0);
    }

    #[test]
    fn external_request_keys_fail_closed_on_invalid_virtual_keys() {
        let mut value = ViolenceDistrictSettings::default();
        let patch: ViolenceDistrictPatch = serde_json::from_value(serde_json::json!({
            "external": {
                "stalker_key": 7
            }
        }))
        .expect("patch");

        assert_eq!(
            value.apply(patch),
            Err("Violence District Stalker request key must be a valid virtual key".to_string())
        );
        assert_eq!(value.external, ViolenceDistrictExternalSettings::default());
    }
}
