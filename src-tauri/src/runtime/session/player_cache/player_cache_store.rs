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
use workers::{MotionPrimitiveCache, MotionScan, MotionScanRequest, MotionSelection, RosterScan};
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
        let RosterScan {
            sampled_at_ms,
            local_preview,
            local_position,
            local_root_address,
            local_team,
            players,
        } = scan;
        self.services
            .players
            .commit_roster(players, sampled_at_ms)?;
        self.services
            .players
            .commit_local(local_preview, sampled_at_ms);
        self.local_preview = self.services.players.local();
        if let Some(position) = local_position {
            if self.local_root_address != local_root_address
                || sampled_at_ms >= self.local_position_updated_at_ms
            {
                self.local_position = position;
                self.local_position_updated_at_ms = sampled_at_ms;
            }
        } else {
            self.local_position = Default::default();
            self.local_position_updated_at_ms = 0;
        }
        self.local_root_address = local_root_address;
        self.local_team = local_team;
        Ok(())
    }

    pub fn refresh_player_motion(&mut self, full: bool) {
        self.poll_motion();
        let locked = self.universal.locked_motion_parts();
        self.request_motion(MotionSelection { locked, full });
    }

    fn poll_motion(&mut self) {
        if let Some(scan) = self.motion_worker.poll() {
            let Some(local_position) = scan.local_position else {
                self.local_position_updated_at_ms = 0;
                return;
            };
            if let Some(key) = scan.local_key {
                if let Some(sample) = scan
                    .samples
                    .iter()
                    .find(|sample| sample.player_address == key.player_address)
                    && self
                        .services
                        .players
                        .commit_local_motion(key, sample, scan.updated_at_ms)
                {
                    self.local_preview = self.services.players.local();
                }
            }
            self.local_position = local_position;
            self.local_position_updated_at_ms = scan.updated_at_ms;
            self.services
                .players
                .commit_motion(&scan.samples, scan.updated_at_ms);
        }
    }

    fn request_motion(&self, selection: MotionSelection) {
        self.motion_worker.request(MotionScanRequest {
            local_root_address: self.local_root_address,
            local_player: self.services.players.local_snapshot(),
            players: self.services.players.snapshot(),
            selection,
        });
    }
}
