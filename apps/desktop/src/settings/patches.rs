use super::*;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default, from = "AppSettingsWire")]
pub struct AppSettings {
    pub application: ApplicationSettings,
    pub universal: UniversalSettings,
    pub violence_district: ViolenceDistrictSettings,

    pub team_check: bool,
    pub combat_logic_mode: CombatLogicMode,
    pub assist: AssistSettings,
    pub auto_parry: AutoParrySettings,
    pub triggerbot: TriggerbotSettings,
    pub ability_triggerbot: AbilityTriggerbotSettings,
    pub auto_spam: AutoSpamSettings,
    pub manual_spam: ManualSpamSettings,

    pub ball_stats: BallStatsSettings,
    pub esp: EspSettings,
    pub player_mods: PlayerModsSettings,
    pub player_bindings: PlayerBindingsSettings,
    pub fastflags: FastFlagSettings,

    pub ranked_tracker: RankedTrackerSettings,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct AppSettingsWire {
    application: Option<ApplicationSettings>,
    universal: UniversalSettings,
    violence_district: ViolenceDistrictSettings,

    team_check: bool,
    combat_logic_mode: CombatLogicMode,
    assist: AssistSettings,
    auto_parry: AutoParrySettings,
    triggerbot: TriggerbotSettings,
    ability_triggerbot: AbilityTriggerbotSettings,
    auto_spam: AutoSpamSettings,
    manual_spam: ManualSpamSettings,

    ball_stats: BallStatsSettings,
    esp: EspSettings,
    player_mods: PlayerModsSettings,
    player_bindings: PlayerBindingsSettings,
    fastflags: FastFlagSettings,

    ranked_tracker: RankedTrackerSettings,
    misc: Option<MiscSettings>,
}

impl From<AppSettingsWire> for AppSettings {
    fn from(value: AppSettingsWire) -> Self {

        let mut settings = Self {
            application: value
                .application
                .unwrap_or_else(|| {
                    value.misc.map(ApplicationSettings::from_legacy).unwrap_or_default()
                }),
            universal: value.universal,
            violence_district: value.violence_district,

            team_check: value.team_check,
            combat_logic_mode: value.combat_logic_mode,
            assist: value.assist,
            auto_parry: value.auto_parry,
            triggerbot: value.triggerbot,
            ability_triggerbot: value.ability_triggerbot,
            auto_spam: value.auto_spam,
            manual_spam: value.manual_spam,

            ball_stats: value.ball_stats,
            esp: value.esp,
            player_mods: value.player_mods,
            player_bindings: value.player_bindings,
            fastflags: value.fastflags,

            ranked_tracker: value.ranked_tracker,
        };

        if settings.assist.binding.enabled {
            settings.disable_automatic_input();
        }
        settings

    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BoundFeaturePatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssistPatch {
    pub binding: Option<BoundFeaturePatch>,
    pub singularity_detection: Option<bool>,
    pub singularity_response: Option<SingularityResponse>,
    pub dribble_detection: Option<bool>,
    pub cooldown_protection: Option<bool>,
    pub cue_mode: Option<AssistCueMode>,
    pub cue_advance_ms: Option<u16>,
    pub rescue_lead_ms: Option<u16>,
    pub sound_volume: Option<u8>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct AutoParryTuningPatch {
    pub minimum_lead_ms: Option<f32>,
    pub maximum_lead_ms: Option<f32>,
    pub lag_minimum_lead_ms: Option<f32>,
    pub lag_maximum_lead_ms: Option<f32>,
    pub fast_lead_start_speed: Option<f32>,
    pub fast_lead_base_ms: Option<f32>,
    pub fast_lead_per_speed_ms: Option<f32>,
    pub lag_lead_bonus_ms: Option<f32>,
    pub close_clash_distance: Option<f32>,
    pub close_clash_full_distance: Option<f32>,
    pub close_clash_base_bonus_ms: Option<f32>,
    pub close_clash_speed_bonus_ms: Option<f32>,
    pub contact_override_speed: Option<f32>,
    pub clash_minimum_radius: Option<f32>,
    pub clash_maximum_radius: Option<f32>,
    pub target_reentry_distance: Option<f32>,
    pub pass_radial_minimum: Option<f32>,
    pub recovery_enabled: Option<bool>,
    pub recovery_delay_ms: Option<u16>,
    pub recovery_normal_delay_ms: Option<u16>,
    pub recovery_deadline_ms: Option<f32>,
    pub recovery_distance: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct AutoSpamTuningPatch {
    pub post_parry_grace_ms: Option<u16>,
    pub contact_rescue_grace_ms: Option<u16>,
    pub contact_rescue_delay_ms: Option<u16>,
    pub contact_rescue_window_ms: Option<u16>,
    pub contact_rescue_distance: Option<f32>,
    pub clash_player_distance: Option<f32>,
    pub clash_minimum_speed: Option<f32>,
    pub clash_maximum_tti_ms: Option<f32>,
    pub clash_confirm_speed: Option<f32>,
    pub clash_latch_ms: Option<u16>,
    pub source_parry_window_ms: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct AutoParryPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
    pub parry_type: Option<ParryType>,
    pub game_parry_key: Option<u16>,
    pub preparry_enabled: Option<bool>,
    pub kill_pre_parry: Option<bool>,
    pub kill_pre_parry_minimum_speed: Option<f32>,
    #[serde(default, deserialize_with = "deserialize_optional_accuracy_multiplier")]
    pub accuracy: Option<f32>,
    pub multiplier_timing: Option<bool>,
    pub randomized_accuracy_min: Option<f32>,
    pub randomized_accuracy_max: Option<f32>,
    pub dot_protection: Option<bool>,
    pub singularity_check: Option<BoundFeaturePatch>,
    pub curve_multiplier: Option<f32>,
    pub cooldown_protection: Option<BoundFeaturePatch>,
    pub humanizer_enabled: Option<bool>,
    pub humanizer_keybind: Option<u16>,
    pub humanizer_mode: Option<FeatureMode>,
    pub humanizer_notify: Option<bool>,
    pub humanizer_distance_min: Option<i16>,
    pub humanizer_distance_max: Option<i16>,
    pub auto_curve_enabled: Option<bool>,
    pub auto_curve_keybind: Option<u16>,
    pub auto_curve_mode: Option<FeatureMode>,
    pub auto_curve_notify: Option<bool>,
    pub camera_sensitivity: Option<f32>,
    pub curve_mode: Option<CurveMode>,
    pub hotkey_mode: Option<bool>,
    pub curve_angle: Option<i16>,
    pub backwards_y: Option<i16>,
    pub accelerated_y: Option<i16>,
    pub randomized_curve_multiplier: Option<BoundFeaturePatch>,
    pub min_curve_multiplier: Option<f32>,
    pub max_curve_multiplier: Option<f32>,
    pub dribble_mode: Option<DribbleMode>,
    pub dribble_detection: Option<BoundFeaturePatch>,
    pub bounty_detection: Option<BoundFeaturePatch>,
    pub aerodynamic_slash_detection: Option<BoundFeaturePatch>,
    pub telekinesis_detection: Option<BoundFeaturePatch>,
    pub freeze_detection: Option<BoundFeaturePatch>,
    pub martyrdom_detection: Option<BoundFeaturePatch>,
    pub anti_phantom: Option<BoundFeaturePatch>,
    pub anti_phantom_mode: Option<AntiPhantomMode>,
    pub tuning: Option<AutoParryTuningPatch>,
}

fn deserialize_optional_accuracy_multiplier<'de, D>(deserializer: D) -> Result<Option<f32>, D::Error>
where
    D: serde::Deserializer<'de>,
{

    Option::<f32>::deserialize(deserializer).map(|value| value.map(normalize_accuracy_multiplier))

}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct TriggerbotPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
    pub parry_type: Option<ParryType>,
    pub reaction_time_ms: Option<u16>,
    pub no_click_on_spawn: Option<bool>,
    pub minimum_speed: Option<f32>,
    pub auto_turn_off_auto_parry: Option<bool>,
    pub singularity_detection: Option<BoundFeaturePatch>,
    pub dribble_detection: Option<BoundFeaturePatch>,
    pub randomized_reaction_time: Option<bool>,
    pub min_reaction_time_ms: Option<u16>,
    pub max_reaction_time_ms: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct AbilityTriggerbotPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
    pub reaction_time_ms: Option<u16>,
    pub no_click_on_spawn: Option<bool>,
    pub minimum_speed: Option<f32>,
    pub singularity_detection: Option<BoundFeaturePatch>,
    pub randomized_reaction_time: Option<bool>,
    pub min_reaction_time_ms: Option<u16>,
    pub max_reaction_time_ms: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct AutoSpamPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
    #[serde(rename = "kps", alias = "rps")]
    pub rps: Option<u16>,
    pub slashes_fury: Option<bool>,
    #[serde(rename = "slashes_fury_kps", alias = "slashes_fury_rps")]
    pub slashes_fury_rps: Option<u16>,
    pub spam_threshold: Option<f32>,
    pub min_spam_distance_speed_divisor: Option<f32>,
    pub min_spam_distance: Option<f32>,
    pub max_speed_divisor: Option<f32>,
    pub max_spam_distance: Option<f32>,
    pub singularity_check: Option<BoundFeaturePatch>,
    pub dribble_detection: Option<BoundFeaturePatch>,
    pub pulse_detection: Option<BoundFeaturePatch>,
    pub tuning: Option<AutoSpamTuningPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ManualSpamPatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
    #[serde(rename = "kps", alias = "target_cps", alias = "rps")]
    pub target_cps: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct EspPatch {
    pub enabled: Option<bool>,
    pub names: Option<bool>,
    pub names_color: Option<String>,
    pub ability_esp: Option<bool>,
    pub ability_esp_keybind: Option<u16>,
    pub ability_esp_mode: Option<FeatureMode>,
    pub ability_esp_notify: Option<bool>,
    pub ability_esp_color: Option<String>,
    pub distance: Option<bool>,
    pub distance_color: Option<String>,
    pub layout: Option<EspLayout>,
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
pub struct FeatureBindingPatch {
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PlayerBindingsPatch {
    pub walkspeed: Option<FeatureBindingPatch>,
    pub jump_power: Option<FeatureBindingPatch>,
    pub camera_fov: Option<FeatureBindingPatch>,
    pub noclip: Option<FeatureBindingPatch>,
    pub fly: Option<FeatureBindingPatch>,
    pub spinbot: Option<FeatureBindingPatch>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct FastFlagPatch {
    pub continuously_set_fastflags: Option<bool>,
    pub fps_boost: Option<bool>,
    pub gray_sky: Option<bool>,
    pub force_region: Option<bool>,
    pub lag_ball: Option<bool>,
    pub disable_shadows: Option<bool>,
    pub disable_shadows_value: Option<i32>,
    pub hide_gui: Option<bool>,
    pub ping_boost: Option<bool>,
    pub low_quality: Option<bool>,
    pub low_quality_value: Option<i32>,
    pub display_roblox_fps: Option<bool>,
    pub fps_ping_boost_streamable: Option<bool>,
}
