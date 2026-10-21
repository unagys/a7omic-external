mod events;
mod service;
mod types;

pub(crate) use events::*;
pub(crate) use service::PlayerService;
pub(crate) use types::*;

#[allow(non_upper_case_globals)]
pub(crate) const roster_poll_interval: std::time::Duration = std::time::Duration::from_millis(50);

#[cfg(test)]
#[path = "../../../tests/unit/services/players/tests.rs"]
mod tests;
