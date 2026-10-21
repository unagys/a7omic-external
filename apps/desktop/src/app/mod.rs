pub(crate) mod bootstrap;
#[path = "bootstrap/health.rs"]
pub(crate) mod bootstrap_health;

pub(crate) mod commands;
pub(crate) mod notifications;

#[path = "profile.rs"]
mod profile;
#[path = "shortcut_capture.rs"]
pub(crate) mod shortcut_capture;
mod single_instance;
pub(crate) mod state;

#[path = "home/mod.rs"]
pub(crate) mod v2_home;

#[path = "windows/native.rs"]
mod v2_window_native;
#[path = "windows/state.rs"]
mod v2_window_state;
pub(crate) mod windows;

#[path = "bridge/mod.rs"]
pub(crate) mod web_bridge;
#[path = "bridge/explorer.rs"]
mod web_bridge_explorer;
