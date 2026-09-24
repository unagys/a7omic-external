use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

mod application_types;
#[cfg(test)]
#[path = "__application_contract_tests.rs"]
mod application_contract_tests;
mod application_validation;
mod apply;
mod combat_apply;
mod patches;
mod profile_types;
#[path = "tests.rs"]
#[cfg(test)]
mod settings_tests;
mod types;
mod universal_apply;
mod universal_apply_legacy;
mod universal_apply_runtime;
mod universal_legacy_types;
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
use universal_apply_legacy::*;
pub(crate) use universal_legacy_types::*;
pub(crate) use universal_patches::*;
pub(crate) use universal_types::*;
use validate::*;
pub(crate) use violence_district_types::*;
