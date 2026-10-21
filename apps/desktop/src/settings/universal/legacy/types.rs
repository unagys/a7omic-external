use super::*;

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
