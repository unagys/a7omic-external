use std::collections::HashMap;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess, write_value};
use crate::sdk::Instance;
use crate::settings::PlayerModsSettings;
use crate::shared::math::{Mat3, Vec3};

const __DEFAULT_WALKSPEED: f32 = 32.0;
const __DEFAULT_JUMP_POWER: f32 = 50.0;
const __DEFAULT_FOV_DEGREES: f32 = 70.0;

mod engine;
mod math;
#[path = "tests.rs"]
#[cfg(test)]
mod player_mod_tests;
mod types;

use math::*;
pub(crate) use types::*;
