mod __animations {
use std::collections::HashMap;

use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::{Instance, read_string};

// this ring layout was verified on this client, not promised by the offset publisher.
const __ring_version: &str = "version-e7d81637d42c4b23";
const __max_tracks: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AnimationSample {
    pub(crate) address: usize,
    pub(crate) node: usize,
    pub(crate) animation: usize,
    pub(crate) id: u64,
    pub(crate) playing: bool,
    pub(crate) looped: bool,
    pub(crate) time_position: f32,
    pub(crate) speed: f32,
    pub(crate) named_attack: bool,
}

#[derive(Default)]
pub(crate) struct AnimationReader {
    owner: Option<(usize, usize, usize)>,
    names: HashMap<(usize, usize, usize, u64), bool>,
}

impl AnimationReader {
    pub(crate) fn read(
        &mut self,
        process: &dyn ProcessIo,
        character: usize,
    ) -> Option<Vec<AnimationSample>> {
        if offsets::__client_version != __ring_version || !pointer(character) {
            self.owner = None;
            self.names.clear();
            return None;
        }
        if self
            .owner
            .is_none_or(|owner| owner.0 != character || !owns_animator(process, owner))
        {
            self.owner = None;
            self.names.clear();
            let humanoid = Instance::new(process, character)
                .find_class("Humanoid")
                .ok()
                .flatten()?;
            let animator = humanoid.find_class("Animator").ok().flatten()?;
            let owner = (character, humanoid.address, animator.address);
            if !owns_animator(process, owner) {
                return None;
            }
            self.owner = Some(owner);
        }
        let owner = self.owner?;
        let mut tracks = read_registry(process, owner.2)?;
        self.names.retain(|key, _| {
            tracks
                .iter()
                .any(|track| *key == (track.address, track.node, track.animation, track.id))
        });
        for track in &mut tracks {
            if track.looped {
                continue;
            }
            let key = (track.address, track.node, track.animation, track.id);
            if let Some(named) = self.names.get(&key) {
                track.named_attack = *named;
                continue;
            }
            let track_name = Instance::new(process, track.address).name().ok();
            let asset_name = Instance::new(process, track.animation).name().ok();
            track.named_attack = track_name.as_deref().is_some_and(attack_name)
                || asset_name.as_deref().is_some_and(attack_name);
            if track.named_attack || (track_name.is_some() && asset_name.is_some()) {
                self.names.insert(key, track.named_attack);
            }
        }
        if !owns_animator(process, owner) {
            self.owner = None;
            self.names.clear();
            return None;
        }
        Some(tracks)
    }
}

fn read_registry(process: &dyn ProcessIo, animator: usize) -> Option<Vec<AnimationSample>> {
    let sentinel = read_pointer(process, animator + offsets::animator::__active_animations)?;
    let ends = read_value::<[usize; 2]>(process, sentinel).ok()?;
    if !ends.into_iter().all(pointer) {
        return None;
    }
    let mut nodes = Vec::with_capacity(8);
    let mut tracks = Vec::with_capacity(8);
    let mut current = ends[0];
    let mut previous = sentinel;
    while current != sentinel {
        if nodes.len() == __max_tracks || nodes.iter().any(|(address, _)| *address == current) {
            return None;
        }
        let links = read_value::<[usize; 3]>(process, current).ok()?;
        if !links.into_iter().all(pointer)
            || links[1] != previous
            || read_pointer(process, links[0] + 8)? != current
        {
            return None;
        }
        let value = links[2];
        match Instance::new(process, value).class().ok()?.as_str() {
            "AnimationTrack" => {
                if tracks
                    .iter()
                    .any(|track: &AnimationSample| track.address == value)
                {
                    return None;
                }
                tracks.push(read_track(process, animator, current, value)?);
            }
            "AnimationStreamTrack" => {}
            _ => return None,
        }
        nodes.push((current, links));
        previous = current;
        current = links[0];
    }
    if previous != ends[1] {
        return None;
    }
    // a successful read can still span a removal or allocator reuse.
    for (address, links) in nodes {
        if read_value::<[usize; 3]>(process, address).ok()? != links {
            return None;
        }
    }
    if read_value::<[usize; 2]>(process, sentinel).ok()? != ends
        || read_pointer(process, animator + offsets::animator::__active_animations)? != sentinel
    {
        return None;
    }
    Some(tracks)
}

fn read_track(
    process: &dyn ProcessIo,
    animator: usize,
    node: usize,
    address: usize,
) -> Option<AnimationSample> {
    if read_pointer(process, address + offsets::animation_track::__animator)? != animator {
        return None;
    }
    let animation = read_pointer(process, address + offsets::animation_track::__animation)?;
    if Instance::new(process, animation).class().ok()? != "Animation" {
        return None;
    }
    let content = read_string(process, animation + offsets::misc::__animation_id).ok()?;
    let id = animation_id(&content)?;
    let playing = read_bool(process, address + offsets::animation_track::__is_playing)?;
    let looped = read_bool(process, address + offsets::animation_track::__looped)?;
    let time_position =
        read_value::<f32>(process, address + offsets::animation_track::__time_position).ok()?;
    let speed = read_value::<f32>(process, address + offsets::animation_track::__speed).ok()?;
    if !time_position.is_finite()
        || time_position < 0.0
        || !speed.is_finite()
        || read_pointer(process, address + offsets::animation_track::__animator)? != animator
        || read_pointer(process, address + offsets::animation_track::__animation)? != animation
        || read_bool(process, address + offsets::animation_track::__is_playing)? != playing
        || read_bool(process, address + offsets::animation_track::__looped)? != looped
        || Instance::new(process, address).class().ok()? != "AnimationTrack"
    {
        return None;
    }
    Some(AnimationSample {
        address,
        node,
        animation,
        id,
        playing,
        looped,
        time_position,
        speed,
        named_attack: false,
    })
}

fn attack_name(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case("attack")
}

fn animation_id(content: &str) -> Option<u64> {
    let digits = content
        .strip_prefix("rbxassetid://")
        .or_else(|| content.strip_prefix("http://www.roblox.com/asset/?id="))
        .or_else(|| content.strip_prefix("https://www.roblox.com/asset/?id="))?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|id| *id != 0)
}

