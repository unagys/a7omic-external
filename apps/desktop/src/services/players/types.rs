use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::shared::math::{Mat3, Vec3};

#[allow(non_upper_case_globals)]
static next_sample_id: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SampleTime {
    pub(crate) id: u64,
    pub(crate) at: Instant,
    pub(crate) unix_ms: u64,
}

impl SampleTime {
    pub(crate) fn capture() -> Result<Self, String> {

        Self::capture_from(&next_sample_id)

    }

    fn capture_from(clock: &AtomicU64) -> Result<Self, String> {

        // this counter orders capture starts, not publication or wall-clock time.
        let previous = clock
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| value.checked_add(1))
            .map_err(|_| "player capture sequence space exhausted")?;

        let id = previous + 1;
        let at = Instant::now();
        let unix_ms = crate::shared::time::unix_ms();

        Ok(Self { id, at, unix_ms })

    }

    pub(crate) fn barrier(unix_ms: u64) -> Self {

        let id = next_sample_id.load(Ordering::Relaxed);
        let at = Instant::now();

        Self { id, at, unix_ms }

    }
}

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

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlayerSnapshot {
    pub key: PlayerKey,
    pub user_id: Option<u64>,
    pub address: usize,
    pub character_address: usize,
    pub parts_generation: u64,

    pub name: String,
    pub display_name: String,
    pub teammate: bool,
    pub bot: bool,

    pub health: f32,
    pub max_health: f32,
    pub forcefield: bool,
    pub grounded: Option<bool>,
    pub visible: Option<bool>,
    pub part_visibility: HashMap<String, bool>,
    pub staff_signal: bool,

    pub equipped_ability: Option<String>,
    pub ability_ready: bool,
    pub parry_ready: bool,
    pub equipped_tool: Option<String>,

    pub distance: Option<f32>,
    pub position: Option<Vec3>,
    pub root_velocity: Option<Vec3>,

    pub parts: HashMap<String, Vec3>,
    pub part_addresses: HashMap<String, usize>,
    pub part_rotations: HashMap<String, Mat3>,
    pub part_sizes: HashMap<String, Vec3>,

    pub updated_at_ms: u64,
    pub sample_time: Option<SampleTime>,
    pub sequence: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PlayerPartMotion {
    pub position: Option<Vec3>,
    pub rotation: Option<Mat3>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlayerMotionSample {
    pub key: PlayerKey,
    pub character_address: usize,
    pub parts_generation: u64,

    pub position: Option<Vec3>,
    pub root_velocity: Option<Vec3>,
    pub distance: Option<f32>,

    // absent entries were not selected; selected entries retain failed reads as none.
    pub parts: HashMap<String, PlayerPartMotion>,
    pub rotations_requested: bool,
}

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub(crate) struct PlayerRosterSnapshot {
    pub sequence: u64,
    pub updated_at_ms: u64,
    pub sample_time: Option<SampleTime>,
    pub players: Arc<[PlayerSnapshot]>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlayerMotionTarget {
    pub key: PlayerKey,
    pub character_address: usize,
    pub parts_generation: u64,
    pub bot: bool,
    pub part_addresses: HashMap<String, usize>,
}

impl From<&PlayerSnapshot> for PlayerMotionTarget {
    fn from(player: &PlayerSnapshot) -> Self {

        Self {
            key: player.key,
            character_address: player.character_address,
            parts_generation: player.parts_generation,
            bot: player.bot,
            part_addresses: player.part_addresses.clone(),
        }

    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PlayerMotionRoster {
    pub players: Arc<[PlayerMotionTarget]>,
}

#[cfg(test)]
#[path = "../../../tests/unit/services/players/sample_time.rs"]
mod sample_time_tests;
