use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess, write_value};
use crate::sdk::Instance;
use crate::settings::{PlayerJump, PlayerModsSettings};
use crate::shared::shared_math::{Mat3, Vec3};
use crate::shared::time::unix_ms;

const __VERIFY_INTERVAL: Duration = Duration::from_millis(500);

mod fall_guard;
#[path = "player_mods/player_mods_tests.rs"]
#[cfg(test)]
mod player_mod_tests;
mod player_mods_engine;
mod player_mods_math;
mod player_mods_types;
mod static_mods;

#[cfg(test)]
use player_mods_engine::{is_noclip_part, mod_demand};
use player_mods_math::*;
pub(crate) use player_mods_types::*;
