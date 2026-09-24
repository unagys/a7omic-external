mod character_reader {
    use crate::offsets;
    use crate::process::{ProcessIo, read_value};
    use crate::sdk::Instance;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub(crate) struct CharacterHealth {
        pub(crate) current: Option<f32>,
        pub(crate) maximum: Option<f32>,
    }

    pub(crate) fn read_character_health(
        process: &dyn ProcessIo,
        character: Instance<'_>,
    ) -> CharacterHealth {
        let Some(humanoid) = character.find_class("Humanoid").ok().flatten() else {
            return CharacterHealth::default();
        };

        CharacterHealth {
            current: read_value::<f32>(process, humanoid.address + offsets::humanoid::__health)
                .ok()
                .filter(|value| value.is_finite()),
            maximum: read_value::<f32>(process, humanoid.address + offsets::humanoid::__max_health)
                .ok()
                .filter(|value| value.is_finite() && *value > 0.0),
        }
    }
}

mod player_events {
    use super::{PlayerHealth, PlayerIdentity, PlayerKey, PlayerRosterSnapshot, PlayerSnapshot};
    use crate::shared::shared_math::Vec3;

    #[derive(Clone, Debug, PartialEq)]
    pub(crate) struct PlayerValueChanged<T> {
        pub player: PlayerKey,
        pub previous: T,
        pub current: T,
        pub updated_at_ms: u64,
        pub sequence: u64,
    }

    pub(crate) type PlayerPositionMoved = PlayerValueChanged<Option<Vec3>>;
    pub(crate) type PlayerVelocityChanged = PlayerValueChanged<Option<Vec3>>;
    pub(crate) type PlayerHealthChanged = PlayerValueChanged<PlayerHealth>;
    pub(crate) type PlayerTeamChanged = PlayerValueChanged<bool>;
    pub(crate) type PlayerToolChanged = PlayerValueChanged<Option<String>>;
    pub(crate) type PlayerForcefieldChanged = PlayerValueChanged<bool>;
    pub(crate) type PlayerIdentityChanged = PlayerValueChanged<PlayerIdentity>;

    #[derive(Clone, Debug, PartialEq)]
    pub(crate) struct PlayerCharacterChanged {
        pub previous: PlayerKey,
        pub current: PlayerKey,
        pub previous_character_address: usize,
        pub current_character_address: usize,
        pub updated_at_ms: u64,
        pub sequence: u64,
    }

    #[derive(Clone, Debug)]
    #[allow(dead_code)]
    pub(crate) struct PlayerAdded {
        pub player: PlayerSnapshot,
    }

    #[derive(Clone, Debug)]
    #[allow(dead_code)]
    pub(crate) struct PlayerRemoved {
        pub player: PlayerSnapshot,
        pub updated_at_ms: u64,
        pub sequence: u64,
    }

    pub(crate) type PlayerSnapshotUpdated = PlayerRosterSnapshot;
}

mod player_service_helpers {
    use std::collections::HashSet;

    use crate::services::signal::Signal;

    use super::{PlayerIdentity, PlayerKey, PlayerSnapshot, PlayerValueChanged};

    pub(super) fn identity(player: &PlayerSnapshot) -> PlayerIdentity {
        PlayerIdentity {
            name: player.name.clone(),
            display_name: player.display_name.clone(),
            bot: player.bot,
            staff_signal: player.staff_signal,
        }
    }

    pub(super) fn validate_roster(players: &[PlayerSnapshot]) -> Result<(), String> {
        let mut seen = HashSet::new();
        for player in players {
            let characterless_has_world_state = player.character_address == 0
                && (player.address != 0
                    || player.position.is_some()
                    || player.root_velocity.is_some()
                    || !player.parts.is_empty()
                    || !player.part_addresses.is_empty()
                    || !player.part_rotations.is_empty()
                    || !player.part_sizes.is_empty());
            if player.key.player_address == 0 || characterless_has_world_state {
                return Err("player roster contains an invalid address".to_string());
            }
            if !seen.insert(player.key.player_address) {
                return Err("player roster contains a duplicate player".to_string());
            }
        }
        Ok(())
    }