fn owns_animator(process: &dyn ProcessIo, owner: (usize, usize, usize)) -> bool {
    let (character, humanoid, animator) = owner;
    [character, humanoid, animator].into_iter().all(pointer)
        && Instance::new(process, character)
            .class()
            .is_ok_and(|class| class == "Model")
        && Instance::new(process, humanoid)
            .class()
            .is_ok_and(|class| class == "Humanoid")
        && Instance::new(process, animator)
            .class()
            .is_ok_and(|class| class == "Animator")
        && read_pointer(process, humanoid + offsets::instance::__parent) == Some(character)
        && read_pointer(process, animator + offsets::instance::__parent) == Some(humanoid)
}

fn read_bool(process: &dyn ProcessIo, address: usize) -> Option<bool> {
    match read_value::<u8>(process, address).ok()? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}

fn read_pointer(process: &dyn ProcessIo, address: usize) -> Option<usize> {
    read_value(process, address)
        .ok()
        .filter(|value| pointer(*value))
}

fn pointer(value: usize) -> bool {
    (0x1000..0x0000_8000_0000_0000).contains(&value) && value % 8 == 0
}

#[cfg(test)]
mod tests {
use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use crate::offsets;
use crate::process::{ProcessError, ProcessIo};

use super::*;

#[test]
fn attack_names_are_exact_not_substring_guesses() {
    assert!(attack_name("Attack"));
    assert!(attack_name(" attack "));
    for name in [
        "LungeHold",
        "Idle",
        "AttackIdle",
        "AttackCooldown",
        "Walk",
        "Animation",
    ] {
        assert!(!attack_name(name));
    }
}

#[derive(Default)]
struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    mutation: Mutex<Option<(usize, usize, Vec<u8>)>>,
}

impl Memory {
    fn set<T: Pod>(&self, address: usize, value: T) {
        self.bytes.lock().unwrap().extend(
            bytes_of(&value)
                .iter()
                .enumerate()
                .map(|(index, byte)| (address + index, *byte)),
        );
    }

