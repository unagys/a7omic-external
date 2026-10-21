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
    for name in ["LungeHold", "Idle", "AttackIdle", "AttackCooldown", "Walk", "Animation"] {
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

        self.bytes
            .lock()
            .unwrap()
            .extend(bytes_of(&value).iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn text(&self, address: usize, value: &str) {

        let data = if value.len() < 16 { address } else { address + 0x100 };
        if data != address {
            self.set(address, data);
        }
        self.bytes
            .lock()
            .unwrap()
            .extend(value.bytes().enumerate().map(|(index, byte)| (data + index, byte)));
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
            *target = *bytes.get(&(address + index)).ok_or(ProcessError::PartialTransfer {
                address,
                actual: index,
                expected,
            })?;
        }
        let mut mutation = self.mutation.lock().unwrap();
        if mutation.as_ref().is_some_and(|(trigger, _, _)| *trigger == address) {

            let (_, target, values) = mutation.take().unwrap();
            bytes.extend(values.into_iter().enumerate().map(|(index, byte)| (target + index, byte)));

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
    memory.set(__animator + offsets::animator::__active_animations, __sentinel);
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
    memory.text(__animation + offsets::misc::__animation_id, "rbxassetid://123456789");
    memory

}

#[test]
fn active_registry_finds_tracks_outside_the_instance_children_and_skips_streams() {

    let memory = fixture();
    let tracks = AnimationReader::default().read(&memory, __character).unwrap();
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
    memory.set(__track + offsets::animation_track::__animator, __animator + 0x100);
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
    memory.bytes.lock().unwrap().remove(&(__track + offsets::animation_track::__looped));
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
    *memory.mutation.lock().unwrap() =
        Some((__track + offsets::animation_track::__time_position, __node + 16, __stream.to_le_bytes().to_vec()));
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
