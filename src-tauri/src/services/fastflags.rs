use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::offsets;
#[cfg(test)]
use crate::process::ProcessWrite;
use crate::process::{ProcessIo, ProcessMemory, TargetProcess};
use crate::settings::FastFlagSettings;
use crate::shared::time::unix_ms;

mod catalog;
mod fastflag_engine;
#[path = "fastflags/fastflags_tests.rs"]
#[cfg(test)]
mod fastflag_tests;
mod fastflag_lookup;
mod fastflag_types;

pub(crate) use catalog::*;
use catalog::{__ASSETS, __PREFIXES, __REFRESH};
pub(crate) use fastflag_engine::*;
use fastflag_lookup::*;
pub(crate) use fastflag_types::*;
