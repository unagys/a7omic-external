#![allow(non_upper_case_globals)]

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess, write_value};
use crate::sdk::Instance;
use crate::settings::PlayerModsSettings;
use crate::shared::math::{Mat3, Vec3};

const verify_interval: Duration = Duration::from_millis(500);

mod collision;
mod engine;
mod leases;
mod math;
#[cfg(test)]
#[path = "../../../tests/unit/services/player_mods/tests.rs"]
mod player_mod_tests;
mod static_mods;
mod types;

#[cfg(test)]
use engine::mod_demand;
use leases::ValueLease;
use math::*;
pub(crate) use types::*;