    fn text(&self, address: usize, value: &str) {
        let data = if value.len() < 16 {
            address
        } else {
            address + 0x100
        };
        if data != address {
            self.set(address, data);
        }
        self.bytes.lock().unwrap().extend(
            value
                .bytes()
                .enumerate()
                .map(|(index, byte)| (data + index, byte)),
        );
        self.set(address + offsets::misc::__string_length, value.len() as u64);
    }

    fn class(&self, address: usize, value: &str) {
        let descriptor = address + 0x400;
        let name = address + 0x600;
        self.set(address + offsets::instance::__class_descriptor, descriptor);
        self.set(descriptor + offsets::instance::__class_name, name);
        self.text(name, value);
    }

    fn child(&self, parent: usize, child: usize) {
        let listing = parent + 0x800;
        self.set(parent + offsets::instance::__children_start, listing);
        self.set(listing, listing + 0x100);
        self.set(listing + offsets::instance::__children_end, listing + 0x110);
        self.set(listing + 0x100, child);
        self.set(child + offsets::instance::__parent, parent);
    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let mut bytes = self.bytes.lock().unwrap();
        let expected = buffer.len();
        for (index, target) in buffer.iter_mut().enumerate() {
            *target = *bytes
                .get(&(address + index))
                .ok_or(ProcessError::PartialTransfer {
                    address,
                    actual: index,
                    expected,
                })?;
        }
        let mut mutation = self.mutation.lock().unwrap();
        if mutation
            .as_ref()
            .is_some_and(|(trigger, _, _)| *trigger == address)
        {
            let (_, target, values) = mutation.take().unwrap();
            bytes.extend(
                values
                    .into_iter()
                    .enumerate()
                    .map(|(index, byte)| (target + index, byte)),
            );
        }
        Ok(())
    }
}

const __character: usize = 0x1000;
const __humanoid: usize = 0x3000;
const __animator: usize = 0x5000;
const __sentinel: usize = 0x7000;
const __node: usize = 0x8000;
const __stream_node: usize = 0x8100;
const __track: usize = 0xa000;
const __stream: usize = 0xc000;
const __animation: usize = 0xe000;

fn fixture() -> Memory {
    let memory = Memory::default();
    memory.class(__character, "Model");
    memory.class(__humanoid, "Humanoid");
    memory.class(__animator, "Animator");
    memory.child(__character, __humanoid);
    memory.child(__humanoid, __animator);
    memory.set(
        __animator + offsets::animator::__active_animations,
        __sentinel,
    );
    memory.set(__sentinel, [__node, __stream_node]);
    memory.set(__node, [__stream_node, __sentinel, __track]);
    memory.set(__stream_node, [__sentinel, __node, __stream]);
    memory.class(__track, "AnimationTrack");
    memory.class(__stream, "AnimationStreamTrack");
    memory.class(__animation, "Animation");
    memory.set(__track + offsets::animation_track::__animator, __animator);
    memory.set(__track + offsets::animation_track::__animation, __animation);
    memory.set(__track + offsets::animation_track::__is_playing, 1_u8);
    memory.set(__track + offsets::animation_track::__looped, 0_u8);
    memory.set(__track + offsets::animation_track::__time_position, 0.1_f32);
    memory.set(__track + offsets::animation_track::__speed, 1.0_f32);
    memory.text(
        __animation + offsets::misc::__animation_id,
        "rbxassetid://123456789",
    );
    memory
}

#[test]
fn active_registry_finds_tracks_outside_the_instance_children_and_skips_streams() {
    let memory = fixture();
    let tracks = AnimationReader::default()
        .read(&memory, __character)
        .unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].address, __track);
    assert_eq!(tracks[0].node, __node);
    assert_eq!(tracks[0].id, 123456789);
    assert_eq!(tracks[0].time_position, 0.1);
    assert!(tracks[0].playing);
    assert!(!tracks[0].looped);
}

#[test]
fn active_registry_distinguishes_a_verified_empty_ring_from_unknown_memory() {
    let memory = fixture();
    memory.set(__sentinel, [__sentinel, __sentinel]);
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .unwrap()
            .is_empty()
    );
    memory.set(__animator + offsets::animator::__active_animations, 0_usize);
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .is_none()
    );
}

