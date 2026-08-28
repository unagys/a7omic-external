use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

mod application_types;
mod apply;
mod combat_apply;
mod patches;
mod profile_types;
#[path = "tests.rs"]
#[cfg(test)]
mod settings_tests;
mod types;
mod universal_apply;
mod universal_patches;
mod universal_types;
mod universal_visual_apply;
mod validate;
mod violence_district_types;

pub(crate) use application_types::*;
use combat_apply::*;
pub(crate) use patches::*;
pub(crate) use profile_types::*;
pub(crate) use types::*;
pub(crate) use universal_patches::*;
pub(crate) use universal_types::*;
use validate::*;
pub(crate) use violence_district_types::*;
