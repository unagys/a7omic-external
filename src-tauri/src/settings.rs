use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

mod application_keybinds;
#[cfg(test)]
mod application_keybinds_tests;
mod application_types;
mod application_validation;
mod bladeball_combat_types;
mod bladeball_profile_types;
mod bladeball_types;
mod patches;
mod profile_types;
mod settings_apply;
#[path = "settings/settings_tests.rs"]
#[cfg(test)]
mod settings_tests;
mod settings_types;
mod shared_apply;
mod universal_apply;
mod universal_apply_legacy;
mod universal_apply_runtime;
mod universal_legacy_types;
mod universal_patches;
mod universal_types;
mod universal_visual_apply;
mod validate;
mod violence_district_apply;
mod violence_district_types;
#[path = "settings/__vd_actions.rs"]
mod vd_actions;

pub(crate) use application_types::*;
pub(crate) use bladeball_combat_types::*;
pub(crate) use bladeball_profile_types::*;
pub(crate) use bladeball_types::*;
pub(crate) use patches::*;
pub(crate) use profile_types::*;
pub(crate) use settings_types::*;
pub(crate) use shared_apply::*;
use universal_apply_legacy::*;
pub(crate) use universal_legacy_types::*;
pub(crate) use universal_patches::*;
pub(crate) use universal_types::*;
use validate::*;
pub(crate) use violence_district_types::*;
pub(crate) use vd_actions::*;
