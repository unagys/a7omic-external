use super::*;

mod aim;
mod combat_control_types;
mod combat_control_update;
mod intent;
mod silent;
mod silent_update;
mod trigger;

#[cfg(test)]
pub(in crate::games::universal::engine) use aim::{smooth_axis_factor, smooth_axis_factor_dt};
pub(crate) use combat_control_types::CameraAccess;
#[cfg(test)]
pub use combat_control_types::CombatShadowDiffDto;
pub use combat_control_types::{
    CombatShadowReason, ControlIntentDto, UniversalActivity, UniversalEngine, UniversalStateDto,
    ViewportSampleDto, WorldSnapshotDto,
};
use intent::*;
pub(crate) use silent::SilentTransaction;
#[cfg(test)]
pub(in crate::games::universal::engine) use silent::{
    redirect_point, restore_retry_allowed, silent_identity_matches,
};
