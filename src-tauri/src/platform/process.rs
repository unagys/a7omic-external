#[path = "process/__account.rs"]
mod __account;
mod discovery;
mod identity;
mod memory;
#[cfg(test)]
mod memory_tests;
mod selection;

pub(crate) use memory::*;
pub(crate) use selection::{clear_target_cache, target_foreground_window, target_version};

pub const __target_exe: &str = "RobloxPlayerBeta.exe";
