use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[cfg(test)]
use std::time::Duration;

use serde::{Deserialize, Serialize};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use crate::diagnostics::WorkspaceSnapshot;
use crate::games::bladeball::auto_parry::BallTelemetryDto;
use crate::offsets;
use crate::shared::math::Vec3;

pub(crate) trait RecorderSource {
    fn scan_workspace(&self) -> Result<WorkspaceSnapshot, String>;
    fn target_pid(&self) -> u32;
    fn target_path(&self) -> String;
    fn target_version(&self) -> String;
}

const __MAX_ANALYSIS_SAMPLES: usize = 250_000;
const __DEATH_CONTEXT_MS: u64 = 3_000;
const __DEATH_CONFIRM_MS: u64 = 60;
const __ALIVE_PROOF_MS: u64 = 250;
const __DISK_FLUSH_MS: u64 = 250;
const __DISK_SYNC_MS: u64 = 1_000;
const __INPUTS: &[(u16, &str)] = &[
    (0x01, "primary_action"),
    (0x02, "secondary_action"),
    (0x20, "jump"),
    (0x31, "slot_1"),
    (0x32, "slot_2"),
    (0x33, "slot_3"),
    (0x34, "slot_4"),
    (0x41, "move_left"),
    (0x44, "move_right"),
    (0x45, "ability_e"),
    (0x46, "parry"),
    (0x51, "ability_q"),
    (0x52, "ability_r"),
    (0x53, "move_back"),
    (0x57, "move_forward"),
];

mod analysis;
mod death;
mod engine;
#[cfg(test)]
mod tests;
mod types;
mod writer;

use analysis::*;
use death::*;
use types::*;
pub use types::{
    AbilityContextDto, GameplayRecorder, LearnedProfileDto, RecorderStateDto, RecorderStatus,
    SpeedBandDto,
};
pub(crate) use types::{RecorderPlayerDto, RecorderWorldDto};
use writer::*;
