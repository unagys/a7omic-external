use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[path = "application/types.rs"]
mod application_types;
#[path = "application/patches.rs"]
mod application_patches;
#[path = "application/preferences.rs"]
mod application_preferences;
#[cfg(test)]
#[path = "../../tests/unit/settings/application_contract_tests.rs"]
mod application_contract_tests;
#[path = "application/apply.rs"]
mod application_apply;
#[path = "application/validation.rs"]
mod application_validation;

mod apply;
mod combat_apply;
mod patches;
mod profile_types;
#[cfg(test)]
#[path = "../../tests/unit/settings/tests.rs"]
mod settings_tests;
mod types;

#[path = "universal/apply.rs"]
mod universal_apply;
#[path = "universal/targeting.rs"]
mod universal_targeting;
#[path = "universal/legacy/apply.rs"]
mod universal_apply_legacy;
#[path = "universal/legacy/aimbot.rs"]
mod universal_legacy_aimbot;
#[path = "universal/runtime.rs"]
mod universal_apply_runtime;
#[path = "universal/legacy/types.rs"]
mod universal_legacy_types;
#[path = "universal/patches.rs"]
mod universal_patches;
#[path = "universal/combat_v2_patches.rs"]
mod universal_combat_v2_patches;
#[path = "universal/prediction_types.rs"]
mod universal_prediction_types;
#[path = "universal/types.rs"]
mod universal_types;
#[path = "universal/visuals.rs"]
mod universal_visual_apply;

mod validate;
mod violence_district_types;

pub(crate) use application_types::*;
pub(crate) use application_patches::*;
pub(crate) use application_preferences::*;

use combat_apply::*;
pub(crate) use patches::*;
pub(crate) use profile_types::*;
pub(crate) use types::*;

use universal_apply_legacy::*;
pub(crate) use universal_legacy_types::*;
pub(crate) use universal_patches::*;
pub(crate) use universal_combat_v2_patches::*;
pub(crate) use universal_prediction_types::*;
pub(crate) use universal_types::*;

use validate::*;
pub(crate) use violence_district_types::*;
