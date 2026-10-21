use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct DetectedPlayer {
    pub player_address: usize,
    pub generation: u64,
    pub character_address: usize,
}

impl DetectedPlayer {
    pub(super) fn from_player(player: &crate::services::players::PlayerSnapshot) -> Self {

        Self {
            player_address: player.key.player_address,
            generation: player.key.generation,
            character_address: player.character_address,
        }

    }

    pub(crate) fn matches(&self, player: &crate::services::players::PlayerSnapshot) -> bool {

        self.player_address == player.key.player_address
            && self.generation == player.key.generation
            && self.character_address == player.character_address

    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cue {
    #[default]
    Idle,
    Wait,
    Prepare,
    Parry,
    Cooldown,
    Ability,
    Singularity,
    Unknown,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct AssistState {
    pub status: Cue,
    pub reason: String,

    pub tti_ms: Option<f32>,
    pub cooldown_ms: Option<f32>,
    pub deadline_ms: Option<f32>,
    pub hard_lead_ms: Option<f32>,

    pub ability_key: Option<u16>,
    pub ability_ready: Option<bool>,
    pub threat_id: Option<u64>,

    pub rescue_result: String,
    pub audio_error: Option<String>,
    #[serde(default)]
    pub dribblers: Vec<DetectedPlayer>,
    #[serde(default)]
    pub detection_at_ms: u64,
    #[serde(default)]
    pub singularity_flash_at_ms: Option<u64>,
    #[serde(default)]
    pub singularity_parry: String,
    pub updated_at_ms: u64,
}