#[test]
fn active_registry_rejects_foreign_tracks_and_unreadable_or_non_boolean_fields() {
    let memory = fixture();
    memory.set(
        __track + offsets::animation_track::__animator,
        __animator + 0x100,
    );
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .is_none()
    );
    memory.set(__track + offsets::animation_track::__animator, __animator);
    memory.set(__track + offsets::animation_track::__looped, 2_u8);
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .is_none()
    );
    memory
        .bytes
        .lock()
        .unwrap()
        .remove(&(__track + offsets::animation_track::__looped));
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .is_none()
    );
}

#[test]
fn active_registry_rejects_changed_links_and_animator_ownership() {
    let memory = fixture();
    memory.set(__node, [__node, __sentinel, __track]);
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .is_none()
    );
    memory.set(__node, [__stream_node, __sentinel, __track]);
    memory.set(__animator + offsets::instance::__parent, __character);
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .is_none()
    );
}

#[test]
fn active_registry_rejects_a_node_replaced_during_sampling() {
    let memory = fixture();
    *memory.mutation.lock().unwrap() = Some((
        __track + offsets::animation_track::__time_position,
        __node + 16,
        __stream.to_le_bytes().to_vec(),
    ));
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .is_none()
    );
}

#[test]
fn active_registry_rejects_playback_flags_changed_during_sampling() {
    let memory = fixture();
    *memory.mutation.lock().unwrap() = Some((
        __track + offsets::animation_track::__time_position,
        __track + offsets::animation_track::__is_playing,
        vec![0],
    ));
    assert!(
        AnimationReader::default()
            .read(&memory, __character)
            .is_none()
    );
}

}

}