    pub(super) fn emit_value<T: Clone + PartialEq + 'static>(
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

    pub(super) fn emit_change<T: Clone + PartialEq + 'static>(
        signal: &Signal<PlayerValueChanged<T>>,
        player: PlayerKey,
        previous: &mut T,
        current: T,
        updated_at_ms: u64,
        sequence: u64,
    ) -> bool {
        if *previous == current {
            return false;
        }
        let event = PlayerValueChanged {
            player,
            previous: previous.clone(),
            current: current.clone(),
            updated_at_ms,
            sequence,
        };
        *previous = current;
        signal.emit(&event);
        true
    }
}

mod player_service {
    use std::collections::{HashMap, HashSet};
    use std::sync::Arc;

    use crate::services::signal::Signal;

    use super::*;

    mod __local {
        use super::{Arc, PlayerKey, PlayerMotionSample, PlayerService, PlayerSnapshot};

        impl PlayerService {
            pub(crate) fn local(&self) -> Option<PlayerSnapshot> {
                self.local.as_deref().cloned()
            }

            pub(crate) fn local_snapshot(&self) -> Option<Arc<PlayerSnapshot>> {
                self.local.clone()
            }

            pub(crate) fn commit_local(
                &mut self,
                player: Option<PlayerSnapshot>,
                updated_at_ms: u64,
            ) {
                let Some(mut player) = player.filter(|player| {
                    player.key.player_address != 0
                        && player.character_address != 0
                        && updated_at_ms != 0
                }) else {
                    self.local = None;
                    return;
                };
                let same_character = self.local.as_ref().is_some_and(|previous| {
                    previous.key.player_address == player.key.player_address
                        && previous.character_address == player.character_address
                });
                if !same_character {
                    self.local_generation = self.local_generation.wrapping_add(1).max(1);
                } else if player.team_name.is_none() {
                    player.team_name = self
                        .local
                        .as_ref()
                        .and_then(|previous| previous.team_name.as_ref())
                        .filter(|team_name| !team_name.trim().is_empty())
                        .cloned();
                }
                self.local_sequence = self.local_sequence.wrapping_add(1).max(1);
                player.key.generation = self.local_generation;
                player.state_updated_at_ms = updated_at_ms;
                player.updated_at_ms = updated_at_ms;
                if same_character
                    && let Some(previous) = self.local.as_ref()
                    && previous.updated_at_ms > updated_at_ms
                {
                    player.position = previous.position;
                    player.root_velocity = previous.root_velocity;
                    player.parts.clone_from(&previous.parts);
                    player.part_rotations.clone_from(&previous.part_rotations);
                    player.updated_at_ms = previous.updated_at_ms;
                }
                player.sequence = self.local_sequence;
                self.local = Some(Arc::new(player));
            }

            pub(crate) fn commit_local_motion(
                &mut self,
                key: PlayerKey,
                sample: &PlayerMotionSample,
                updated_at_ms: u64,
            ) -> bool {
                let Some(local) = self.local.as_mut() else {
                    return false;
                };
                if local.key != key
                    || local.key.player_address != sample.player_address
                    || local.character_address != sample.character_address
                    || updated_at_ms == 0
                    || updated_at_ms < local.updated_at_ms
                    || sample.position.is_none_or(|position| !finite(position))
                    || sample.parts.values().any(|position| !finite(*position))
                    || sample
                        .part_rotations
                        .values()
                        .any(|rotation| rotation.data.iter().any(|value| !value.is_finite()))
                {
                    return false;
                }
                let local = Arc::make_mut(local);
                local.position = sample.position;
                local.root_velocity = sample.root_velocity.filter(|velocity| finite(*velocity));
                if sample.full_pose {
                    if local.parts != sample.parts {
                        local.parts.clone_from(&sample.parts);
                    }
                    if local.part_rotations != sample.part_rotations {
                        local.part_rotations.clone_from(&sample.part_rotations);
                    }
                } else {
                    local.parts.extend(
                        sample
                            .parts
                            .iter()
                            .map(|(name, position)| (name.clone(), *position)),
                    );
                    local.part_rotations.extend(
                        sample
                            .part_rotations
                            .iter()
                            .map(|(name, rotation)| (name.clone(), *rotation)),
                    );
                }
                self.local_sequence = self.local_sequence.wrapping_add(1).max(1);
                local.sequence = self.local_sequence;
                local.updated_at_ms = updated_at_ms;
                true
            }
        }

