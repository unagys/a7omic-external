mod discovery;
mod identity;
mod memory;
#[cfg(test)]
mod memory_tests;
mod selection;

pub(crate) use memory::*;
pub(crate) use selection::{target_foreground_window, target_version};

pub const TARGET_EXE: &str = "RobloxPlayerBeta.exe";
