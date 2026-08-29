use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess, write_value};
use crate::sdk::Instance;
use crate::settings::PlayerModsSettings;
use crate::shared::shared_math::{Mat3, Vec3};
use crate::shared::time::unix_ms;

const __VERIFY_INTERVAL: Duration = Duration::from_millis(500);

mod player_mods_engine;
mod player_mods_math;
#[path = "player_mods/player_mods_tests.rs"]
#[cfg(test)]
mod player_mod_tests;
mod static_mods;
mod player_mods_types;

#[cfg(test)]
use player_mods_engine::mod_demand;
use player_mods_math::*;
pub(crate) use player_mods_types::*;
