use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::offsets;
#[cfg(test)]
use crate::process::ProcessWrite;
use crate::process::{ProcessIo, ProcessMemory, TargetProcess};
use crate::settings::FastFlagSettings;

mod assets;
mod catalog;
mod configured;
mod engine;
#[cfg(test)]
#[path = "../../../tests/unit/services/fastflags/tests.rs"]
mod fastflag_tests;
mod helpers;
mod types;

pub(crate) use catalog::*;
pub(crate) use configured::{configured_values, merge_global, validate_values};
use catalog::{preset_assets, flag_prefixes, refresh_interval};
pub(crate) use engine::*;
use helpers::*;
use assets::{load_preset, parse_preset, preset_directory, PresetReload};
pub(crate) use types::*;
