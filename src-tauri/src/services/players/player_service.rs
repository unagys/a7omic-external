use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::services::signal::Signal;

use super::*;

#[path = "__local.rs"]
mod __local;

use super::player_service_helpers::{emit_change, emit_value, identity, validate_roster};

#[derive(Default)]
pub(crate) struct PlayerService {
    local: Option<Arc<PlayerSnapshot>>,
    local_generation: u64,
    local_sequence: u64,
    players: HashMap<usize, PlayerSnapshot>,
    generations: HashMap<usize, u64>,
    sequence: u64,
    snapshot: PlayerRosterSnapshot,
    pub on_player_added: Signal<PlayerAdded>,
    pub on_player_removed: Signal<PlayerRemoved>,
    pub on_player_character_changed: Signal<PlayerCharacterChanged>,
    pub on_player_position_moved: Signal<PlayerPositionMoved>,
    pub on_player_velocity_changed: Signal<PlayerVelocityChanged>,
    pub on_player_health_changed: Signal<PlayerHealthChanged>,
    pub on_player_team_changed: Signal<PlayerTeamChanged>,
    pub on_player_tool_changed: Signal<PlayerToolChanged>,
    pub on_player_forcefield_changed: Signal<PlayerForcefieldChanged>,
    pub on_player_identity_changed: Signal<PlayerIdentityChanged>,
    pub on_snapshot_updated: Signal<PlayerSnapshotUpdated>,
}

impl PlayerService {
    pub(crate) fn snapshot(&self) -> PlayerRosterSnapshot {
        self.snapshot.clone()
    }

    pub(crate) fn clear(&mut self, updated_at_ms: u64) {
        self.local = None;
        if self.players.is_empty() && self.snapshot.status == PlayerRosterStatus::Loading {
            return;
        }

        self.sequence = self.sequence.wrapping_add(1);
        let sequence = self.sequence;
        let removed = self
            .players
            .drain()
            .map(|(_, player)| player)
            .collect::<Vec<_>>();
        for player in removed {
            self.on_player_removed.emit(&PlayerRemoved {
                player,
                updated_at_ms,
                sequence,
            });
        }
        self.publish(updated_at_ms, PlayerRosterStatus::Loading, None);
    }

    pub(crate) fn commit_roster(
        &mut self,
        mut players: Vec<PlayerSnapshot>,
        updated_at_ms: u64,
    ) -> Result<(), String> {
        validate_roster(&players)?;
        self.sequence = self.sequence.wrapping_add(1);
        let sequence = self.sequence;
        let seen = players
            .iter()
            .map(|player| player.key.player_address)
            .collect::<HashSet<_>>();

        let removed = self
            .players
            .keys()
            .copied()
            .filter(|address| !seen.contains(address))
            .collect::<Vec<_>>();
        for address in removed {
            if let Some(player) = self.players.remove(&address) {
                self.on_player_removed.emit(&PlayerRemoved {
                    player,
                    updated_at_ms,
                    sequence,
                });
            }
        }

        for player in &mut players {
            self.commit_player(player, updated_at_ms, sequence);
        }
        let status = if players.is_empty() {
            PlayerRosterStatus::Empty
        } else {
            PlayerRosterStatus::Ready
        };
        self.publish(updated_at_ms, status, None);

        Ok(())
    }

    pub(crate) fn fail(&mut self, error: String, updated_at_ms: u64) {
        self.local = None;
        self.sequence = self.sequence.wrapping_add(1);
        let status = if self.players.is_empty() {
            PlayerRosterStatus::Error
        } else {
            PlayerRosterStatus::Stale
        };
        self.publish(updated_at_ms, status, Some(error));
    }

