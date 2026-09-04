mod character_reader;
mod player_events;
#[path = "players/__player_service_helpers.rs"]
mod player_service_helpers;
mod player_service;
mod player_types;

pub(crate) use character_reader::{CharacterHealth, read_character_health};
pub(crate) use player_events::*;
pub(crate) use player_service::PlayerService;
pub(crate) use player_types::*;

pub(crate) const ROSTER_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(50);

#[cfg(test)]
#[path = "players/players_tests.rs"]
mod players_tests;
