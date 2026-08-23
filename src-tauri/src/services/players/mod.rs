mod events;
mod service;
mod types;

pub(crate) use events::*;
pub(crate) use service::PlayerService;
pub(crate) use types::*;

pub(crate) const ROSTER_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(50);
pub(crate) const MOTION_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(16);

#[cfg(test)]
mod tests;
