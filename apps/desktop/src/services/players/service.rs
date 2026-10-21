use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::services::signal::Signal;

use super::*;

mod motion;

#[derive(Default)]
pub(crate) struct PlayerService {
    indices: HashMap<usize, usize>,
    generation: u64,
    sequence: u64,
    roster_capture_id: u64,
    snapshot: PlayerRosterSnapshot,
    motion: PlayerMotionRoster,

    pub on_player_added: Signal<PlayerAdded>,
    pub on_player_removed: Signal<PlayerRemoved>,
    pub on_player_character_changed: Signal<PlayerCharacterChanged>,

    pub on_player_position_moved: Signal<PlayerPositionMoved>,
    pub on_player_velocity_changed: Signal<PlayerVelocityChanged>,

    pub on_player_health_changed: Signal<PlayerHealthChanged>,
    pub on_player_team_changed: Signal<PlayerTeamChanged>,
    pub on_player_tool_changed: Signal<PlayerToolChanged>,
    pub on_player_ability_changed: Signal<PlayerAbilityChanged>,
    pub on_player_forcefield_changed: Signal<PlayerForcefieldChanged>,
    pub on_player_identity_changed: Signal<PlayerIdentityChanged>,

    pub on_snapshot_updated: Signal<PlayerSnapshotUpdated>,
}

impl PlayerService {
    pub(crate) fn snapshot(&self) -> PlayerRosterSnapshot {

        self.snapshot.clone()

    }

    pub(crate) fn motion_snapshot(&self) -> PlayerMotionRoster {

        self.motion.clone()

    }

    pub(crate) fn roster_is_current(&self, sample_time: SampleTime) -> bool {

        sample_time.id > self.roster_capture_id

    }

    pub(crate) fn clear(&mut self, sample_time: SampleTime) {

        self.roster_capture_id = self.roster_capture_id.max(sample_time.id);
        let updated_at_ms = sample_time.unix_ms;

        if self.indices.is_empty() {
            return;
        }

        self.sequence = self.sequence.wrapping_add(1);
        let sequence = self.sequence;
        let removed = std::mem::take(&mut self.snapshot.players);
        self.motion = PlayerMotionRoster::default();
        self.indices.clear();

        for player in removed.iter() {
            self.on_player_removed.emit(&PlayerRemoved { player: player.clone(), updated_at_ms, sequence });
        }

        self.publish(updated_at_ms);

    }

    pub(crate) fn commit_roster(&mut self, mut players: Vec<PlayerSnapshot>, sample: SampleTime) -> Result<(), String> {

        let seen = validate_roster(&players)?;

        if !self.roster_is_current(sample) {
            return Ok(());
        }

        let new_generation = players.iter().any(|player| {

            let previous = self.indices.get(&player.key.player_address).map(|&slot| &self.snapshot.players[slot]);
            previous.is_none_or(|previous| {
                previous.character_address != player.character_address
                    || previous.part_addresses != player.part_addresses
            })

        });
        let motion_changed = new_generation
            || players.len() != self.motion.players.len()
            || players.iter().any(|player| {
                self.indices
                    .get(&player.key.player_address)
                    .is_some_and(|&slot| self.snapshot.players[slot].bot != player.bot)
            });
        if new_generation {
            // one checked epoch covers discovery changes without retaining removed-address tombstones.
            self.generation = self.generation.checked_add(1).ok_or("player generation space exhausted")?;
        }

        self.roster_capture_id = sample.id;
        let updated_at_ms = sample.unix_ms;
        self.sequence = self.sequence.wrapping_add(1);
        let sequence = self.sequence;

        for player in self.snapshot.players.iter().filter(|player| !seen.contains(&player.key.player_address)) {
            self.on_player_removed.emit(&PlayerRemoved { player: player.clone(), updated_at_ms, sequence });
        }

        for player in &mut players {
            self.commit_player(player, sample, sequence);
        }

        if seen.len() == self.indices.len() && seen.iter().all(|address| self.indices.contains_key(address)) {
            // validated membership makes the old slot map a permutation of this roster.
            for slot in 0..players.len() {
                loop {

                    let destination = self.indices[&players[slot].key.player_address];
                    if destination == slot {
                        break;
                    }
                    players.swap(slot, destination);

                }
            }
        } else {

            players.sort_unstable_by_key(|player| player.key.player_address);
            self.indices.clear();
            self.indices
                .extend(players.iter().enumerate().map(|(slot, player)| (player.key.player_address, slot)));

        }

        // motion requests retain addresses, so they cannot force a copy of every live pose and metadata map.
        if motion_changed {
            self.motion.players = players.iter().map(PlayerMotionTarget::from).collect::<Vec<_>>().into();
        }
        self.snapshot.players = Arc::from(players);
        self.publish(updated_at_ms);

        Ok(())

    }

