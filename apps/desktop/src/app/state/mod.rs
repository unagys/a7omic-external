use serde::{Deserialize, Serialize};

use crate::settings::AppSettings;

mod persistence;
mod shared;
pub use shared::SharedState;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionStatus {
    #[default]
    Searching,
    Attached,
    Error,
    Stopped,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GameProfile {
    Universal,
    BladeBall,
    ViolenceDistrict,
    Hypershoot,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileStatus {
    #[default]
    Idle,
    Switching,
    Active,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct AffinityStatus {
    pub requested: bool,
    pub applied: bool,
    pub affinity: u32,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct StreamproofStatus {
    pub menu: AffinityStatus,
    pub notifications: AffinityStatus,
    pub overlay: AffinityStatus,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AppStateDto {
    pub avatar_visuals_state: crate::services::player_mods::AvatarVisualStateDto,
    pub state_epoch: String,
    pub state_revision: u64,

    pub connection: ConnectionStatus,
    pub target_pid: Option<u32>,
    pub target_generation: Option<String>,
    pub target_version: Option<String>,
    pub target_path: Option<String>,
    pub target_identity_verified: bool,
    pub target_universe_id: Option<u64>,
    pub target_place_id: Option<u64>,

    pub selected_game: Option<GameProfile>,
    pub profile_status: ProfileStatus,
    pub profile_error: Option<String>,

    pub panic_stopped: bool,
    pub menu_open: bool,
    pub error: Option<String>,

    pub settings: AppSettings,
    pub(crate) settings_revision: u64,
    pub streamproof: StreamproofStatus,
    pub(crate) notification_receipt: crate::app::notifications::NotificationReceiptDto,
}

impl Default for AppStateDto {
    fn default() -> Self {

        Self {
            avatar_visuals_state: Default::default(),
            state_epoch: uuid::Uuid::new_v4().to_string(),
            state_revision: 0,

            connection: ConnectionStatus::Searching,
            target_pid: None,
            target_generation: None,
            target_version: None,
            target_path: None,
            target_identity_verified: false,
            target_universe_id: None,
            target_place_id: None,

            selected_game: None,
            profile_status: ProfileStatus::Idle,
            profile_error: None,

            panic_stopped: false,
            menu_open: false,
            error: None,

            settings: AppSettings::default(),
            settings_revision: 0,
            streamproof: StreamproofStatus::default(),
            notification_receipt: Default::default(),
        }

    }
}

impl AppStateDto {
    pub(crate) fn confirm_panic_stop(&mut self, was_active: bool) -> bool {

        if !was_active
            || self.connection != ConnectionStatus::Stopped
            || self.profile_status != ProfileStatus::Idle
            || self.selected_game.is_some()
        {
            return false;
        }

        self.panic_stopped = true;
        true

    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/state/inline_tests.rs"]
mod tests;