mod alerts {
use std::collections::HashMap;

use crate::services::players::{
    PlayerKey, PlayerLifeState, PlayerRosterSnapshot, PlayerRosterStatus, PlayerSnapshot,
};
use crate::services::world::{WorldEntityKey, WorldEntityKind, WorldSnapshot};
use crate::settings::ViolenceDistrictAlertSettings;

use super::player_role::{ViolenceDistrictRole, detect_player_role};

const __player_max_gap_ms: u64 = 1_000;
const __world_max_gap_ms: u64 = 1_000;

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
    killers: HashMap<PlayerKey, (usize, bool)>,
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
    last_updated_at_ms: u64,
    pending_generators: HashMap<WorldEntityKey, GeneratorCompletedToken>,
    survivor_baseline_ready: bool,
    survivors: HashMap<PlayerKey, PlayerLifeState>,
    last_player_sequence: u64,
    last_player_updated_at_ms: u64,
    pending_survivors: HashMap<PlayerKey, PlayerAlertToken>,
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
                && roster.updated_at_ms - state.updated_at_ms > __player_max_gap_ms)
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
                && super::__action_types::current_player(roster, player, now_ms)
                && player.distance.is_finite()
                && player.distance >= 0.0
        }) {
            let old = previous
                .get(&killer.key)
                .filter(|(character, _)| *character == killer.character_address)
                .map(|(_, inside)| *inside);
            let inside = match old {
                Some(true) => killer.distance < ranges.1,
                _ => killer.distance <= ranges.0,
            };
            if old == Some(false) && inside {
                if entered.is_none_or(|key| {
                    (killer.key.player_address, killer.key.generation)
                        < (key.player_address, key.generation)
                }) {
                    entered = Some(killer.key);
                }
            }
            next.insert(killer.key, (killer.character_address, inside));
        }
        if state.pending.is_some_and(|token| {
            next.get(&token.key).is_none_or(|(character, inside)| {
                !inside
                    || previous
                        .get(&token.key)
                        .is_none_or(|(old, _)| old != character)
            })
        }) {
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
        if world.sequence < self.last_sequence || world.updated_at_ms < self.last_updated_at_ms {
            self.clear_generators();
            return;
        }
        if world.sequence == self.last_sequence {
            if world.updated_at_ms != self.last_updated_at_ms {
                self.clear_generators();
            } else if !snapshot_is_fresh(world, now_ms) {
                self.invalidate_generators();
            }
            return;
        }

        if self.last_updated_at_ms != 0
            && world.updated_at_ms - self.last_updated_at_ms > __world_max_gap_ms
        {
            self.invalidate_generators();
        }
        self.last_sequence = world.sequence;
        self.last_updated_at_ms = world.updated_at_ms;
        if !snapshot_is_fresh(world, now_ms) {
            self.invalidate_generators();
            return;
        }

        let previous = std::mem::take(&mut self.generators);
        let mut next = HashMap::with_capacity(previous.len().max(world.entities.len()));
        for entity in world.entities.iter() {
            if entity.kind != WorldEntityKind::Generator
                || entity.key.address == 0 || entity.key.generation == 0
            {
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
                    self.pending_generators.entry(entity.key).or_insert(
                        GeneratorCompletedToken {
                            key: entity.key,
                            sequence: world.sequence,
                            observed_at_ms: world.updated_at_ms,
                        },
                    );
                }
                GeneratorState::Complete
            } else {
                GeneratorState::Incomplete
            };
            next.insert(entity.key, state);
        }

        self.generators = next;
        self.baseline_ready = true;
        self.pending_generators.retain(|key, token| {
            token.sequence <= world.sequence
                && token.observed_at_ms <= world.updated_at_ms
                && self.generators.get(key) == Some(&GeneratorState::Complete)
        });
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
            && roster.updated_at_ms - self.last_player_updated_at_ms > __player_max_gap_ms
        {
            self.invalidate_survivors();
        }

        self.last_player_sequence = roster.sequence;
        self.last_player_updated_at_ms = roster.updated_at_ms;
        let previous = std::mem::take(&mut self.survivors);
        let mut next = HashMap::with_capacity(previous.len().max(roster.players.len()));
        for player in roster.players.iter() {
            if detect_player_role(player) != ViolenceDistrictRole::Survivor
                || player.key.player_address == 0
                || player.key.generation == 0
                || player.character_address == 0
                || !fresh_time(player.state_updated_at_ms, roster.updated_at_ms)
                || player.life_state == PlayerLifeState::Unknown
            {
                continue;
            }
            let current = player.life_state;
            if self.survivor_baseline_ready
                && matches!(previous.get(&player.key), Some(PlayerLifeState::Alive | PlayerLifeState::Injured))
                && current == PlayerLifeState::Downed
            {
                self.pending_survivors.entry(player.key).or_insert(PlayerAlertToken {
                    key: player.key,
                    sequence: roster.sequence,
                    observed_at_ms: roster.updated_at_ms,
                });
            }
            next.insert(player.key, current);
        }

        self.survivors = next;
        self.survivor_baseline_ready = true;
        self.pending_survivors.retain(|key, token| {
            token.sequence <= roster.sequence
                && token.observed_at_ms <= roster.updated_at_ms
                && self.survivors.get(key) == Some(&PlayerLifeState::Downed)
        });
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn clear_generators(&mut self) {
        self.baseline_ready = false;
        self.generators.clear();
        self.last_sequence = 0;
        self.last_updated_at_ms = 0;
        self.pending_generators.clear();
    }

    pub(super) fn clear_survivors(&mut self) {
        self.survivor_baseline_ready = false;
        self.survivors.clear();
        self.last_player_sequence = 0;
        self.last_player_updated_at_ms = 0;
        self.pending_survivors.clear();
    }

    pub(super) fn has_notice(&self) -> bool {

        self.nearby.pending.is_some()
            || !self.pending_generators.is_empty()
            || !self.pending_survivors.is_empty()

    }

    pub(super) fn take_generator_completed(&mut self) -> Option<GeneratorCompletedToken> {

        let key = self
            .pending_generators
            .iter()
            .min_by_key(|(key, token)| {
                (
                    token.observed_at_ms,
                    token.sequence,
                    key.address,
                    key.generation,
                )
            })
            .map(|(key, _)| *key)?;
        self.pending_generators.remove(&key)

    }

    pub(super) fn take_survivor_downed(&mut self) -> Option<PlayerAlertToken> {

        let key = self
            .pending_survivors
            .iter()
            .min_by_key(|(key, token)| {
                (
                    token.observed_at_ms,
                    token.sequence,
                    key.player_address,
                    key.generation,
                )
            })
            .map(|(key, _)| *key)?;
        self.pending_survivors.remove(&key)

    }

    fn invalidate_generators(&mut self) {
        self.baseline_ready = false;
        self.generators.clear();
        self.pending_generators.clear();
    }

    fn invalidate_survivors(&mut self) {
        self.survivor_baseline_ready = false;
        self.survivors.clear();
        self.pending_survivors.clear();
    }
}

