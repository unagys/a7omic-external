#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use bytemuck::{Pod, Zeroable};
use parking_lot::{Condvar, Mutex};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};

use crate::offsets;
use crate::platform::process_session::ResolvedAddresses;
use crate::process::TargetProcess;
use crate::sdk::{Instance, read_string};
use crate::settings::AppSettings;

use super::super::{EngineSession, PlayerData, string_error};
use crate::games::bladeball::ability_esp::{
    read_target_ability, read_target_readiness, refresh_ability_icons,
};
use crate::services::players::{PlayerKey, PlayerMotionSample, PlayerRosterSnapshot};

const __part_names: &[&str] = &[
    "Head",
    "HumanoidRootPart",
    "UpperTorso",
    "LowerTorso",
    "Torso",
    "LeftUpperArm",
    "LeftLowerArm",
    "LeftHand",
    "RightUpperArm",
    "RightLowerArm",
    "RightHand",
    "LeftUpperLeg",
    "LeftLowerLeg",
    "LeftFoot",
    "RightUpperLeg",
    "RightLowerLeg",
    "RightFoot",
    "Left Arm",
    "Right Arm",
    "Left Leg",
    "Right Leg",
];

mod motion;
mod roster;
mod workers;
use motion::scan_motion;
use roster::{scan_players, unix_ms};
use workers::{
    MotionPrimitiveCache, MotionScan, MotionScanRequest, MotionSelection, PrimitiveMotion,
    RosterScan,
};
pub(crate) use workers::{MotionWorker, RosterWorker};

impl EngineSession {
    #[cfg(test)]
    pub fn update_players(&mut self, settings: &AppSettings) -> Result<(), String> {
        let scan = scan_players(
            &self.process_session.process,
            &self.process_session.addresses,
            settings,
        )?;
        self.apply_player_scan(scan)
    }

    pub fn request_player_scan(&self, settings: &AppSettings) {
        self.roster_worker
            .request(self.process_session.addresses.clone(), settings.clone());
    }

    pub fn poll_player_scan(&mut self) -> Result<bool, String> {
        let Some(scan) = self.roster_worker.poll() else {
            return Ok(false);
        };
        self.apply_player_scan(scan?)?;
        Ok(true)
    }

    fn apply_player_scan(&mut self, scan: RosterScan) -> Result<(), String> {
        self.local_position = scan.local_position;
        self.local_root_address = scan.local_root_address;
        self.local_team = scan.local_team;
        self.services.players.commit_roster(scan.players, unix_ms())
    }

    pub fn refresh_core_positions(&mut self) {
        self.poll_motion();
        let locked = self.universal.locked_motion_parts();
        self.request_motion(MotionSelection {
            locked,
            full: self.bladeball_debug_target,
        });
    }

    pub fn refresh_positions(&mut self) {
        self.request_motion(MotionSelection {
            locked: None,
            full: true,
        });
    }

    fn poll_motion(&mut self) {
        if let Some(scan) = self.motion_worker.poll() {
            self.local_position = scan.local_position;
            self.services
                .players
                .commit_motion(&scan.samples, unix_ms());
        }
    }

    fn request_motion(&self, selection: MotionSelection) {
        self.motion_worker.request(MotionScanRequest {
            local_position: self.local_position,
            local_root_address: self.local_root_address,
            players: self.services.players.snapshot(),
            selection,
        });
    }
}
