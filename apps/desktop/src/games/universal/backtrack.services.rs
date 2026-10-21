use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::games::esp::projected_avatar_bounds;
use crate::process::WindowBounds;
use crate::services::players::{PlayerKey, PlayerSnapshot as PlayerData};
use crate::settings::UniversalBacktrackSettings;
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::render::parse_color;
use crate::shared::shared_math::{Mat4, Vec3};
use crate::shared::time::unix_ms;

const __history_margin: u64 = 500;
const __history_limit: usize = 512;
const __sample_interval_ms: u64 = 4;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct BacktrackStateDto {
    pub status: String,
    pub tracked_players: usize,
    pub historical_players: usize,
    pub requested_age_ms: u64,
    pub selected_age_ms: Option<u64>,
    pub updated_at_ms: u64,
}

#[derive(Clone)]
struct PoseSample {
    sampled_at_ms: u64,
    sequence: u64,
    player: PlayerData,
}

#[derive(Default)]
pub(crate) struct Backtrack {
    histories: HashMap<PlayerKey, VecDeque<PoseSample>>,
    latched: HashMap<PlayerKey, PoseSample>,
    render_players: Arc<[PlayerData]>,
    last_latch: Option<Instant>,
    pub(crate) state: BacktrackStateDto,
}

impl Backtrack {
    pub(crate) fn update(
        &mut self,
        players: &[PlayerData],
        local_position: Vec3,
        settings: &UniversalBacktrackSettings,
        active: bool,
        now: Instant,
    ) -> Option<Arc<[PlayerData]>> {

        let now_ms = unix_ms();

        if !settings.binding.enabled {

            self.clear();
            self.state = BacktrackStateDto {
                status: "disabled".to_string(),
                requested_age_ms: settings.interval_ms.into(),
                updated_at_ms: now_ms,
                ..Default::default()
            };
            return None;

        }
        self.sample(players, settings.interval_ms.into(), now_ms);

        if !active {

            self.clear_selection();
            self.state = BacktrackStateDto {
                status: if self.ready(settings.interval_ms.into(), now_ms) {
                    "ready"
                } else {
                    "warming_up"
                }
                .to_string(),
                tracked_players: self.histories.len(),
                requested_age_ms: settings.interval_ms.into(),
                updated_at_ms: now_ms,
                ..Default::default()
            };
            return None;

        }

        let interval = Duration::from_millis(settings.interval_ms.into());
        let refresh = !settings.use_tick
            || self.last_latch.is_none_or(|previous| now.saturating_duration_since(previous) >= interval);
        if refresh {

            self.latch(settings.interval_ms.into(), now_ms);
            self.last_latch = Some(now);

        }

        let mut selected_ages = Vec::new();
        let mut render_players = Vec::new();
        let resolved = players
            .iter()
            .cloned()
            .map(|mut player| {

                let Some(sample) = self.latched.get(&player.key) else {
                    return player;
                };

                apply_pose(&mut player, &sample.player, local_position);
                selected_ages.push(now_ms.saturating_sub(sample.sampled_at_ms));
                render_players.push(player.clone());
                player

            })
            .collect::<Vec<_>>();
        self.render_players = Arc::from(render_players);
        self.state = BacktrackStateDto {
            status: if selected_ages.is_empty() {
                "warming_up"
            } else {
                "active"
            }
            .to_string(),
            tracked_players: self.histories.len(),
            historical_players: selected_ages.len(),
            requested_age_ms: settings.interval_ms.into(),
            selected_age_ms: selected_ages.into_iter().max(),
            updated_at_ms: now_ms,
        };

        (!self.latched.is_empty()).then(|| Arc::from(resolved))

    }

    fn sample(&mut self, players: &[PlayerData], requested_age_ms: u64, now_ms: u64) {

        let active = players
            .iter()
            .filter(|player| !player.control.profile_actor)
            .map(|player| player.key)
            .collect::<HashSet<_>>();

        self.histories.retain(|key, _| active.contains(key));
        self.latched.retain(|key, _| active.contains(key));
        for player in players.iter().filter(|player| !player.control.profile_actor) {

            let sampled_at_ms = if player.updated_at_ms == 0 {
                now_ms
            } else {
                player.updated_at_ms.min(now_ms)
            };
            let history = self.histories.entry(player.key).or_default();
            let duplicate = history
                .back()
                .is_some_and(|sample| {
                    sample.sequence == player.sequence && sample.sampled_at_ms == sampled_at_ms
                });
            let stale = history.back().is_some_and(|sample| sampled_at_ms < sample.sampled_at_ms);
            let replace = history.back().is_some_and(|sample| {
                sampled_at_ms / __sample_interval_ms == sample.sampled_at_ms / __sample_interval_ms
            });
            if !duplicate && !stale {

                if replace {
                    history.pop_back();
                }
                history.push_back(PoseSample {
                    sampled_at_ms,
                    sequence: player.sequence,
                    player: player.clone(),
                });

            }
            let cutoff = now_ms.saturating_sub(requested_age_ms + __history_margin);
            while history.len() > __history_limit || history.front().is_some_and(|sample| sample.sampled_at_ms < cutoff)
            {
                history.pop_front();
            }

        }

    }

    fn latch(&mut self, requested_age_ms: u64, now_ms: u64) {

        let target = now_ms.saturating_sub(requested_age_ms);

        self.latched.clear();
        for (key, history) in &self.histories {

            let sample = history.iter().rev().find(|sample| sample.sampled_at_ms <= target).cloned();
            if let Some(sample) = sample {
                self.latched.insert(*key, sample);
            }

        }

    }

    fn ready(&self, requested_age_ms: u64, now_ms: u64) -> bool {

        let target = now_ms.saturating_sub(requested_age_ms);

        self.histories
            .values()
            .any(|history| {
                history
                    .front()
                    .is_some_and(|sample| sample.sampled_at_ms <= target)
            })

    }

    fn clear_selection(&mut self) {

        self.latched.clear();
        self.render_players = Arc::from([]);
        self.last_latch = None;

    }

    pub(crate) fn clear(&mut self) {

        self.histories.clear();
        self.clear_selection();
        self.state = BacktrackStateDto::default();

    }

    pub(crate) fn draw(
        &self,
        frame: &mut RenderFrame,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalBacktrackSettings,
    ) {

        if !settings.binding.enabled || !settings.visualize || self.state.status != "active" {
            return;
        }
        let mut color = parse_color(&settings.color);

        color[3] = color[3].min(190);
        for player in self.render_players.iter() {

            let Some((min, max)) = projected_avatar_bounds(player, matrix, bounds) else {
                continue;
            };
            frame.commands.push(DrawCommand::Rect { min, max, color, thickness: 1.5 });

        }

    }
}

fn apply_pose(player: &mut PlayerData, historical: &PlayerData, local_position: Vec3) {

    player.position = historical.position;
    player.root_velocity = historical.root_velocity;
    player.parts.clone_from(&historical.parts);
    player.part_rotations.clone_from(&historical.part_rotations);
    player.part_sizes.clone_from(&historical.part_sizes);
    player.distance = historical.position.map_or(historical.distance, |position| {
        position.distance(local_position)
    });

}

#[cfg(test)]
#[path = "../../../tests/unit/games/universal/backtrack.services/inline_tests.rs"]
mod tests;
