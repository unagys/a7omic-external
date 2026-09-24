use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::offsets;
#[cfg(test)]
use crate::process::ProcessWrite;
use crate::process::{ProcessIo, ProcessMemory, TargetProcess};
use crate::settings::FastFlagSettings;

mod catalog;
mod configured;
mod engine;
#[path = "tests.rs"]
#[cfg(test)]
mod fastflag_tests;
mod helpers;
mod types;

pub(crate) use catalog::*;
pub(crate) use configured::{configured_values, merge_global, validate_values};
use catalog::{__ASSETS, __PREFIXES, __REFRESH};
pub(crate) use engine::*;
use helpers::*;
pub(crate) use types::*;
