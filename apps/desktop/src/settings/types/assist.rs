use serde::{Deserialize, Serialize};

use super::core::BoundFeatureSettings;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistCueMode {
    Off,
    Visual,
    Sound,
    #[default]
    Both,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SingularityResponse {
    #[default]
    Sound,
    WhiteFlash,
    AutoParry,
}

impl AssistCueMode {
    pub(crate) fn visual(self) -> bool {

        matches!(self, Self::Visual | Self::Both)

    }

    pub(crate) fn sound(self) -> bool {

        matches!(self, Self::Sound | Self::Both)

    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AssistSettings {
    pub binding: BoundFeatureSettings,
    pub singularity_detection: bool,
    pub singularity_response: SingularityResponse,
    pub dribble_detection: bool,
    pub cooldown_protection: bool,
    pub cue_mode: AssistCueMode,
    pub cue_advance_ms: u16,
    pub rescue_lead_ms: u16,
    pub sound_volume: u8,
}

impl Default for AssistSettings {
    fn default() -> Self {

        Self {
            binding: BoundFeatureSettings::default(),
            singularity_detection: false,
            singularity_response: SingularityResponse::Sound,
            dribble_detection: false,
            cooldown_protection: true,
            cue_mode: AssistCueMode::Both,
            cue_advance_ms: 100,
            rescue_lead_ms: 180,
            sound_volume: 30,
        }

    }
}
