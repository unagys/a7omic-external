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
        self.set(address + offsets::misc::STRING_LENGTH, value.len() as u64);
    }

    fn class(&self, address: usize, value: &str) {
        let descriptor = address + 0x400;
        let name = address + 0x600;
        self.set(address + offsets::instance::CLASS_DESCRIPTOR, descriptor);
        self.set(descriptor + offsets::instance::CLASS_NAME, name);
        self.text(name, value);
    }

    fn child(&self, parent: usize, child: usize) {
        let listing = parent + 0x800;
        self.set(parent + offsets::instance::CHILDREN_START, listing);
        self.set(listing, listing + 0x100);
        self.set(listing + offsets::instance::CHILDREN_END, listing + 0x110);
        self.set(listing + 0x100, child);
        self.set(child + offsets::instance::PARENT, parent);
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

const __CHARACTER: usize = 0x1000;
const __HUMANOID: usize = 0x3000;
const __ANIMATOR: usize = 0x5000;
const __SENTINEL: usize = 0x7000;
const __NODE: usize = 0x8000;
const __STREAM_NODE: usize = 0x8100;
const __TRACK: usize = 0xa000;
const __STREAM: usize = 0xc000;
const __ANIMATION: usize = 0xe000;

fn fixture() -> Memory {
    let memory = Memory::default();
    memory.class(__CHARACTER, "Model");
    memory.class(__HUMANOID, "Humanoid");
    memory.class(__ANIMATOR, "Animator");
    memory.child(__CHARACTER, __HUMANOID);
    memory.child(__HUMANOID, __ANIMATOR);
    memory.set(
        __ANIMATOR + offsets::animator::ACTIVE_ANIMATIONS,
        __SENTINEL,
    );
    memory.set(__SENTINEL, [__NODE, __STREAM_NODE]);
    memory.set(__NODE, [__STREAM_NODE, __SENTINEL, __TRACK]);
    memory.set(__STREAM_NODE, [__SENTINEL, __NODE, __STREAM]);
    memory.class(__TRACK, "AnimationTrack");
    memory.class(__STREAM, "AnimationStreamTrack");
    memory.class(__ANIMATION, "Animation");
    memory.set(__TRACK + offsets::animation_track::ANIMATOR, __ANIMATOR);
    memory.set(__TRACK + offsets::animation_track::ANIMATION, __ANIMATION);
    memory.set(__TRACK + offsets::animation_track::IS_PLAYING, 1_u8);
    memory.set(__TRACK + offsets::animation_track::LOOPED, 0_u8);
    memory.set(__TRACK + offsets::animation_track::TIME_POSITION, 0.1_f32);
    memory.set(__TRACK + offsets::animation_track::SPEED, 1.0_f32);
    memory.text(
        __ANIMATION + offsets::misc::ANIMATION_ID,
        "rbxassetid://123456789",
    );
    memory
}

#[test]
fn active_registry_finds_tracks_outside_the_instance_children_and_skips_streams() {
    let memory = fixture();
    let tracks = AnimationReader::default()
        .read(&memory, __CHARACTER)
        .unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].address, __TRACK);
    assert_eq!(tracks[0].node, __NODE);
    assert_eq!(tracks[0].id, 123456789);
    assert_eq!(tracks[0].time_position, 0.1);
    assert!(tracks[0].playing);
    assert!(!tracks[0].looped);
}

#[test]
fn active_registry_distinguishes_a_verified_empty_ring_from_unknown_memory() {
    let memory = fixture();
    memory.set(__SENTINEL, [__SENTINEL, __SENTINEL]);
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .unwrap()
            .is_empty()
    );
    memory.set(__ANIMATOR + offsets::animator::ACTIVE_ANIMATIONS, 0_usize);
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .is_none()
    );
}

#[test]
fn active_registry_rejects_foreign_tracks_and_unreadable_or_non_boolean_fields() {
    let memory = fixture();
    memory.set(
        __TRACK + offsets::animation_track::ANIMATOR,
        __ANIMATOR + 0x100,
    );
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .is_none()
    );
    memory.set(__TRACK + offsets::animation_track::ANIMATOR, __ANIMATOR);
    memory.set(__TRACK + offsets::animation_track::LOOPED, 2_u8);
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .is_none()
    );
    memory
        .bytes
        .lock()
        .unwrap()
        .remove(&(__TRACK + offsets::animation_track::LOOPED));
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .is_none()
    );
}

#[test]
fn active_registry_rejects_changed_links_and_animator_ownership() {
    let memory = fixture();
    memory.set(__NODE, [__NODE, __SENTINEL, __TRACK]);
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .is_none()
    );
    memory.set(__NODE, [__STREAM_NODE, __SENTINEL, __TRACK]);
    memory.set(__ANIMATOR + offsets::instance::PARENT, __CHARACTER);
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .is_none()
    );
}

#[test]
fn active_registry_rejects_a_node_replaced_during_sampling() {
    let memory = fixture();
    *memory.mutation.lock().unwrap() = Some((
        __TRACK + offsets::animation_track::TIME_POSITION,
        __NODE + 16,
        __STREAM.to_le_bytes().to_vec(),
    ));
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .is_none()
    );
}

#[test]
fn active_registry_rejects_playback_flags_changed_during_sampling() {
    let memory = fixture();
    *memory.mutation.lock().unwrap() = Some((
        __TRACK + offsets::animation_track::TIME_POSITION,
        __TRACK + offsets::animation_track::IS_PLAYING,
        vec![0],
    ));
    assert!(
        AnimationReader::default()
            .read(&memory, __CHARACTER)
            .is_none()
    );
}