    fn commit_player(&mut self, player: &mut PlayerSnapshot, sample_time: SampleTime, sequence: u64) {

        let updated_at_ms = sample_time.unix_ms;
        let address = player.key.player_address;
        let previous = self.indices.get(&address).map(|&slot| &self.snapshot.players[slot]);

        if let Some(previous) = previous.filter(|value| value.character_address == player.character_address) {
            player.key.generation = previous.key.generation;
        } else {
            player.key.generation = self.generation;
        }

        player.parts_generation = previous
            .filter(|value| value.character_address == player.character_address && value.part_addresses == player.part_addresses)
            .map_or(self.generation, |value| value.parts_generation);
        player.updated_at_ms = updated_at_ms;
        player.sample_time = Some(sample_time);
        player.sequence = sequence;

        if let Some(previous) = previous.filter(|value| {
            value.key == player.key
                && value.parts_generation == player.parts_generation
                && value.sample_time.is_some_and(|previous| previous.id > sample_time.id)
        }) {

            // discovery owns metadata; a slower discovery must not roll back newer motion for the same layout.
            player.position = previous.position;
            player.root_velocity = previous.root_velocity;
            player.distance = previous.distance;
            player.parts.clone_from(&previous.parts);
            player.part_rotations.clone_from(&previous.part_rotations);
            player.updated_at_ms = previous.updated_at_ms;
            player.sample_time = previous.sample_time;

        }

        if let Some(previous) = previous {

            if previous.character_address != player.character_address {
                self.on_player_character_changed.emit(&PlayerCharacterChanged {
                    previous: previous.key,
                    current: player.key,
                    previous_character_address: previous.character_address,
                    current_character_address: player.character_address,
                    updated_at_ms,
                    sequence,
                });
            }
            self.emit_diffs(previous, player, updated_at_ms, sequence);

        } else {
            self.on_player_added.emit(&PlayerAdded { player: player.clone() });
        }

    }

    fn emit_diffs(&self, previous: &PlayerSnapshot, current: &PlayerSnapshot, updated_at_ms: u64, sequence: u64) {

        emit_value(
            &self.on_player_position_moved,
            previous.key,
            &previous.position,
            &current.position,
            updated_at_ms,
            sequence,
        );
        emit_value(
            &self.on_player_velocity_changed,
            previous.key,
            &previous.root_velocity,
            &current.root_velocity,
            updated_at_ms,
            sequence,
        );

        emit_value(
            &self.on_player_health_changed,
            previous.key,
            &PlayerHealth { current: previous.health, maximum: previous.max_health },
            &PlayerHealth { current: current.health, maximum: current.max_health },
            updated_at_ms,
            sequence,
        );
        emit_value(
            &self.on_player_team_changed,
            previous.key,
            &previous.teammate,
            &current.teammate,
            updated_at_ms,
            sequence,
        );
        emit_value(
            &self.on_player_tool_changed,
            previous.key,
            &previous.equipped_tool,
            &current.equipped_tool,
            updated_at_ms,
            sequence,
        );
        emit_value(
            &self.on_player_ability_changed,
            previous.key,
            &previous.equipped_ability,
            &current.equipped_ability,
            updated_at_ms,
            sequence,
        );
        emit_value(
            &self.on_player_forcefield_changed,
            previous.key,
            &previous.forcefield,
            &current.forcefield,
            updated_at_ms,
            sequence,
        );

        if previous.name != current.name
            || previous.display_name != current.display_name
            || previous.bot != current.bot
            || previous.staff_signal != current.staff_signal
        {
            self.on_player_identity_changed.emit(&PlayerValueChanged {
                player: previous.key,
                previous: identity(previous),
                current: identity(current),
                updated_at_ms,
                sequence,
            });
        }

    }

    fn publish(&mut self, updated_at_ms: u64) {

        self.snapshot.sequence = self.sequence;

        // publishing one player cannot make an unsampled player look fresh.
        let mut oldest_update: Option<u64> = None;
        let mut sample_time: Option<SampleTime> = None;
        let mut all_sampled = true;

        for player in self.snapshot.players.iter() {

            let updated_at = player.updated_at_ms;
            oldest_update = Some(oldest_update.map_or(updated_at, |previous| previous.min(updated_at)));
            match player.sample_time {

                Some(sample) if sample_time.is_none_or(|previous| sample.at < previous.at) => sample_time = Some(sample),
                None => all_sampled = false,
                _ => {}

            }

        }

        self.snapshot.updated_at_ms = oldest_update.unwrap_or(updated_at_ms);
        self.snapshot.sample_time = if all_sampled { sample_time } else { None };

        self.on_snapshot_updated.emit(&self.snapshot);

    }
}

fn identity(player: &PlayerSnapshot) -> PlayerIdentity {

    PlayerIdentity {
        name: player.name.clone(),
        display_name: player.display_name.clone(),
        bot: player.bot,
        staff_signal: player.staff_signal,
    }

}

fn validate_roster(players: &[PlayerSnapshot]) -> Result<HashSet<usize>, String> {

    let mut seen = HashSet::new();

    for player in players {

        if player.key.player_address == 0 || player.character_address == 0 {
            return Err("player roster contains an invalid address".to_string());
        }
        if !seen.insert(player.key.player_address) {
            return Err("player roster contains a duplicate player".to_string());
        }

    }

    Ok(seen)

}

fn emit_value<T: Clone + PartialEq + 'static>(
    signal: &Signal<PlayerValueChanged<T>>,
    player: PlayerKey,
    previous: &T,
    current: &T,
    updated_at_ms: u64,
    sequence: u64,
) {

    if previous == current {
        return;
    }

    signal.emit(&PlayerValueChanged {
        player,
        previous: previous.clone(),
        current: current.clone(),
        updated_at_ms,
        sequence,
    });

}

#[cfg(test)]
#[path = "../../../tests/unit/services/players/publication_bench.rs"]
mod bench;

#[cfg(test)]
#[path = "../../../tests/unit/services/players/generations.rs"]
mod generations;

#[cfg(test)]
#[path = "../../../tests/unit/services/players/motion_layout.rs"]
mod motion_layout_tests;