fn fresh_time(updated_at_ms: u64, now_ms: u64) -> bool {
    updated_at_ms != 0 && updated_at_ms <= now_ms && now_ms - updated_at_ms <= __player_max_gap_ms
}

pub(super) fn snapshot_is_fresh(world: &WorldSnapshot, now_ms: u64) -> bool {
    world.fresh(now_ms)
}

#[cfg(test)]
mod tests {
use std::sync::Arc;

use super::*;
use crate::services::world::WorldEntitySnapshot;

fn world(sequence: u64, updated_at_ms: u64, progress: f32) -> WorldSnapshot {

    WorldSnapshot {
        sequence,
        updated_at_ms,
        entities: Arc::from([WorldEntitySnapshot {
            key: WorldEntityKey { address: 0x1000, generation: 1 },
            kind: WorldEntityKind::Generator,
            name: "Generator".into(),
            position: Default::default(),
            distance: 10.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_progress: Some(progress),
            generator_activity: Default::default(),
            pallet_state: None,
        }]),
    }

}

fn enabled() -> ViolenceDistrictAlertSettings {

    ViolenceDistrictAlertSettings { generator_completed: true, ..Default::default() }

}

#[test]
fn generator_completion_requires_a_continuous_observation_clock() {

    for (sequence, updated_at_ms) in [(2, 999), (2, 2_001)] {
        let mut alerts = AlertState::default();
        alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
        alerts.update(enabled(), &world(sequence, updated_at_ms, 1.0), updated_at_ms);
        assert_eq!(alerts.take_generator_completed(), None, "clock {updated_at_ms}");
    }

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &world(2, 2_000, 1.0), 2_000);
    assert!(alerts.take_generator_completed().is_some());
    alerts.update(enabled(), &world(3, 2_010, 1.0), 2_010);
    assert_eq!(alerts.take_generator_completed(), None);

}

#[test]
fn changed_time_on_the_same_world_sequence_discards_the_baseline_and_pending_notice() {

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &world(1, 1_010, 0.5), 1_010);
    alerts.update(enabled(), &world(2, 1_020, 1.0), 1_020);
    assert_eq!(alerts.take_generator_completed(), None);

    alerts.clear();
    alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &world(2, 1_010, 1.0), 1_010);
    alerts.update(enabled(), &world(2, 1_020, 1.0), 1_020);
    assert_eq!(alerts.take_generator_completed(), None);

}

#[test]
fn a_gap_establishes_a_new_baseline_before_the_next_completion() {

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &world(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &world(2, 2_001, 0.75), 2_001);
    assert_eq!(alerts.take_generator_completed(), None);
    alerts.update(enabled(), &world(3, 2_011, 1.0), 2_011);
    let token = alerts.take_generator_completed().expect("fresh baseline can observe completion");
    assert_eq!(token.observed_at_ms, 2_011);
    assert_eq!(token.sequence, 3);

}

fn pair(sequence: u64, updated_at_ms: u64, progress: f32) -> WorldSnapshot {

    let mut snapshot = world(sequence, updated_at_ms, progress);
    let first = snapshot.entities[0].clone();
    let mut second = first.clone();
    second.key.address = 0x2000;
    snapshot.entities = Arc::from([second, first]);
    snapshot

}

#[test]
fn simultaneous_completions_are_independent_and_keep_the_original_time() {

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &pair(1, 1_000, 0.5), 1_000);
    assert!(!alerts.has_notice());
    alerts.update(enabled(), &pair(2, 1_010, 1.0), 1_010);
    alerts.update(enabled(), &pair(3, 1_020, 1.0), 1_020);
    for address in [0x1000, 0x2000] {
        let token = alerts.take_generator_completed().expect("each completion must survive");
        assert_eq!(token.key.address, address);
        assert_eq!(token.observed_at_ms, 1_010);
        assert_eq!(token.sequence, 2);
    }
    assert!(!alerts.has_notice());
    alerts.update(enabled(), &pair(4, 1_030, 1.0), 1_030);
    assert_eq!(alerts.take_generator_completed(), None);

}

