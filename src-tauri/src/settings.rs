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
#[path = "settings/core.services.rs"]
mod core_services;
#[path = "settings/__custom_npcs.rs"]
mod custom_npcs;
#[path = "settings/__custom_teams.rs"]
mod custom_teams;
mod profile_types;
mod settings_apply;
#[path = "settings/settings_tests.rs"]
#[cfg(test)]
mod settings_tests;
mod settings_types;
mod universal_apply;
mod universal_apply_legacy;
mod universal_apply_runtime;
mod universal_legacy_types;
mod universal_patches;
mod universal_types;
mod universal_visual_apply;
#[path = "settings/__vd_actions.rs"]
mod vd_actions;
#[cfg(test)]
#[path = "settings/__vd_aim_tests.rs"]
mod vd_aim_tests;
#[cfg(test)]
#[path = "settings/__vd_flashlight_tests.rs"]
mod vd_flashlight_tests;
#[path = "settings/__vd_radar.rs"]
mod vd_radar;
mod violence_district_apply;
mod violence_district_types;

pub(crate) use application_types::*;
pub(crate) use bladeball_combat_types::*;
pub(crate) use bladeball_profile_types::*;
pub(crate) use bladeball_types::*;
pub(crate) use core_services::{
    AppSettings, BoundFeaturePatch, PlayerModsPatch, SettingsPatch, apply_bound,
    validate_custom_fastflags, validate_fastflag_values,
};
use core_services::{set, set_color, validate_float, validate_key, validate_optional_key};
pub(crate) use custom_teams::normalize_custom_team_text;
pub(crate) use profile_types::*;
pub(crate) use settings_types::*;
use universal_apply_legacy::*;
pub(crate) use universal_legacy_types::*;
pub(crate) use universal_patches::*;
pub(crate) use universal_types::*;
pub(crate) use vd_actions::*;
pub(crate) use vd_radar::*;
pub(crate) use violence_district_types::*;
