#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FeatureMode {
    Hold,
    Toggle,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ParryType {
    Keyboard,
    Mouse,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveMode {
    Random,
    Accelerated,
    Backwards,
    High,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AntiPhantomMode {
    Delay,
    Suppress,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CombatLogicMode {
    #[default]
    Modern,
    #[serde(rename = "external_2", alias = "external2")]
    External2,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EspLayout {
    #[default]
    Combined,
    #[serde(rename = "external_2", alias = "external2")]
    External2,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalAimPart {
    #[default]
    Head,
    HumanoidRootPart,
    UpperTorso,
    LowerTorso,
    LeftUpperArm,
    LeftLowerArm,
    LeftHand,
    RightUpperArm,
    RightLowerArm,
    RightHand,
    LeftUpperLeg,
    LeftLowerLeg,
    LeftFoot,
    RightUpperLeg,
    RightLowerLeg,
    RightFoot,
    Random,
    ClosestPart,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalOutputMode {
    #[default]
    Mouse,
    CameraSmooth,
    CameraSnap,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalAimLogic {
    ClosestPlayer,
    #[default]
    ClosestToFov,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalPredictionType {
    #[default]
    Linear,
    Exponential,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalPredictionMathMode {
    #[default]
    Multiply,
    Divide,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalCombatRuntimeMode {
    Legacy,
    #[default]
    Shadow,
    V2,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTargetPriority {
    #[default]
    ClosestToCrosshair,
    ClosestDistance,
    LowestHealth,
    Composite,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalFovUnit {
    #[default]
    Pixels,
    Degrees,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalFovAnchor {
    #[default]
    Auto,
    Crosshair,
    Cursor,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalHitPartMode {
    #[default]
    Fixed,
    ClosestPart,
    ClosestVisiblePart,
    RandomLocked,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalMotionModel {
    Current,
    #[default]
    ConstantVelocity,
    ConstantAcceleration,
    Projectile,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalLeadMode {
    SnapshotOnly,
    ManualTime,
    #[default]
    AutoLatency,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalNetworkModel {
    #[default]
    Unknown,
    ServerRewind,
    ClientEvaluated,
    Manual,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalMotionSource {
    #[default]
    ReportedVelocity,
    History,
    AutoResolver,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalCombatOutputMode {
    #[default]
    MouseRelative,
    CameraSmooth,
    CameraSnap,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalSmoothingMethod {
    Snap,
    #[default]
    Exponential,
    ConstantRate,
    CriticalSpring,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTriggerHitTest {
    #[default]
    SelectedPart,
    ClosestPart,
    WholeAvatar,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTriggerPrecision {
    PreciseOnly,
    #[default]
    AllowApproximate,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalTriggerDelayMode {
    #[default]
    Fixed,
    RandomRange,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalSilentMethod {
    #[default]
    PrimitiveClickRedirect,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalRedirectHoldMode {
    #[default]
    Auto,
    Manual,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UniversalMigrationNotice {
    LegacyLeadOutOfRange,
    LegacyFallModelRemoved,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct BoundFeatureSettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
}

impl Default for BoundFeatureSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            keybind: 0,
            mode: FeatureMode::Toggle,
            notify: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AutoParryTuningSettings {
    pub minimum_lead_ms: f32,
    pub maximum_lead_ms: f32,
    pub lag_minimum_lead_ms: f32,
    pub lag_maximum_lead_ms: f32,
    pub fast_lead_start_speed: f32,
    pub fast_lead_base_ms: f32,
    pub fast_lead_per_speed_ms: f32,
    pub lag_lead_bonus_ms: f32,
    pub close_clash_distance: f32,
    pub close_clash_full_distance: f32,
    pub close_clash_base_bonus_ms: f32,
    pub close_clash_speed_bonus_ms: f32,
    pub contact_override_speed: f32,
    pub clash_minimum_radius: f32,
    pub clash_maximum_radius: f32,
    pub target_reentry_distance: f32,
    pub pass_radial_minimum: f32,
    pub recovery_enabled: bool,
    pub recovery_delay_ms: u16,
    pub recovery_normal_delay_ms: u16,
    pub recovery_deadline_ms: f32,
    pub recovery_distance: f32,
}

impl Default for AutoParryTuningSettings {
    fn default() -> Self {
        Self {
            minimum_lead_ms: 70.0,
            maximum_lead_ms: 170.0,
            lag_minimum_lead_ms: 105.0,
            lag_maximum_lead_ms: 180.0,
            fast_lead_start_speed: 150.0,
            fast_lead_base_ms: 90.0,
            fast_lead_per_speed_ms: 0.30,
            lag_lead_bonus_ms: 20.0,
            close_clash_distance: 24.0,
            close_clash_full_distance: 12.0,
            close_clash_base_bonus_ms: 38.0,
            close_clash_speed_bonus_ms: 12.0,
            contact_override_speed: 180.0,
            clash_minimum_radius: 14.0,
            clash_maximum_radius: 38.0,
            target_reentry_distance: 0.75,
            pass_radial_minimum: 8.0,
            recovery_enabled: false,
            recovery_delay_ms: 50,
            recovery_normal_delay_ms: 350,
            recovery_deadline_ms: 35.0,
            recovery_distance: 9.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AutoSpamTuningSettings {
    pub post_parry_grace_ms: u16,
    pub contact_rescue_grace_ms: u16,
    pub contact_rescue_delay_ms: u16,
    pub contact_rescue_window_ms: u16,
    pub contact_rescue_distance: f32,
    pub clash_player_distance: f32,
    pub clash_minimum_speed: f32,
    pub clash_maximum_tti_ms: f32,
    pub clash_confirm_speed: f32,
    pub clash_latch_ms: u16,
    pub source_parry_window_ms: u16,
}

impl Default for AutoSpamTuningSettings {
    fn default() -> Self {
        Self {
            post_parry_grace_ms: 18,
            contact_rescue_grace_ms: 18,
            contact_rescue_delay_ms: 14,
            contact_rescue_window_ms: 48,
            contact_rescue_distance: 8.0,
            clash_player_distance: 15.0,
            clash_minimum_speed: 250.0,
            clash_maximum_tti_ms: 70.0,
            clash_confirm_speed: 160.0,
            clash_latch_ms: 120,
            source_parry_window_ms: 500,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AutoParrySettings {
    pub enabled: bool,
    pub keybind: u16,
    pub mode: FeatureMode,
    pub notify: bool,
    pub parry_type: ParryType,
    pub game_parry_key: u16,
    pub accuracy: u8,
    pub dot_protection: bool,
    pub singularity_check: BoundFeatureSettings,
    pub curve_multiplier: f32,
    pub cooldown_protection: BoundFeatureSettings,
    pub humanizer_enabled: bool,
    pub humanizer_keybind: u16,
    pub humanizer_mode: FeatureMode,
    pub humanizer_notify: bool,
    pub humanizer_distance_min: i16,
    pub humanizer_distance_max: i16,
    pub auto_curve_enabled: bool,
    pub auto_curve_keybind: u16,
    pub auto_curve_mode: FeatureMode,
    pub auto_curve_notify: bool,
    pub camera_sensitivity: f32,
    pub curve_mode: CurveMode,
    pub hotkey_mode: bool,
    pub curve_angle: i16,
    pub backwards_y: i16,
    pub accelerated_y: i16,
    pub randomized_curve_multiplier: BoundFeatureSettings,
    pub min_curve_multiplier: f32,
    pub max_curve_multiplier: f32,
    pub dribble_detection: BoundFeatureSettings,
    pub bounty_detection: BoundFeatureSettings,
    pub aerodynamic_slash_detection: BoundFeatureSettings,
    pub telekinesis_detection: BoundFeatureSettings,
    pub freeze_detection: BoundFeatureSettings,
    pub martyrdom_detection: BoundFeatureSettings,
    pub anti_phantom: BoundFeatureSettings,
    pub anti_phantom_mode: AntiPhantomMode,
    pub tuning: AutoParryTuningSettings,
}

impl Default for AutoParrySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            keybind: 117,
            mode: FeatureMode::Toggle,
            notify: true,
            parry_type: ParryType::Keyboard,
            game_parry_key: 70,
            accuracy: 80,
            dot_protection: true,
            singularity_check: BoundFeatureSettings::default(),
            curve_multiplier: 1.0,
            cooldown_protection: BoundFeatureSettings::default(),
            humanizer_enabled: false,
            humanizer_keybind: 118,
            humanizer_mode: FeatureMode::Toggle,
            humanizer_notify: true,
            humanizer_distance_min: -2,
            humanizer_distance_max: 2,
            auto_curve_enabled: false,
            auto_curve_keybind: 67,
            auto_curve_mode: FeatureMode::Hold,
            auto_curve_notify: true,
            camera_sensitivity: 1.0,
            curve_mode: CurveMode::Random,
            hotkey_mode: false,
            curve_angle: 45,
            backwards_y: -25,
            accelerated_y: 35,
            randomized_curve_multiplier: BoundFeatureSettings::default(),
            min_curve_multiplier: 0.61,
            max_curve_multiplier: 1.46,
            dribble_detection: BoundFeatureSettings::default(),
            bounty_detection: BoundFeatureSettings::default(),
            aerodynamic_slash_detection: BoundFeatureSettings::default(),
            telekinesis_detection: BoundFeatureSettings::default(),
            freeze_detection: BoundFeatureSettings::default(),
            martyrdom_detection: BoundFeatureSettings::default(),
            anti_phantom: BoundFeatureSettings::default(),
            anti_phantom_mode: AntiPhantomMode::Delay,
            tuning: AutoParryTuningSettings::default(),
        }
    }
}
use super::*;