        fn finite(position: crate::shared::shared_math::Vec3) -> bool {
            position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
        }
    }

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

        pub(crate) fn set_player_status(
            &mut self,
            key: PlayerKey,
            priority: bool,
            ignored: bool,
            updated_at_ms: u64,
        ) -> bool {
            let Some(player) = self.players.get_mut(&key.player_address) else {
                return false;
            };
            if player.key != key {
                return false;
            }
            if player.control.priority == priority && player.control.ignored == ignored {
                return true;
            }
            self.sequence = self.sequence.wrapping_add(1).max(1);
            player.control.priority = priority;
            player.control.ignored = ignored;
            player.sequence = self.sequence;
            self.publish(
                updated_at_ms.max(self.snapshot.updated_at_ms),
                self.snapshot.status,
                self.snapshot.error.clone(),
            );

            true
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
            self.publish(updated_at_ms.max(self.snapshot.updated_at_ms), status, None);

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
            if samples.is_empty() || updated_at_ms == 0 {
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
                if player.character_address != sample.character_address
                    || updated_at_ms < player.updated_at_ms
                {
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
                if player.distance != sample.distance {
                    player.distance = sample.distance;
                    changed = true;
                }
                if sample.full_pose {
                    if player.parts != sample.parts {
                        player.parts.clone_from(&sample.parts);
                        changed = true;
                    }
                    if player.part_rotations != sample.part_rotations {
                        player.part_rotations.clone_from(&sample.part_rotations);
                        changed = true;
                    }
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
                    updated_at_ms.max(self.snapshot.updated_at_ms),
                    self.snapshot.status,
                    self.snapshot.error.clone(),
                );
            }
        }

        fn commit_player(
            &mut self,
            player: &mut PlayerSnapshot,
            updated_at_ms: u64,
            sequence: u64,
        ) {
            let address = player.key.player_address;
            let generation = self.generations.entry(address).or_insert(1);
            let previous = self.players.get(&address).cloned();
            if previous
                .as_ref()
                .is_some_and(|value| value.character_address != player.character_address)
            {
                *generation = generation.wrapping_add(1).max(1);
            }
            player.updated_at_ms = updated_at_ms;
            if let Some(previous) = previous.as_ref()
                && previous.character_address == player.character_address
            {
                player.position = previous.position;
                player.root_velocity = previous.root_velocity;
                player.distance = previous.distance;
                player.parts.clone_from(&previous.parts);
                player.part_rotations.clone_from(&previous.part_rotations);
                // retained motion keeps its own clock, even when metadata is newer.
                player.updated_at_ms = previous.updated_at_ms;
            }
            player.key.generation = *generation;
            player.state_updated_at_ms = updated_at_ms;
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

        fn publish(
            &mut self,
            updated_at_ms: u64,
            status: PlayerRosterStatus,
            error: Option<String>,
        ) {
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
}

mod player_types {
    use std::collections::HashMap;
    use std::sync::Arc;

    use crate::shared::shared_math::{Mat3, Vec3};

    #[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
    pub(crate) struct PlayerKey {
        pub player_address: usize,
        pub generation: u64,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub(crate) struct PlayerIdentity {
        pub name: String,
        pub display_name: String,
        pub bot: bool,
        pub staff_signal: bool,
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub(crate) struct PlayerHealth {
        pub current: f32,
        pub maximum: f32,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(crate) enum PlayerLifeState {
        Alive,
        Injured,
        Downed,
        Carried,
        Hooked,
        #[default]
        Unknown,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub(crate) struct PlayerControlState {
        pub profile_actor: bool,
        pub friend: bool,
        pub priority: bool,
        pub ignored: bool,
        pub custom_npc_id: Option<String>,
        pub custom_npc_name: Option<String>,
        pub custom_npc_hostile: bool,
        pub custom_team_id: Option<String>,
        pub custom_team_name: Option<String>,
        pub custom_ally: bool,
        pub in_lobby: Option<bool>,
        pub weapon_aiming: Option<bool>,
        pub spear_passive: Option<bool>,
        pub spear_count: Option<u32>,
        pub stunned: Option<bool>,
        pub immobile: Option<bool>,
        pub carrying: Option<bool>,
        pub carried_user_id: Option<u64>,
        pub hook_count: Option<u32>,
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub(crate) struct PlayerSnapshot {
        pub key: PlayerKey,
        pub user_id: Option<u64>,
        pub address: usize,
        pub character_address: usize,
        pub name: String,
        pub display_name: String,
        pub team_name: Option<String>,
        pub teammate: bool,
        pub bot: bool,
        pub health: f32,
        pub max_health: f32,
        pub life_state: PlayerLifeState,
        pub control: PlayerControlState,
        pub forcefield: bool,
        pub grounded: Option<bool>,
        pub visible: Option<bool>,
        pub part_visibility: HashMap<String, bool>,
        pub staff_signal: bool,
        pub equipped_ability: Option<String>,
        pub equipped_tool: Option<String>,
        pub distance: f32,
        pub position: Option<Vec3>,
        pub root_velocity: Option<Vec3>,
        pub parts: HashMap<String, Vec3>,
        pub part_addresses: HashMap<String, usize>,
        pub part_rotations: HashMap<String, Mat3>,
        pub part_sizes: HashMap<String, Vec3>,
        pub state_updated_at_ms: u64,
        pub updated_at_ms: u64,
        pub sequence: u64,
    }

    impl PlayerSnapshot {
        pub(crate) fn filtered_bot(&self) -> bool {
            self.bot && !self.control.profile_actor
        }

        pub(crate) fn filtered_teammate(&self) -> bool {
            self.control.custom_ally || (self.teammate && !self.control.profile_actor)
        }
    }

    #[derive(Clone, Debug, Default, PartialEq)]
    pub(crate) struct PlayerMotionSample {
        pub player_address: usize,
        pub character_address: usize,
        pub position: Option<Vec3>,
        pub root_velocity: Option<Vec3>,
        pub distance: f32,
        pub full_pose: bool,
        pub parts: HashMap<String, Vec3>,
        pub part_rotations: HashMap<String, Mat3>,
    }

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(crate) enum PlayerRosterStatus {
        #[default]
        Loading,
        Ready,
        Empty,
        Stale,
        Error,
    }

    #[derive(Clone, Debug, Default)]
    pub(crate) struct PlayerRosterSnapshot {
        pub sequence: u64,
        pub updated_at_ms: u64,
        pub status: PlayerRosterStatus,
        pub error: Option<String>,
        pub players: Arc<[PlayerSnapshot]>,
    }
}

pub(crate) use character_reader::{CharacterHealth, read_character_health};
pub(crate) use player_events::*;
pub(crate) use player_service::PlayerService;
pub(crate) use player_types::*;

pub(crate) const __roster_poll_interval: std::time::Duration = std::time::Duration::from_millis(50);

#[cfg(test)]
#[path = "players.tests.rs"]
mod players_tests;
