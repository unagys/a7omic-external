#![allow(non_upper_case_globals)]

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use bytemuck::{Pod, Zeroable};
use parking_lot::{Condvar, Mutex};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

use crate::offsets;
use crate::platform::process_session::ResolvedAddresses;
use crate::process::TargetProcess;
use crate::sdk::{Instance, read_string};
use crate::settings::AppSettings;

use super::super::{EngineSession, PlayerData, string_error};
use crate::games::bladeball::ability_esp::{read_target_ability, read_target_readiness, refresh_ability_icons};
use crate::services::players::{PlayerKey, PlayerMotionRoster, PlayerMotionSample, PlayerPartMotion, SampleTime};

const part_names: &[&str] = &[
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
use roster::scan_players;
use workers::{MotionScan, MotionScanRequest, MotionSelection, PrimitiveMotion, RosterScan};
pub(crate) use workers::{MotionWorker, RosterWorker};

#[derive(Clone, Copy, Debug, Default)]
struct RosterScanOptions {
    ability_esp: bool,
    staff_detection: bool,
    weapons: bool,
    headless: bool,
}

impl RosterScanOptions {
    fn from_settings(settings: &AppSettings, avatar_enabled: bool) -> Self {

        Self {
            ability_esp: settings.esp.ability_esp,
            staff_detection: settings.application.preferences.behavior.staff_detection,
            weapons: settings.universal.esp.weapons,
            headless: settings.universal.avatar_visuals.headless && avatar_enabled,
        }

    }
}

impl EngineSession {
    pub(crate) fn set_player_sampling(&mut self, enabled: bool) {

        let changed = self.roster_worker.set_active(enabled);
        self.motion_worker.set_active(enabled);
        if !changed || enabled {
            return;
        }

        // paused consumers must not resurrect an old roster when they resume.
        self.services.players.clear(SampleTime::barrier(crate::shared::time::unix_ms()));
        self.local_position = Default::default();
        self.local_root_address = 0;
        self.local_character_address = 0;
        self.local_team = 0;
        self.local_head = None;
        self.head_error = None;
        self.ranked_player_names = None;
        self.clear_cursor_target();

    }

    #[cfg(test)]
    pub fn update_players(&mut self, settings: &AppSettings) -> Result<(), String> {

        let options = RosterScanOptions::from_settings(settings, true);
        let scan = scan_players(
            &self.process_session.process,
            &self.process_session.addresses,
            options,
            &mut roster::AvatarCache::default(),
        )?;

        self.apply_player_scan(scan)

    }

    pub fn request_player_scan(&self, settings: &AppSettings, avatar_enabled: bool) {

        let options = RosterScanOptions::from_settings(settings, avatar_enabled);
        self.roster_worker.request(self.process_session.addresses.clone(), options);

    }

    pub fn poll_player_scan(&mut self) -> Result<bool, String> {

        let Some(scan) = self.roster_worker.poll() else {
            return Ok(false);
        };
        if let Err(error) = scan.and_then(|scan| self.apply_player_scan(scan)) {

            self.suspend_target();
            self.services.players.clear(SampleTime::barrier(crate::shared::time::unix_ms()));
            self.local_position = Default::default();
            self.local_character_address = 0;
            self.local_root_address = 0;
            self.local_team = 0;
            self.local_head = None;
            self.head_error = Some(error.clone());
            self.ranked_player_names = None;

            return Err(error);

        }
        Ok(true)

    }

    fn apply_player_scan(&mut self, scan: RosterScan) -> Result<(), String> {

        if !self.services.players.roster_is_current(scan.sample_time) {
            return Ok(());
        }
        let owner_changed = (self.local_character_address, self.local_root_address)
            != (scan.local_character_address, scan.local_root_address);
        let local_generation = if owner_changed {
            self.local_generation.checked_add(1).ok_or("local player generation space exhausted")?
        } else {
            self.local_generation
        };
        self.services.players.commit_roster(scan.players, scan.sample_time)?;
        self.ranked_player_names = scan.player_names;
        self.local_head = scan.local_head;
        self.head_error = scan.head_error;

        if owner_changed {

            self.motion_worker.clear();
            self.local_position = Default::default();

        }
        self.local_position.sample(scan.local_position, scan.sample_time);
        self.local_root_address = scan.local_root_address;
        self.local_character_address = scan.local_character_address;
        self.local_generation = local_generation;
        self.local_team = scan.local_team;

        Ok(())

    }

    pub fn refresh_core_positions(&mut self) -> Result<(), String> {

        self.poll_motion()?;

        self.request_motion(self.motion_selection(false));

        Ok(())

    }

    pub fn refresh_positions(&mut self, full: bool) {

        self.request_motion(self.motion_selection(full));

    }

    fn motion_selection(&self, full: bool) -> MotionSelection {

        let now_ms = crate::shared::time::unix_ms();
        let full_target = self
            .combat
            .cursor_target()
            .filter(|target| {
                self.bladeball_debug_target
                    && target.projected
                    && now_ms.saturating_sub(target.sampled_at_ms) <= crate::games::bladeball::target::target_max_age_ms
            })
            .map(|target| {
                (
                    PlayerKey {
                        player_address: target.player_address,
                        generation: target.generation,
                    },
                    target.character_address,
                )
            });
        MotionSelection {
            locked: self.universal.locked_motion_parts(),
            full,
            full_target,
            full_marked: self.combat.dribble_motion(),
        }

    }

    fn poll_motion(&mut self) -> Result<(), String> {

        if let Some(scan) = self.motion_worker.poll() {

            let mut scan = match scan {

                Ok(scan) => scan,
                Err(error) => {

                    self.local_position = Default::default();
                    return Err(error);

                }

            };

            if scan.local_root_address != self.local_root_address || scan.local_generation != self.local_generation {
                for sample in &mut scan.samples {
                    sample.distance = None;
                }
            } else {
                self.local_position.sample(scan.local_position, scan.sample_time);
            }
            self.services.players.commit_motion(&scan.samples, scan.sample_time);

        }

        Ok(())

    }

    fn request_motion(&self, selection: MotionSelection) {

        self.motion_worker.request(MotionScanRequest {
            local_player_address: self.process_session.addresses.local_player,
            local_character_address: self.local_character_address,
            local_root_address: self.local_root_address,
            local_generation: self.local_generation,
            players: self.services.players.motion_snapshot(),
            selection,
        });

    }
}
