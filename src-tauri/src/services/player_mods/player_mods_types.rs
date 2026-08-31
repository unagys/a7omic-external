#[derive(Clone, Copy, Debug, Default)]
pub struct MovementKeys {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerJumpMode {
    #[default]
    Disabled,
    Power,
    Height,
}

impl From<PlayerJump> for PlayerJumpMode {
    fn from(jump: PlayerJump) -> Self {
        match jump {
            PlayerJump::Disabled => Self::Disabled,
            PlayerJump::Power(_) => Self::Power,
            PlayerJump::Height(_) => Self::Height,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct PlayerModsStateDto {
    pub status: String,
    pub foreground: bool,
    pub requested_jump: PlayerJumpMode,
    pub jump_applied: bool,
    pub walkspeed_applied: bool,
    pub stun_applied: bool,
    pub fall_guard_ready: bool,
    pub jump_power_applied: bool,
    pub camera_fov_applied: bool,
    pub noclip_applied: bool,
    pub fly_applied: bool,
    pub spinbot_applied: bool,
    pub writes: u32,
    pub last_error: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Default)]
pub struct PlayerModsEngine {
    pub(super) previous_walkspeed: bool,
    pub(super) previous_jump: PlayerJump,
    pub(super) previous_stun: bool,
    pub(super) previous_fall_guard: bool,
    pub(super) previous_fov: bool,
    pub(super) previous_fly: bool,
    pub(super) previous_noclip: bool,
    pub(super) previous_spinbot: bool,
    pub(super) collision_originals: HashMap<usize, u8>,
    pub(super) walkspeed: ValueLease<f32>,
    pub(super) walkspeed_check: ValueLease<f32>,
    pub(super) use_jump_power: ValueLease<u8>,
    pub(super) jump_power: ValueLease<f32>,
    pub(super) jump_height: ValueLease<f32>,
    pub(super) platform_stand: ValueLease<u8>,
    pub(super) auto_rotate: ValueLease<u8>,
    pub(super) fall_guard: FallGuard,
    pub(super) camera_fov: ValueLease<f32>,
    pub(super) fly_velocity: ValueLease<Vec3>,
    pub(super) spin_rotation: ValueLease<Mat3>,
    pub(super) spin_initial: Option<Mat3>,
    pub(super) spin_started: Option<Instant>,
    pub(super) last_humanoid: usize,
    pub(super) last_camera: usize,
    pub(super) last_root_primitive: usize,
    pub(super) last_character: usize,
    pub(super) last_settings: PlayerModsSettings,
    pub(super) last_verify: Option<Instant>,
    pub(super) state: PlayerModsStateDto,
}
use std::collections::HashMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::services::value_lease::ValueLease;
use crate::settings::{PlayerJump, PlayerModsSettings};
use crate::shared::shared_math::{Mat3, Vec3};

use super::fall_guard::FallGuard;
