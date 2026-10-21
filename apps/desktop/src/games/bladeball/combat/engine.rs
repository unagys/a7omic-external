mod auto_spam;
mod actions;
mod cps;
mod dispatch;
pub(super) use dispatch::{CameraContext, PendingCamera};
pub(super) mod pending;
pub(super) mod pending_parry;
mod revalidate;
mod update;

use super::*;
pub use super::input::CombatEngine;

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/combat/engine/tests.rs"]
mod tests;
