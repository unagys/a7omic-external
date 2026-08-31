use serde::{Deserialize, Serialize};

use crate::services::players::PlayerKey;
use crate::services::world::WorldEntityKey;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum GameNotificationKind {
    Critical,
    #[default]
    Info,
    Success,
    Warning,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameNotificationSourceKey {
    pub(crate) address: usize,
    pub(crate) generation: u64,
}

impl From<WorldEntityKey> for GameNotificationSourceKey {
    fn from(key: WorldEntityKey) -> Self {
        Self {
            address: key.address,
            generation: key.generation,
        }
    }
}

impl From<PlayerKey> for GameNotificationSourceKey {
    fn from(key: PlayerKey) -> Self {
        Self {
            address: key.player_address,
            generation: key.generation,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameNotificationRequest {
    pub(crate) title: &'static str,
    pub(crate) description: &'static str,
    pub(crate) kind: GameNotificationKind,
    pub(crate) source_key: GameNotificationSourceKey,
    pub(crate) source_sequence: u64,
    pub(crate) observed_at_ms: u64,
}
