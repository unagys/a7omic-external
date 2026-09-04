use std::collections::HashMap;
use std::sync::Arc;

use crate::shared::shared_math::{Mat3, Vec3};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub(crate) struct PlayerKey {
    pub player_address: usize,
    pub generation: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlayerIdentity {
    pub name: String,
    pub display_name: String,
    pub bot: bool,
    pub staff_signal: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PlayerHealth {
    pub current: f32,
    pub maximum: f32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PlayerLifeState {
    Alive,
    Injured,
    Downed,
    Carried,
    Hooked,
    #[default]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlayerSnapshot {
    pub key: PlayerKey,
    pub user_id: Option<u64>,
    pub address: usize,
    pub character_address: usize,
    pub name: String,
    pub display_name: String,
    pub team_name: Option<String>,
    pub teammate: bool,
    pub bot: bool,
    pub health: f32,
    pub max_health: f32,
    pub life_state: PlayerLifeState,
    pub forcefield: bool,
    pub grounded: Option<bool>,
    pub visible: Option<bool>,
    pub part_visibility: HashMap<String, bool>,
    pub staff_signal: bool,
    pub equipped_ability: Option<String>,
    pub equipped_tool: Option<String>,
    pub distance: f32,
    pub position: Option<Vec3>,
    pub root_velocity: Option<Vec3>,
    pub parts: HashMap<String, Vec3>,
    pub part_addresses: HashMap<String, usize>,
    pub part_rotations: HashMap<String, Mat3>,
    pub part_sizes: HashMap<String, Vec3>,
    pub state_updated_at_ms: u64,
    pub updated_at_ms: u64,
    pub sequence: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlayerMotionSample {
    pub player_address: usize,
    pub character_address: usize,
    pub position: Option<Vec3>,
    pub root_velocity: Option<Vec3>,
    pub distance: f32,
    pub health: f32,
    pub max_health: f32,
    pub forcefield: bool,
    pub grounded: Option<bool>,
    pub full_pose: bool,
    pub parts: HashMap<String, Vec3>,
    pub part_rotations: HashMap<String, Mat3>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PlayerRosterStatus {
    #[default]
    Loading,
    Ready,
    Empty,
    Stale,
    Error,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PlayerRosterSnapshot {
    pub sequence: u64,
    pub updated_at_ms: u64,
    pub status: PlayerRosterStatus,
    pub error: Option<String>,
    pub players: Arc<[PlayerSnapshot]>,
}
