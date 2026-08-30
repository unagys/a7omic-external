#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use bytemuck::{Pod, Zeroable};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};

use crate::offsets;
use crate::platform::process_session::ResolvedAddresses;
use crate::process::TargetProcess;
use crate::sdk::{Instance, read_string};
use crate::settings::AppSettings;
use crate::shared::latest_slot::LatestSlot;
use crate::shared::time::unix_ms;

use super::super::{EngineSession, PlayerData, string_error};
use crate::services::players::{PlayerKey, PlayerMotionSample, PlayerRosterSnapshot};

mod avatar_parts;
mod motion;
mod roster;
mod workers;
pub(super) use avatar_parts::read_avatar_parts;
use motion::scan_motion;
use roster::scan_players;
use workers::{
    MotionPrimitiveCache, MotionScan, MotionScanRequest, MotionSelection, PrimitiveMotion,
    RosterScan,
};
pub(crate) use workers::{MotionWorker, RosterWorker};

impl EngineSession {
    pub fn request_player_scan(
        &self,
        settings: &AppSettings,
        enrichment: Option<crate::games::game_runtime::PlayerEnrichment>,
    ) {
        self.roster_worker.request(
            self.process_session.addresses.clone(),
            settings.clone(),
            enrichment,
        );
    }

    pub fn poll_player_scan(&mut self) -> Result<Option<PlayerRosterSnapshot>, String> {
        let Some(scan) = self.roster_worker.poll() else {
            return Ok(None);
        };
        let scan = match scan {
            Ok(scan) => scan,
            Err(error) => {
                self.services.players.fail(error.clone(), unix_ms());
                return Err(error);
            }
        };
        self.apply_player_scan(scan)?;
        Ok(Some(self.services.players.snapshot()))
    }

    fn apply_player_scan(&mut self, scan: RosterScan) -> Result<(), String> {
        self.local_preview = scan.local_preview;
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
            full: false,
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
