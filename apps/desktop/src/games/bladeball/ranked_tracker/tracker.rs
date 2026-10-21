#![allow(non_upper_case_globals)]

use serde::{Deserialize, Serialize};

use crate::settings::RankedTrackerSettings;

mod webhook;
use webhook::WebhookWorker;

pub const blade_ball_universe_id: u64 = 4_777_817_887;
pub const ranked_lobby_place_id: u64 = 14_915_220_621;
pub const ranked_match_place_id: u64 = 15_264_892_126;
const required_stable_samples: u16 = 6;
const max_wait_samples: u16 = 30;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RankedPhase {
    #[default]
    Unavailable,
    Unsupported,
    Lobby,
    Match,
}

#[derive(Clone, Debug, Default)]
pub struct RankedSnapshot {
    pub universe_id: u64,
    pub place_id: u64,
    pub selected_game: i32,
    pub data_ready: bool,
    pub game_loaded: bool,
    pub display_name: String,
    pub elo: Option<i32>,
    pub player_names: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct RankedTrackerStateDto {
    pub phase: RankedPhase,
    pub universe_id: u64,
    pub place_id: u64,
    pub selected_game: i32,
    pub game_loaded: bool,
    pub display_name: String,
    pub elo_status: String,
    pub elo_before: Option<i32>,
    pub elo_after: Option<i32>,
    pub elo_delta: Option<i32>,
    pub player_count: usize,
    pub stable_samples: u16,
    pub match_samples: u16,
    pub webhook_status: String,
    pub last_event: Option<String>,
    pub last_error: Option<String>,
    pub updated_at_ms: u64,
}

pub struct RankedTrackerEngine {
    previous_phase: RankedPhase,
    previous_place_id: u64,
    display_name: String,
    elo_before: Option<i32>,
    match_players: Vec<String>,
    previous_player_count: usize,
    stable_samples: u16,
    match_samples: u16,
    roster_announced: bool,
    next_event_id: u64,
    pending_webhook_id: Option<u64>,
    worker: WebhookWorker,
    state: RankedTrackerStateDto,
}

impl Default for RankedTrackerEngine {
    fn default() -> Self {

        Self {
            previous_phase: RankedPhase::Unavailable,
            previous_place_id: 0,
            display_name: String::new(),
            elo_before: None,
            match_players: Vec::new(),
            previous_player_count: 0,
            stable_samples: 0,
            match_samples: 0,
            roster_announced: false,
            next_event_id: 1,
            pending_webhook_id: None,
            worker: WebhookWorker::new(),
            state: RankedTrackerStateDto::default(),
        }

    }
}

impl RankedTrackerEngine {
    pub(crate) fn sample_failed(&mut self, settings: &RankedTrackerSettings) -> RankedTrackerStateDto {

        self.poll_webhook();
        self.state.phase = RankedPhase::Unavailable;
        self.state.game_loaded = false;
        self.state.player_count = 0;
        self.state.elo_status = "unavailable".to_string();
        self.state.updated_at_ms = unix_ms();
        if !settings.enabled {

            self.state.webhook_status = "disabled".to_string();
            self.previous_phase = RankedPhase::Unavailable;

        } else if settings.webhook_url.is_empty() && self.pending_webhook_id.is_none() {
            self.state.webhook_status = "not_configured".to_string();
        }
        self.state.clone()

    }