    pub(crate) fn commit_motion(&mut self, samples: &[PlayerMotionSample], updated_at_ms: u64) {
        if samples.is_empty() {
            return;
        }

        self.sequence = self.sequence.wrapping_add(1);
        let sequence = self.sequence;
        let mut changed = false;
        let mut sampled = false;

        for sample in samples {
            let Some(player) = self.players.get_mut(&sample.player_address) else {
                continue;
            };
            if player.character_address != sample.character_address {
                continue;
            }
            sampled = true;

            let key = player.key;
            changed |= emit_change(
                &self.on_player_position_moved,
                key,
                &mut player.position,
                sample.position,
                updated_at_ms,
                sequence,
            );
            changed |= emit_change(
                &self.on_player_velocity_changed,
                key,
                &mut player.root_velocity,
                sample.root_velocity,
                updated_at_ms,
                sequence,
            );
            let health = PlayerHealth {
                current: player.health,
                maximum: player.max_health,
            };
            let next_health = PlayerHealth {
                current: sample.health,
                maximum: sample.max_health,
            };
            if health != next_health {
                player.health = sample.health;
                player.max_health = sample.max_health;
                self.on_player_health_changed.emit(&PlayerValueChanged {
                    player: key,
                    previous: health,
                    current: next_health,
                    updated_at_ms,
                    sequence,
                });
                changed = true;
            }
            changed |= emit_change(
                &self.on_player_forcefield_changed,
                key,
                &mut player.forcefield,
                sample.forcefield,
                updated_at_ms,
                sequence,
            );
            if player.grounded != sample.grounded {
                player.grounded = sample.grounded;
                changed = true;
            }
            if player.distance != sample.distance {
                player.distance = sample.distance;
                changed = true;
            }
            if sample.full_pose {
                changed |= player.parts != sample.parts;
                changed |= player.part_rotations != sample.part_rotations;
                player.parts.clone_from(&sample.parts);
                player.part_rotations.clone_from(&sample.part_rotations);
            } else {
                if player.parts != sample.parts {
                    for (name, position) in &sample.parts {
                        if player.parts.get(name) != Some(position) {
                            player.parts.insert(name.clone(), *position);
                            changed = true;
                        }
                    }
                }
                if player.part_rotations != sample.part_rotations {
                    for (name, rotation) in &sample.part_rotations {
                        if player.part_rotations.get(name) != Some(rotation) {
                            player.part_rotations.insert(name.clone(), *rotation);
                            changed = true;
                        }
                    }
                }
            }
            player.updated_at_ms = updated_at_ms;
            player.sequence = sequence;
        }

        if changed || sampled {
            self.publish(
                updated_at_ms,
                self.snapshot.status,
                self.snapshot.error.clone(),
            );
        }
    }

    fn commit_player(&mut self, player: &mut PlayerSnapshot, updated_at_ms: u64, sequence: u64) {
        let address = player.key.player_address;
        let generation = self.generations.entry(address).or_insert(1);
        let previous = self.players.get(&address).cloned();
        if previous
            .as_ref()
            .is_some_and(|value| value.character_address != player.character_address)
        {
            *generation = generation.wrapping_add(1).max(1);
        }
        if let Some(previous) = previous.as_ref()
            && previous.character_address == player.character_address
        {
            player.position = previous.position;
            player.root_velocity = previous.root_velocity;
            player.distance = previous.distance;
            player.parts.clone_from(&previous.parts);
            player.part_rotations.clone_from(&previous.part_rotations);
        }
        player.key.generation = *generation;
        player.state_updated_at_ms = updated_at_ms;
        player.updated_at_ms = updated_at_ms;
        player.sequence = sequence;

        if let Some(previous) = previous {
            if previous.character_address != player.character_address {
                self.on_player_character_changed
                    .emit(&PlayerCharacterChanged {
                        previous: previous.key,
                        current: player.key,
                        previous_character_address: previous.character_address,
                        current_character_address: player.character_address,
                        updated_at_ms,
                        sequence,
                    });
            }
            self.emit_diffs(&previous, player, updated_at_ms, sequence);
        } else {
            self.on_player_added.emit(&PlayerAdded {
                player: player.clone(),
            });
        }

        self.players.insert(address, player.clone());
    }

    fn emit_diffs(
        &self,
        previous: &PlayerSnapshot,
        current: &PlayerSnapshot,
        updated_at_ms: u64,
        sequence: u64,
    ) {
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
            &PlayerHealth {
                current: previous.health,
                maximum: previous.max_health,
            },
            &PlayerHealth {
                current: current.health,
                maximum: current.max_health,
            },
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
            &self.on_player_forcefield_changed,
            previous.key,
            &previous.forcefield,
            &current.forcefield,
            updated_at_ms,
            sequence,
        );
        emit_value(
            &self.on_player_identity_changed,
            previous.key,
            &identity(previous),
            &identity(current),
            updated_at_ms,
            sequence,
        );
    }

    fn publish(&mut self, updated_at_ms: u64, status: PlayerRosterStatus, error: Option<String>) {
        let mut players = self.players.values().cloned().collect::<Vec<_>>();
        players.sort_by_key(|player| player.key.player_address);
        self.snapshot = PlayerRosterSnapshot {
            sequence: self.sequence,
            updated_at_ms,
            status,
            error,
            players: Arc::from(players),
        };
        self.on_snapshot_updated.emit(&self.snapshot);
    }
}
