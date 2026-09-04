use std::collections::HashMap;

use crate::services::players::{
    PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldSnapshot};
use crate::settings::ViolenceDistrictAlertSettings;

use super::player_role::{ViolenceDistrictRole, detect_player_role};

const __PLAYER_MAX_GAP_MS: u64 = 1_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GeneratorState {
    Incomplete,
    Complete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GeneratorCompletedToken {
    pub(super) key: WorldEntityKey,
    pub(super) sequence: u64,
    pub(super) observed_at_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PlayerAlertToken {
    pub(super) key: PlayerKey,
    pub(super) sequence: u64,
    pub(super) observed_at_ms: u64,
}

#[derive(Default)]
struct NearbyState {
    local: Option<(PlayerKey, usize)>,
    ranges: Option<(f32, f32)>,
    killers: HashMap<PlayerKey, bool>,
    sequence: u64,
    updated_at_ms: u64,
    pending: Option<PlayerAlertToken>,
}

#[derive(Default)]
pub(super) struct AlertState {
    nearby: NearbyState,
    baseline_ready: bool,
    generators: HashMap<WorldEntityKey, GeneratorState>,
    last_sequence: u64,
    pending: Option<GeneratorCompletedToken>,
    survivor_baseline_ready: bool,
    survivors: HashMap<PlayerKey, bool>,
    last_player_sequence: u64,
    last_player_updated_at_ms: u64,
    pending_survivor: Option<PlayerAlertToken>,
}

impl AlertState {
    pub(super) fn update_nearby(
        &mut self,
        settings: ViolenceDistrictAlertSettings,
        local: Option<&PlayerSnapshot>,
        roster: &PlayerRosterSnapshot,
        now_ms: u64,
    ) {
        let local = local.filter(|local| {
            detect_player_role(local) == ViolenceDistrictRole::Survivor
                && local.key.player_address != 0
                && local.key.generation != 0
                && local.character_address != 0
                && local.health.is_finite()
                && local.health > 0.0
                && fresh_time(local.updated_at_ms, now_ms)
        });
        if !settings.killer_nearby
            || local.is_none()
            || !settings.killer_nearby_range.is_finite()
            || !(1.0..=1_000.0).contains(&settings.killer_nearby_range)
            || !settings.killer_nearby_rearm_range.is_finite()
            || !(settings.killer_nearby_range..=1_000.0)
                .contains(&settings.killer_nearby_rearm_range)
            || !matches!(
                roster.status,
                PlayerRosterStatus::Ready | PlayerRosterStatus::Empty
            )
            || roster.sequence == 0
            || !fresh_time(roster.updated_at_ms, now_ms)
        {
            self.clear_nearby();
            return;
        }
        let local = local.unwrap();
        let identity = (local.key, local.character_address);
        let ranges = (
            settings.killer_nearby_range,
            settings.killer_nearby_rearm_range,
        );
        let state = &mut self.nearby;
        if state.local != Some(identity)
            || state.ranges != Some(ranges)
            || roster.sequence < state.sequence
            || roster.updated_at_ms < state.updated_at_ms
            || (state.updated_at_ms != 0
                && roster.updated_at_ms - state.updated_at_ms > __PLAYER_MAX_GAP_MS)
        {
            *state = NearbyState::default();
            state.local = Some(identity);
            state.ranges = Some(ranges);
        }
        if roster.sequence == state.sequence {
            if roster.updated_at_ms != state.updated_at_ms {
                *state = NearbyState::default();
            }
            return;
        }

        let previous = std::mem::take(&mut state.killers);
        let mut next = HashMap::with_capacity(previous.len());
        let mut entered: Option<PlayerKey> = None;
        for killer in roster.players.iter().filter(|player| {
            detect_player_role(player) == ViolenceDistrictRole::Killer
                && player.key.player_address != 0
                && player.key.generation != 0
                && player.character_address != 0
                && player.distance.is_finite()
                && player.distance >= 0.0
        }) {
            let inside = match previous.get(&killer.key) {
                Some(true) => killer.distance < ranges.1,
                _ => killer.distance <= ranges.0,
            };
            if previous.get(&killer.key) == Some(&false) && inside {
                if entered.is_none_or(|key| {
                    (killer.key.player_address, killer.key.generation)
                        < (key.player_address, key.generation)
                }) {
                    entered = Some(killer.key);
                }
            }
            next.insert(killer.key, inside);
        }
        if state
            .pending
            .is_some_and(|token| next.get(&token.key) != Some(&true))
        {
            state.pending = None;
        }
        if state.pending.is_none() {
            state.pending = entered.map(|key| PlayerAlertToken {
                key,
                sequence: roster.sequence,
                observed_at_ms: roster.updated_at_ms,
            });
        }
        state.killers = next;
        state.sequence = roster.sequence;
        state.updated_at_ms = roster.updated_at_ms;
    }

    pub(super) fn clear_nearby(&mut self) {
        self.nearby = NearbyState::default();
    }

    pub(super) fn take_killer_nearby(&mut self) -> Option<PlayerAlertToken> {
        self.nearby.pending.take()
    }

    pub(super) fn update(
        &mut self,
        settings: ViolenceDistrictAlertSettings,
        world: &WorldSnapshot,
        now_ms: u64,
    ) {
        if !settings.generator_completed {
            self.clear_generators();
            return;
        }
        if world.sequence < self.last_sequence {
            self.clear_generators();
            return;
        }
        if world.sequence == self.last_sequence {
            if !snapshot_is_fresh(world, now_ms) {
                self.invalidate_generators();
            }
            return;
        }

        self.last_sequence = world.sequence;
        if !snapshot_is_fresh(world, now_ms) {
            self.invalidate_generators();
            return;
        }

        let previous = std::mem::take(&mut self.generators);
        let mut next = HashMap::with_capacity(previous.len().max(world.entities.len()));
        let mut completed = None;

        for entity in world.entities.iter() {
            if entity.kind != WorldEntityKind::Generator {
                continue;
            }
            let Some(progress) = entity.generator_progress else {
                continue;
            };
            if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
                continue;
            }

            let old = previous.get(&entity.key).copied();
            let state = if progress == 1.0 {
                if self.baseline_ready && old == Some(GeneratorState::Incomplete) {
                    completed = Some(completed.map_or(entity.key, |key: WorldEntityKey| {
                        if (key.address, key.generation)
                            <= (entity.key.address, entity.key.generation)
                        {
                            key
                        } else {
                            entity.key
                        }
                    }));
                }
                GeneratorState::Complete
            } else if old == Some(GeneratorState::Complete) {
                GeneratorState::Complete
            } else {
                GeneratorState::Incomplete
            };
            next.insert(entity.key, state);
        }

        self.generators = next;
        self.baseline_ready = true;
        if self.pending.is_some_and(|token| {
            token.sequence > world.sequence
                || token.observed_at_ms > world.updated_at_ms
                || self.generators.get(&token.key) != Some(&GeneratorState::Complete)
        }) {
            self.pending = None;
        }
        if self.pending.is_none() {
            if let Some(key) = completed {
                self.pending = Some(GeneratorCompletedToken {
                    key,
                    sequence: world.sequence,
                    observed_at_ms: world.updated_at_ms,
                });
            }
        }
    }

    pub(super) fn update_players(
        &mut self,
        settings: ViolenceDistrictAlertSettings,
        roster: &PlayerRosterSnapshot,
    ) {
        if !settings.survivor_downed {
            self.clear_survivors();
            return;
        }
        if roster.status != PlayerRosterStatus::Ready
            || roster.sequence == 0
            || roster.updated_at_ms == 0
        {
            self.clear_survivors();
            return;
        }
        if roster.sequence < self.last_player_sequence
            || roster.updated_at_ms < self.last_player_updated_at_ms
        {
            self.clear_survivors();
            return;
        }
        if roster.sequence == self.last_player_sequence {
            if roster.updated_at_ms != self.last_player_updated_at_ms {
                self.clear_survivors();
            }
            return;
        }
        if self.last_player_updated_at_ms != 0
            && roster.updated_at_ms - self.last_player_updated_at_ms > __PLAYER_MAX_GAP_MS
        {
            self.invalidate_survivors();
        }

        self.last_player_sequence = roster.sequence;
        self.last_player_updated_at_ms = roster.updated_at_ms;
        let previous = std::mem::take(&mut self.survivors);
        let mut next = HashMap::with_capacity(previous.len().max(roster.players.len()));
        let mut downed = None;

        for player in roster.players.iter() {
            if detect_player_role(player) != ViolenceDistrictRole::Survivor
                || player.life_state == PlayerLifeState::Unknown
            {
                continue;
            }
            let current = player.life_state == PlayerLifeState::Downed;
            if self.survivor_baseline_ready && previous.get(&player.key) == Some(&false) && current
            {
                downed = Some(downed.map_or(player.key, |key: PlayerKey| {
                    if (key.player_address, key.generation)
                        <= (player.key.player_address, player.key.generation)
                    {
                        key
                    } else {
                        player.key
                    }
                }));
            }
            next.insert(player.key, current);
        }

        self.survivors = next;
        self.survivor_baseline_ready = true;
        if self.pending_survivor.is_some_and(|token| {
            token.sequence > roster.sequence
                || token.observed_at_ms > roster.updated_at_ms
                || self.survivors.get(&token.key) != Some(&true)
        }) {
            self.pending_survivor = None;
        }
        if self.pending_survivor.is_none() {
            if let Some(key) = downed {
                self.pending_survivor = Some(PlayerAlertToken {
                    key,
                    sequence: roster.sequence,
                    observed_at_ms: roster.updated_at_ms,
                });
            }
        }
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn clear_generators(&mut self) {
        self.baseline_ready = false;
        self.generators.clear();
        self.last_sequence = 0;
        self.pending = None;
    }

    pub(super) fn clear_survivors(&mut self) {
        self.survivor_baseline_ready = false;
        self.survivors.clear();
        self.last_player_sequence = 0;
        self.last_player_updated_at_ms = 0;
        self.pending_survivor = None;
    }

    pub(super) fn take_generator_completed(&mut self) -> Option<GeneratorCompletedToken> {
        self.pending.take()
    }

    pub(super) fn take_survivor_downed(&mut self) -> Option<PlayerAlertToken> {
        self.pending_survivor.take()
    }

    fn invalidate_generators(&mut self) {
        self.baseline_ready = false;
        self.generators.clear();
        self.pending = None;
    }

    fn invalidate_survivors(&mut self) {
        self.survivor_baseline_ready = false;
        self.survivors.clear();
        self.pending_survivor = None;
    }
}

fn fresh_time(updated_at_ms: u64, now_ms: u64) -> bool {
    updated_at_ms != 0 && updated_at_ms <= now_ms && now_ms - updated_at_ms <= __PLAYER_MAX_GAP_MS
}

pub(super) fn snapshot_is_fresh(world: &WorldSnapshot, now_ms: u64) -> bool {
    world.fresh(now_ms)
}