    pub fn tick(&mut self, snapshot: RankedSnapshot, settings: &RankedTrackerSettings) -> RankedTrackerStateDto {

        self.poll_webhook();
        let phase = classify(&snapshot);
        self.state.phase = phase;
        self.state.universe_id = snapshot.universe_id;
        self.state.place_id = snapshot.place_id;
        self.state.selected_game = snapshot.selected_game;
        self.state.game_loaded = snapshot.game_loaded;
        self.state.player_count = snapshot.player_names.len();
        self.state.elo_status = if snapshot.elo.is_some() {
            "available".to_string()
        } else {
            "unavailable".to_string()
        };
        self.state.updated_at_ms = unix_ms();
        if !settings.enabled {

            self.state.webhook_status = "disabled".to_string();
            self.previous_place_id = snapshot.place_id;
            self.previous_phase = phase;
            return self.state.clone();

        }

        match phase {

            RankedPhase::Lobby => {

                let completed_match = self.previous_phase == RankedPhase::Match;
                if completed_match {
                    self.finish_match(&snapshot, settings);
                }
                self.capture_lobby(&snapshot, settings, !completed_match);

            }
            RankedPhase::Match => {

                if self.previous_phase != RankedPhase::Match {
                    self.begin_match(&snapshot, settings);
                }
                self.observe_match(&snapshot, settings);

            }
            RankedPhase::Unavailable | RankedPhase::Unsupported => {
                if self.previous_phase == RankedPhase::Match {
                    self.finish_match(&snapshot, settings);
                }
            }

        }
        self.state.display_name = self.display_name.clone();
        self.state.elo_before = self.elo_before;
        self.state.stable_samples = self.stable_samples;
        self.state.match_samples = self.match_samples;
        if settings.webhook_url.is_empty() && self.pending_webhook_id.is_none() {
            self.state.webhook_status = "not_configured".to_string();
        }
        self.previous_place_id = snapshot.place_id;
        self.previous_phase = phase;
        self.state.clone()

    }

    fn capture_lobby(&mut self, snapshot: &RankedSnapshot, settings: &RankedTrackerSettings, announce: bool) {

        if !snapshot.display_name.is_empty() {
            self.display_name = snapshot.display_name.clone();
        }
        if snapshot.elo.is_some() {
            self.elo_before = snapshot.elo;
        }
        if announce && self.previous_phase != RankedPhase::Lobby {
            self.emit("lobby_captured", snapshot.player_names.clone(), None, settings);
        }

    }

    fn begin_match(&mut self, snapshot: &RankedSnapshot, settings: &RankedTrackerSettings) {

        self.match_players = snapshot.player_names.clone();
        self.previous_player_count = snapshot.player_names.len();
        self.stable_samples = 0;
        self.match_samples = 0;
        self.roster_announced = false;
        self.emit("match_started", self.match_players.clone(), None, settings);

    }

    fn observe_match(&mut self, snapshot: &RankedSnapshot, settings: &RankedTrackerSettings) {

        self.match_samples = self.match_samples.saturating_add(1);
        if snapshot.player_names.len() == self.previous_player_count {
            self.stable_samples = self.stable_samples.saturating_add(1);
        } else {

            self.previous_player_count = snapshot.player_names.len();
            self.stable_samples = 0;

        }
        self.match_players = snapshot.player_names.clone();
        if !self.roster_announced
            && self.stable_samples >= required_stable_samples
            && self.match_samples >= max_wait_samples
        {

            self.roster_announced = true;
            self.emit("match_roster_stable", self.match_players.clone(), None, settings);

        }

    }

    fn finish_match(&mut self, snapshot: &RankedSnapshot, settings: &RankedTrackerSettings) {

        let after = snapshot.elo;
        let delta = self.elo_before.zip(after).map(|(before, after)| after - before);
        self.state.elo_after = after;
        self.state.elo_delta = delta;
        self.emit("match_completed", self.match_players.clone(), after, settings);
        if after.is_some() {
            self.elo_before = after;
        }
        self.match_players.clear();
        self.previous_player_count = 0;
        self.stable_samples = 0;
        self.match_samples = 0;
        self.roster_announced = false;

    }
}

pub fn classify(snapshot: &RankedSnapshot) -> RankedPhase {

    if snapshot.universe_id != blade_ball_universe_id || snapshot.selected_game != 0 {
        return RankedPhase::Unsupported;
    }
    if !snapshot.data_ready || !snapshot.game_loaded {
        return RankedPhase::Unavailable;
    }
    match snapshot.place_id {

        place_id if place_id == ranked_lobby_place_id => RankedPhase::Lobby,
        place_id if place_id == ranked_match_place_id => RankedPhase::Match,
        _ => RankedPhase::Unsupported,

    }

}

#[path = "format.rs"]
mod format;
use format::*;

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/ranked_tracker/tests.rs"]
mod tracker_tests;
