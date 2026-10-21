use super::*;
#[cfg(test)]
use crate::services::players::PlayerSnapshot;

mod lookup;
mod player_actions;
mod snapshot;

use lookup::{current_camera, humanoid, matching_bot, player_action_key, root_primitive};
use snapshot::{cached_player_generation, read_player_incarnation, read_user_id};

#[cfg(test)]
use lookup::{active_player_is_live, has_active_player_key, player_key};
#[cfg(test)]
use snapshot::{home_server_player, read_player_generation};

#[derive(Clone, Debug, Default)]
pub(crate) struct HomePlayerActions {
    pub(crate) spectate: Option<String>,
    pub(crate) track: Option<String>,

    spectate_generation: Option<String>,
    track_generation: Option<String>,

    spectate_identity: Option<(usize, usize)>,
    track_identity: Option<(usize, usize)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HomePlayerAction {
    Teleport,
    Spectate,
    Track,
}

#[derive(Clone, Debug)]
pub(crate) struct HomePlayerSelector {
    pub(crate) user_id: Option<u64>,
    pub(crate) name: String,
    pub(crate) player_address: Option<usize>,
    pub(crate) bot: Option<bool>,

    pub(crate) player_generation: String,
    pub(crate) target_generation: String,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeServerPlayer {
    pub(crate) player_generation: Option<String>,
    pub(crate) player_address: Option<String>,
    pub(crate) character_address: Option<String>,
    pub(crate) bot: bool,
    pub(crate) user_id: Option<u64>,
    pub(crate) name: String,
    pub(crate) display_name: String,

    pub(crate) distance: Option<f32>,
    pub(crate) health: Option<f32>,
    pub(crate) max_health: Option<f32>,

    pub(crate) life_state: Option<String>,
    pub(crate) teammate: Option<bool>,
}

#[derive(Clone, Debug)]
pub(crate) struct HomeSnapshot {
    pub(crate) target_generation: String,
    pub(crate) universe_id: Option<u64>,

    pub(crate) user_id: Option<u64>,
    pub(crate) name: String,
    pub(crate) display_name: String,

    pub(crate) player_count: usize,
    pub(crate) ping_ms: Option<f32>,
    pub(crate) server_players: Vec<HomeServerPlayer>,

    pub(crate) player_actions: HomePlayerActions,
}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/home/inline_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "../../../tests/unit/runtime/session/home/incarnation.rs"]
mod incarnation_tests;