#[test]
fn pending_completions_follow_current_identity_and_progress() {

    let mut alerts = AlertState::default();
    alerts.update(enabled(), &pair(1, 1_000, 0.5), 1_000);
    alerts.update(enabled(), &pair(2, 1_010, 1.0), 1_010);
    let mut changed = pair(3, 1_020, 1.0);
    let entities = Arc::make_mut(&mut changed.entities);
    entities[0].generator_progress = Some(0.75);
    entities[1].key.generation = 2;
    alerts.update(enabled(), &changed, 1_020);
    assert!(!alerts.has_notice());
    changed.sequence = 4;
    changed.updated_at_ms = 1_030;
    Arc::make_mut(&mut changed.entities)[0].generator_progress = Some(1.0);
    alerts.update(enabled(), &changed, 1_030);
    assert_eq!(alerts.take_generator_completed().unwrap().key.address, 0x2000);
    assert!(!alerts.has_notice());

}

fn survivors(sequence: u64, updated_at_ms: u64, state: PlayerLifeState) -> PlayerRosterSnapshot {

    PlayerRosterSnapshot {
        sequence,
        updated_at_ms,
        status: PlayerRosterStatus::Ready,
        players: [0x2000, 0x1000].into_iter().map(|address| PlayerSnapshot {
            key: PlayerKey { player_address: address, generation: 1 },
            character_address: address + 0x5000,
            team_name: Some("Survivors".into()),
            life_state: state,
            state_updated_at_ms: updated_at_ms,
            updated_at_ms,
            ..Default::default()
        }).collect::<Vec<_>>().into(),
        ..Default::default()
    }

}

#[test]
fn simultaneous_downs_are_independent_and_prune_expired_actor_state() {

    let settings = ViolenceDistrictAlertSettings { survivor_downed: true, ..enabled() };
    let mut alerts = AlertState::default();
    alerts.update_players(settings, &survivors(1, 1_000, PlayerLifeState::Alive));
    alerts.update_players(settings, &survivors(2, 1_010, PlayerLifeState::Downed));
    alerts.update_players(settings, &survivors(3, 1_020, PlayerLifeState::Downed));
    for address in [0x1000, 0x2000] {
        let token = alerts.take_survivor_downed().expect("each down transition must survive");
        assert_eq!(token.key.player_address, address);
        assert_eq!(token.observed_at_ms, 1_010);
    }
    assert!(!alerts.has_notice());
    alerts.update_players(settings, &survivors(4, 1_030, PlayerLifeState::Alive));
    alerts.update_players(settings, &survivors(5, 1_040, PlayerLifeState::Downed));
    let mut stale = survivors(6, 1_050, PlayerLifeState::Downed);
    for player in Arc::make_mut(&mut stale.players) {
        player.state_updated_at_ms = 0;
    }
    alerts.update_players(settings, &stale);
    assert!(!alerts.has_notice());

}

#[test]
fn carried_or_hooked_release_does_not_rearm_a_down_notice() {

    let settings = ViolenceDistrictAlertSettings { survivor_downed: true, ..enabled() };
    for held in [PlayerLifeState::Carried, PlayerLifeState::Hooked] {
        let mut alerts = AlertState::default();
        alerts.update_players(settings, &survivors(1, 1_000, PlayerLifeState::Alive));
        alerts.update_players(settings, &survivors(2, 1_010, PlayerLifeState::Downed));
        assert!(alerts.has_notice());
        alerts.update_players(settings, &survivors(3, 1_020, held));
        assert!(!alerts.has_notice());
        alerts.update_players(settings, &survivors(4, 1_030, PlayerLifeState::Downed));
        assert!(!alerts.has_notice(), "release from {held:?} is not a new down");
        alerts.update_players(settings, &survivors(5, 1_040, PlayerLifeState::Injured));
        alerts.update_players(settings, &survivors(6, 1_050, PlayerLifeState::Downed));
        for _ in 0..2 {
            let token = alerts.take_survivor_downed().expect("recovery rearms a real down");
            assert_eq!(token.observed_at_ms, 1_050);
        }
        assert!(!alerts.has_notice());
    }

}

}

}
