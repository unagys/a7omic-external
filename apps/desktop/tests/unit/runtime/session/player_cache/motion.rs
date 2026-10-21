#![allow(non_upper_case_globals)]

use super::*;
use bytemuck::{Pod, bytes_of};
use crate::process::ProcessError;
use crate::services::players::{PlayerMotionTarget, PlayerSnapshot};
use crate::shared::math::{Mat3, Vec3};
use std::collections::VecDeque;
use std::sync::Mutex;

const head: usize = 0x20000;
const hand: usize = 0x30000;
const root: usize = 0x40000;
const head_primitive: usize = 0x50000;
const root_primitive: usize = 0x60000;
const local_root: usize = 0x70000;
const local_primitive: usize = 0x80000;
const local_player: usize = 0xa0000;
const local_character: usize = 0xb0000;

#[derive(Default)]
struct Memory {
    bytes: HashMap<usize, u8>,
    reads: Mutex<Vec<usize>>,
    bindings: Mutex<HashMap<usize, VecDeque<usize>>>,
}

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {

        self.bytes.extend(bytes_of(&value).iter().enumerate().map(|(index, byte)| (address + index, *byte)));

    }

    fn fixture() -> Self {

        let mut memory = Self::default();
        memory.set(root + offsets::base_part::primitive(), root_primitive);
        memory.set(root_primitive + offsets::primitive::position(), Vec3 { x: 1.0, y: 0.0, z: 0.0 });
        memory.set(root_primitive + offsets::primitive::assembly_linear_velocity(), Vec3::default());
        memory.set(local_root + offsets::base_part::primitive(), local_primitive);
        memory.set(local_primitive + offsets::primitive::position(), Vec3::default());
        memory.set(local_player + offsets::player::model_instance(), local_character);
        memory.set(local_root + offsets::instance::parent(), local_character);
        memory.set(head + offsets::instance::parent(), 100usize);
        memory.set(root + offsets::instance::parent(), 100usize);
        memory.set(10 + offsets::player::model_instance(), 100usize);
        memory

    }

    fn other_player(&mut self, player: &PlayerMotionTarget) -> PlayerMotionTarget {

        let shift = 0x100000;
        let mut other = player.clone();
        other.key.player_address += shift;
        other.character_address += shift;
        self.set(other.key.player_address + offsets::player::model_instance(), other.character_address);
        for address in other.part_addresses.values_mut() {
            *address += shift;
        }
        for name in ["Head", "HumanoidRootPart"] {
            self.set(other.part_addresses[name] + offsets::instance::parent(), other.character_address);
        }
        let primitive = root_primitive + shift;
        self.set(other.part_addresses["HumanoidRootPart"] + offsets::base_part::primitive(), primitive);
        self.set(primitive + offsets::primitive::position(), Vec3 { x: 1.0, y: 0.0, z: 0.0 });
        self.set(primitive + offsets::primitive::assembly_linear_velocity(), Vec3::default());

        other

    }

    fn change_binding_during_sample(&self, part: usize, before: usize, after: usize) {

        let address = part + offsets::base_part::primitive();
        self.change_value_during_sample(address, before, after);

    }

    fn change_value_during_sample(&self, address: usize, before: usize, after: usize) {

        self.bindings.lock().unwrap().insert(address, VecDeque::from([before, after]));

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.lock().unwrap().push(address);
        if let Some(value) = self.bindings.lock().unwrap().get_mut(&address).and_then(VecDeque::pop_front) {

            buffer.copy_from_slice(&value.to_le_bytes());
            return Ok(());

        }
        let expected = buffer.len();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = self.bytes.get(&(address + index)).copied().ok_or(ProcessError::PartialTransfer {
                address,
                actual: index,
                expected,
            })?;
        }
        Ok(())

    }
}

fn request(full: bool) -> MotionScanRequest {

    let part_addresses = [("Head", head), ("LeftHand", hand), ("HumanoidRootPart", root)]
        .into_iter()
        .map(|(name, address)| (name.to_string(), address))
        .collect();
    let player = PlayerSnapshot {
        key: PlayerKey { player_address: 10, generation: 1 },
        character_address: 100,
        parts_generation: 1,
        distance: Some(99.0),
        part_addresses,
        ..Default::default()
    };

    MotionScanRequest {
        local_player_address: local_player,
        local_character_address: local_character,
        local_root_address: 0,
        local_generation: 1,
        players: PlayerMotionRoster { players: Arc::from(vec![PlayerMotionTarget::from(&player)]) },
        selection: MotionSelection {
            locked: None,
            full,
            full_target: None,
            full_marked: Vec::new(),
        },
    }

}

#[test]
fn scan_keeps_failed_selected_entries_and_omits_unselected_entries() {

    let memory = Memory::fixture();
    let scan = scan_motion(&memory, request(false)).unwrap();
    let sample = &scan.samples[0];

    assert_eq!(sample.parts["Head"], PlayerPartMotion::default());
    assert!(!sample.parts.contains_key("LeftHand"));
    assert!(!sample.rotations_requested);
    assert_eq!(sample.position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));
    assert_eq!(sample.parts["HumanoidRootPart"].position, sample.position);
    assert_eq!(scan.local_position, None);
    assert_eq!(sample.distance, None);
    assert!(!memory.reads.lock().unwrap().contains(&(hand + offsets::base_part::primitive())));

}

#[test]
fn full_scan_records_position_when_rotation_read_fails() {

    let mut memory = Memory::fixture();
    let position = Vec3 { x: 42.0, y: 0.0, z: 0.0 };
    memory.set(head + offsets::base_part::primitive(), head_primitive);
    memory.set(head_primitive + offsets::primitive::position(), position);

    let scan = scan_motion(&memory, request(true)).unwrap();
    let sample = &scan.samples[0];

    assert_eq!(sample.parts["Head"], PlayerPartMotion { position: Some(position), rotation: None });
    assert_eq!(sample.parts["LeftHand"], PlayerPartMotion::default());
    assert!(sample.rotations_requested);
    assert!(memory.reads.lock().unwrap().contains(&(head_primitive + offsets::primitive::rotation())));

}

#[test]
fn active_dribbler_gets_full_motion_only_for_the_current_character() {

    let memory = Memory::fixture();
    let mut current = request(false);
    current.selection.full_marked.push((PlayerKey { player_address: 10, generation: 1 }, 100));
    let scan = scan_motion(&memory, current).unwrap();
    assert!(scan.samples[0].rotations_requested);
    assert!(scan.samples[0].parts.contains_key("LeftHand"));
    let mut replaced = request(false);
    replaced.selection.full_marked.push((PlayerKey { player_address: 10, generation: 1 }, 101));
    let scan = scan_motion(&memory, replaced).unwrap();
    assert!(!scan.samples[0].rotations_requested);
    assert!(!scan.samples[0].parts.contains_key("LeftHand"));

}

#[test]
fn a_later_full_scan_recovers_both_fields_after_read_failure() {

    let mut memory = Memory::fixture();
    let failed = scan_motion(&memory, request(true)).unwrap();
    let position = Vec3 { x: 42.0, y: 0.0, z: 0.0 };
    let rotation = Mat3 { data: [1.0; 9] };

    memory.set(head + offsets::base_part::primitive(), head_primitive);
    memory.set(head_primitive + offsets::primitive::position(), position);
    memory.set(head_primitive + offsets::primitive::rotation(), rotation);
    let recovered = scan_motion(&memory, request(true)).unwrap();

    assert_eq!(failed.samples[0].parts["Head"], PlayerPartMotion::default());
    assert_eq!(recovered.samples[0].parts["Head"], PlayerPartMotion { position: Some(position), rotation: Some(rotation) });

}

#[test]
fn distance_uses_successful_local_and_remote_root_reads() {

    let memory = Memory::fixture();
    let mut request = request(false);
    request.local_root_address = local_root;
    request.local_generation = 42;

    let scan = scan_motion(&memory, request).unwrap();

    assert_eq!(scan.local_position, Some(Vec3::default()));
    assert_eq!(scan.local_root_address, local_root);
    assert_eq!(scan.local_generation, 42);
    assert_eq!(scan.samples[0].distance, Some(1.0));

}

#[test]
fn failed_remote_root_clears_distance_instead_of_reusing_roster_distance() {

    let mut memory = Memory::fixture();
    let mut request = request(false);
    request.local_root_address = local_root;
    memory.bytes.remove(&(root_primitive + offsets::primitive::position()));

    let scan = scan_motion(&memory, request).unwrap();

    assert_eq!(scan.local_position, Some(Vec3::default()));
    assert_eq!(scan.samples[0].position, None);
    assert_eq!(scan.samples[0].distance, None);
    assert_eq!(scan.samples[0].parts["HumanoidRootPart"].position, None);

}

#[test]
fn failed_local_root_clears_distance_but_keeps_remote_motion() {

    let mut memory = Memory::fixture();
    let mut first = request(false);
    first.local_root_address = local_root;
    let before = scan_motion(&memory, first).unwrap();
    assert_eq!(before.samples[0].distance, Some(1.0));

    memory.bytes.remove(&(local_primitive + offsets::primitive::position()));
    let mut second = request(false);
    second.local_root_address = local_root;
    let failed = scan_motion(&memory, second).unwrap();

    assert_eq!(failed.local_position, None);
    assert_eq!(failed.samples[0].position, before.samples[0].position);
    assert_eq!(failed.samples[0].root_velocity, before.samples[0].root_velocity);
    assert_eq!(failed.samples[0].distance, None);

}

#[test]
fn root_replacement_uses_new_motion_while_old_allocation_remains_readable() {

    let mut memory = Memory::fixture();
    let before = scan_motion(&memory, request(false)).unwrap();
    let replacement = 0x90000;
    let position = Vec3 { x: 12.0, y: 0.0, z: 0.0 };
    let velocity = Vec3 { x: 3.0, y: 4.0, z: 0.0 };
    memory.set(root + offsets::base_part::primitive(), replacement);
    memory.set(replacement + offsets::primitive::position(), position);
    memory.set(replacement + offsets::primitive::assembly_linear_velocity(), velocity);
    memory.reads.lock().unwrap().clear();

    let mut next = request(false);
    next.local_root_address = local_root;
    let after = scan_motion(&memory, next).unwrap();
    let sample = &after.samples[0];

    assert_ne!(sample.position, before.samples[0].position);
    assert_eq!(sample.position, Some(position));
    assert_eq!(sample.root_velocity, Some(velocity));
    assert_eq!(sample.distance, Some(12.0));
    assert!(!memory.reads.lock().unwrap().contains(&(root_primitive + offsets::primitive::position())));

}

#[test]
fn local_replacement_updates_distance_without_reusing_old_position() {

    let mut memory = Memory::fixture();
    let mut first = request(false);
    first.local_root_address = local_root;
    assert_eq!(scan_motion(&memory, first).unwrap().samples[0].distance, Some(1.0));
    let replacement = 0x90000;
    let position = Vec3 { x: 11.0, y: 0.0, z: 0.0 };
    memory.set(local_root + offsets::base_part::primitive(), replacement);
    memory.set(replacement + offsets::primitive::position(), position);
    memory.reads.lock().unwrap().clear();

    let mut next = request(false);
    next.local_root_address = local_root;
    let after = scan_motion(&memory, next).unwrap();

    assert_eq!(after.local_position, Some(position));
    assert_eq!(after.samples[0].distance, Some(10.0));
    assert!(!memory.reads.lock().unwrap().contains(&(local_primitive + offsets::primitive::position())));

}

#[test]
fn full_part_replacement_uses_rotation_from_current_binding() {

    let mut memory = Memory::fixture();
    let position = Vec3 { x: 2.0, y: 0.0, z: 0.0 };
    let rotation = Mat3 { data: [1.0; 9] };
    memory.set(head + offsets::base_part::primitive(), head_primitive);
    memory.set(head_primitive + offsets::primitive::position(), position);
    memory.set(head_primitive + offsets::primitive::rotation(), rotation);
    let before = scan_motion(&memory, request(true)).unwrap();
    let replacement = 0x90000;
    let new_position = Vec3 { x: 20.0, y: 0.0, z: 0.0 };
    let new_rotation = Mat3 { data: [2.0; 9] };
    memory.set(head + offsets::base_part::primitive(), replacement);
    memory.set(replacement + offsets::primitive::position(), new_position);
    memory.set(replacement + offsets::primitive::rotation(), new_rotation);

    let after = scan_motion(&memory, request(true)).unwrap();

    assert_eq!(before.samples[0].parts["Head"], PlayerPartMotion { position: Some(position), rotation: Some(rotation) });
    assert_eq!(after.samples[0].parts["Head"], PlayerPartMotion { position: Some(new_position), rotation: Some(new_rotation) });

}

#[test]
fn missing_or_zero_root_binding_does_not_reuse_readable_motion() {

    for missing in [false, true] {

        let mut memory = Memory::fixture();
        assert!(scan_motion(&memory, request(false)).unwrap().samples[0].position.is_some());
        if missing {
            memory.bytes.remove(&(root + offsets::base_part::primitive()));
        } else {
            memory.set(root + offsets::base_part::primitive(), 0usize);
        }
        let mut next = request(false);
        next.local_root_address = local_root;
        let after = scan_motion(&memory, next).unwrap();
        let sample = &after.samples[0];

        assert_eq!(sample.position, None);
        assert_eq!(sample.root_velocity, None);
        assert_eq!(sample.distance, None);
        assert_eq!(sample.parts["HumanoidRootPart"], PlayerPartMotion::default());

    }

}

#[test]
fn changing_root_binding_during_sample_discards_motion_and_recovers_next_tick() {

    let mut memory = Memory::fixture();
    let replacement = 0x90000;
    let position = Vec3 { x: 30.0, y: 0.0, z: 0.0 };
    let velocity = Vec3 { x: 5.0, y: 0.0, z: 0.0 };
    memory.set(root + offsets::base_part::primitive(), replacement);
    memory.set(replacement + offsets::primitive::position(), position);
    memory.set(replacement + offsets::primitive::assembly_linear_velocity(), velocity);
    memory.change_binding_during_sample(root, root_primitive, replacement);
    let mut changing = request(false);
    changing.local_root_address = local_root;

    let rejected = scan_motion(&memory, changing).unwrap();
    let mut stable = request(false);
    stable.local_root_address = local_root;
    let recovered = scan_motion(&memory, stable).unwrap();

    assert_eq!(rejected.samples[0].position, None);
    assert_eq!(rejected.samples[0].root_velocity, None);
    assert_eq!(rejected.samples[0].distance, None);
    assert_eq!(rejected.samples[0].parts["HumanoidRootPart"], PlayerPartMotion::default());
    assert_eq!(recovered.samples[0].position, Some(position));
    assert_eq!(recovered.samples[0].root_velocity, Some(velocity));
    assert_eq!(recovered.samples[0].distance, Some(30.0));

}

#[test]
fn changing_head_binding_during_sample_discards_position_and_rotation() {

    let mut memory = Memory::fixture();
    memory.set(head_primitive + offsets::primitive::position(), Vec3 { x: 2.0, y: 0.0, z: 0.0 });
    memory.set(head_primitive + offsets::primitive::rotation(), Mat3 { data: [1.0; 9] });
    memory.change_binding_during_sample(head, head_primitive, 0x90000);

    let rejected = scan_motion(&memory, request(true)).unwrap();

    assert_eq!(rejected.samples[0].parts["Head"], PlayerPartMotion::default());
    assert!(rejected.samples[0].position.is_some());

}

#[test]
fn changing_local_binding_during_sample_omits_distance_but_keeps_remote_motion() {

    let memory = Memory::fixture();
    memory.change_binding_during_sample(local_root, local_primitive, 0x90000);
    let mut changing = request(false);
    changing.local_root_address = local_root;

    let rejected = scan_motion(&memory, changing).unwrap();

    assert_eq!(rejected.local_position, None);
    assert_eq!(rejected.samples[0].distance, None);
    assert_eq!(rejected.samples[0].position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));
    assert_eq!(rejected.samples[0].root_velocity, Some(Vec3::default()));

}

#[test]
fn detached_local_root_does_not_supply_fresh_motion() {

    let mut memory = Memory::fixture();
    let mut next = request(false);
    next.local_root_address = local_root;
    assert!(scan_motion(&memory, next).unwrap().local_position.is_some());

    memory.set(local_root + offsets::instance::parent(), 0usize);
    let mut detached = request(false);
    detached.local_root_address = local_root;
    let scan = scan_motion(&memory, detached).unwrap();

    assert_eq!(scan.local_position, None);
    assert_eq!(scan.samples[0].position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));
    assert_eq!(scan.samples[0].distance, None);

}

#[test]
fn replaced_local_character_does_not_reuse_old_root() {

    let mut memory = Memory::fixture();
    memory.set(local_player + offsets::player::model_instance(), 0xc0000usize);
    let mut next = request(false);
    next.local_root_address = local_root;
    let scan = scan_motion(&memory, next).unwrap();

    assert_eq!(scan.local_position, None);
    assert_eq!(scan.samples[0].distance, None);
    assert_eq!(scan.samples[0].position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));

}

#[test]
fn local_owner_change_during_sample_discards_position() {

    let memory = Memory::fixture();
    memory.change_value_during_sample(local_root + offsets::instance::parent(), local_character, 0xc0000);
    let mut next = request(false);
    next.local_root_address = local_root;
    let scan = scan_motion(&memory, next).unwrap();

    assert_eq!(scan.local_position, None);
    assert_eq!(scan.samples[0].distance, None);
    assert_eq!(scan.samples[0].position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));

}

#[test]
fn repeated_core_ticks_validate_bindings_without_enumerating_unselected_parts_or_hierarchy() {

    let mut memory = Memory::fixture();
    memory.set(head + offsets::base_part::primitive(), head_primitive);
    memory.set(head_primitive + offsets::primitive::position(), Vec3::default());
    for _ in 0..3 {

        let mut next = request(false);
        next.local_root_address = local_root;
        assert!(scan_motion(&memory, next).unwrap().samples[0].position.is_some());

    }
    let reads = memory.reads.lock().unwrap();
    for part in [head, root, local_root] {

        assert_eq!(reads.iter().filter(|address| **address == part + offsets::base_part::primitive()).count(), 6);
        assert_eq!(reads.iter().filter(|address| **address == part + offsets::instance::parent()).count(), 6);

    }
    assert_eq!(reads.iter().filter(|address| **address == 10 + offsets::player::model_instance()).count(), 6);
    let allowed = [
        head + offsets::base_part::primitive(),
        root + offsets::base_part::primitive(),
        local_root + offsets::base_part::primitive(),
        head_primitive + offsets::primitive::position(),
        root_primitive + offsets::primitive::position(),
        root_primitive + offsets::primitive::assembly_linear_velocity(),
        local_primitive + offsets::primitive::position(),
        local_player + offsets::player::model_instance(),
        local_root + offsets::instance::parent(),
        head + offsets::instance::parent(),
        root + offsets::instance::parent(),
        10 + offsets::player::model_instance(),
    ];

    assert!(reads.iter().all(|address| allowed.contains(address)));
    assert!(!reads.contains(&(hand + offsets::base_part::primitive())));

}

#[test]
fn outline_reads_full_motion_only_for_the_selected_player_in_each_generation() {

    let mut memory = Memory::fixture();
    let mut next = request(false);
    let mut players = next.players.players.to_vec();
    let other = memory.other_player(&players[0]);
    let other_hand = other.part_addresses["LeftHand"];
    players.push(other);
    next.selection.full_target = Some((players[0].key, players[0].character_address));
    next.players.players = players.into();
    let scan = scan_motion(&memory, next).unwrap();

    assert_eq!(scan.samples.len(), 2);
    assert!(scan.samples[0].rotations_requested);
    assert!(!scan.samples[1].rotations_requested);
    assert!(scan.samples[0].parts.contains_key("LeftHand"));
    assert!(!scan.samples[1].parts.contains_key("LeftHand"));
    assert!(scan.samples.iter().all(|sample| sample.position.is_some()));
    assert_eq!(memory.reads.lock().unwrap().iter().filter(|address| **address == hand + offsets::base_part::primitive()).count(), 1);
    assert!(!memory.reads.lock().unwrap().contains(&(other_hand + offsets::base_part::primitive())));

}

#[test]
fn replaced_outline_identity_does_not_read_full_motion_for_the_old_target() {

    for character_changed in [false, true] {

        let memory = Memory::fixture();
        let mut next = request(false);
        let player = &next.players.players[0];
        let mut key = player.key;
        let mut character = player.character_address;
        if character_changed {
            character += 1;
        } else {
            key.generation += 1;
        }
        next.selection.full_target = Some((key, character));
        let scan = scan_motion(&memory, next).unwrap();

        assert!(!scan.samples[0].rotations_requested);
        assert!(!scan.samples[0].parts.contains_key("LeftHand"));
        assert!(!memory.reads.lock().unwrap().contains(&(hand + offsets::base_part::primitive())));

    }

}

#[test]
fn full_esp_motion_keeps_all_players_selected_and_core_ticks_reduce_reads() {

    let mut memory = Memory::fixture();
    let mut full_request = request(true);
    let mut players = full_request.players.players.to_vec();
    let other = memory.other_player(&players[0]);
    let other_hand = other.part_addresses["LeftHand"];
    players.push(other);
    full_request.players.players = players.clone().into();
    let scan = scan_motion(&memory, full_request).unwrap();
    let full_reads = memory.reads.lock().unwrap().len();
    assert!(scan.samples.iter().all(|sample| sample.rotations_requested));
    for part in [hand, other_hand] {
        assert_eq!(memory.reads.lock().unwrap().iter().filter(|address| **address == part + offsets::base_part::primitive()).count(), 1);
    }

    memory.reads.lock().unwrap().clear();
    let mut target_request = request(false);
    target_request.selection.full_target = Some((players[0].key, players[0].character_address));
    target_request.players.players = players.into();
    let target_scan = scan_motion(&memory, target_request).unwrap();
    let target_reads = memory.reads.lock().unwrap().len();
    eprintln!("two-player motion reads: full={full_reads} selected_outline={target_reads}");
    assert!(target_reads < full_reads);
    assert_eq!(target_scan.samples.len(), scan.samples.len());

}

#[test]
fn detached_remote_root_clears_motion_without_reading_the_old_primitive() {

    for parent in [0usize, 101] {

        let mut memory = Memory::fixture();
        assert!(scan_motion(&memory, request(false)).unwrap().samples[0].position.is_some());
        memory.set(root + offsets::instance::parent(), parent);
        memory.reads.lock().unwrap().clear();
        let mut next = request(false);
        next.local_root_address = local_root;
        let scan = scan_motion(&memory, next).unwrap();
        let sample = &scan.samples[0];

        assert_eq!(sample.position, None);
        assert_eq!(sample.root_velocity, None);
        assert_eq!(sample.distance, None);
        assert_eq!(sample.parts["HumanoidRootPart"], PlayerPartMotion::default());
        assert!(!memory.reads.lock().unwrap().contains(&(root + offsets::base_part::primitive())));
        assert!(!memory.reads.lock().unwrap().contains(&(root_primitive + offsets::primitive::position())));

    }

}

#[test]
fn remote_root_owner_change_during_sample_discards_motion_and_recovers() {

    let memory = Memory::fixture();
    memory.change_value_during_sample(root + offsets::instance::parent(), 100, 101);
    let mut next = request(false);
    next.local_root_address = local_root;
    let rejected = scan_motion(&memory, next).unwrap();
    let recovered = scan_motion(&memory, request(false)).unwrap();

    assert_eq!(rejected.samples[0].position, None);
    assert_eq!(rejected.samples[0].root_velocity, None);
    assert_eq!(rejected.samples[0].distance, None);
    assert_eq!(rejected.samples[0].parts["HumanoidRootPart"], PlayerPartMotion::default());
    assert_eq!(recovered.samples[0].position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));
    assert_eq!(recovered.samples[0].root_velocity, Some(Vec3::default()));

}

#[test]
fn remote_head_owner_change_never_publishes_detached_position_or_rotation() {

    for during_sample in [false, true] {

        let mut memory = Memory::fixture();
        memory.set(head + offsets::base_part::primitive(), head_primitive);
        memory.set(head_primitive + offsets::primitive::position(), Vec3 { x: 2.0, y: 0.0, z: 0.0 });
        memory.set(head_primitive + offsets::primitive::rotation(), Mat3 { data: [1.0; 9] });
        if during_sample {
            memory.change_value_during_sample(head + offsets::instance::parent(), 100, 101);
        } else {
            memory.set(head + offsets::instance::parent(), 101usize);
        }
        let scan = scan_motion(&memory, request(true)).unwrap();

        assert_eq!(scan.samples[0].parts["Head"], PlayerPartMotion::default());
        assert!(scan.samples[0].position.is_some());
        if !during_sample {
            assert!(!memory.reads.lock().unwrap().contains(&(head + offsets::base_part::primitive())));
        }

    }

}

#[test]
fn nested_mesh_motion_preserves_its_accessory_parent() {

    let mut memory = Memory::fixture();
    let primitive = 0x90000;
    let position = Vec3 { x: 2.0, y: 0.0, z: 0.0 };
    let rotation = Mat3 { data: [1.0; 9] };
    memory.set(hand + offsets::instance::parent(), 0xc0000usize);
    memory.set(hand + offsets::base_part::primitive(), primitive);
    memory.set(primitive + offsets::primitive::position(), position);
    memory.set(primitive + offsets::primitive::rotation(), rotation);
    let mut next = request(true);
    Arc::make_mut(&mut next.players.players)[0]
        .part_addresses
        .insert("@mesh_accessory".to_owned(), hand);
    let scan = scan_motion(&memory, next).unwrap();

    assert_eq!(scan.samples[0].parts["@mesh_accessory"], PlayerPartMotion { position: Some(position), rotation: Some(rotation) });
    assert!(!memory.reads.lock().unwrap().contains(&(hand + offsets::instance::parent())));

}

#[test]
fn bot_core_motion_uses_character_ownership_without_a_player_binding() {

    let mut memory = Memory::fixture();
    for parent in [100usize, 0] {

        memory.set(root + offsets::instance::parent(), parent);
        let mut next = request(false);
        let player = &mut Arc::make_mut(&mut next.players.players)[0];
        player.bot = true;
        player.key.player_address = player.character_address;
        let scan = scan_motion(&memory, next).unwrap();

        assert_eq!(scan.samples[0].position.is_some(), parent == 100);
        assert!(!memory.reads.lock().unwrap().contains(&(100 + offsets::player::model_instance())));

    }

}

#[test]
fn replaced_remote_character_never_samples_readable_old_parts() {

    for binding in [0usize, 101] {

        let mut memory = Memory::fixture();
        memory.set(10 + offsets::player::model_instance(), binding);
        let scan = scan_motion(&memory, request(true)).unwrap();
        let sample = &scan.samples[0];
        let reads = memory.reads.lock().unwrap();

        assert_eq!(sample.position, None);
        assert_eq!(sample.root_velocity, None);
        assert_eq!(sample.distance, None);
        assert_eq!(sample.parts.len(), 3);
        assert!(sample.parts.values().all(|part| *part == PlayerPartMotion::default()));
        assert_eq!(reads.as_slice(), &[10 + offsets::player::model_instance()]);

    }

}

#[test]
fn remote_character_change_during_sample_discards_selected_motion_and_recovers() {

    let mut memory = Memory::fixture();
    let position = Vec3 { x: 2.0, y: 0.0, z: 0.0 };
    let rotation = Mat3 { data: [1.0; 9] };
    memory.set(head + offsets::base_part::primitive(), head_primitive);
    memory.set(head_primitive + offsets::primitive::position(), position);
    memory.set(head_primitive + offsets::primitive::rotation(), rotation);
    memory.change_value_during_sample(10 + offsets::player::model_instance(), 100, 101);
    let mut next = request(true);
    next.local_root_address = local_root;
    let rejected = scan_motion(&memory, next).unwrap();
    let recovered = scan_motion(&memory, request(true)).unwrap();
    let sample = &rejected.samples[0];

    assert!(rejected.local_position.is_some());
    assert_eq!(sample.position, None);
    assert_eq!(sample.root_velocity, None);
    assert_eq!(sample.distance, None);
    assert!(sample.parts.values().all(|part| *part == PlayerPartMotion::default()));
    assert_eq!(recovered.samples[0].position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));
    assert_eq!(recovered.samples[0].parts["Head"], PlayerPartMotion { position: Some(position), rotation: Some(rotation) });

}

#[test]
fn missing_or_overflowing_character_binding_never_reads_cached_parts() {

    for overflowing in [false, true] {

        let mut memory = Memory::fixture();
        let mut next = request(true);
        if overflowing {
            Arc::make_mut(&mut next.players.players)[0].key.player_address = usize::MAX;
        } else {
            memory.bytes.remove(&(10 + offsets::player::model_instance()));
        }
        let scan = scan_motion(&memory, next).unwrap();
        let sample = &scan.samples[0];
        let reads = memory.reads.lock().unwrap();

        assert_eq!(sample.position, None);
        assert_eq!(sample.root_velocity, None);
        assert_eq!(sample.distance, None);
        assert!(sample.parts.values().all(|part| *part == PlayerPartMotion::default()));
        assert_eq!(reads.len(), if overflowing { 0 } else { 1 });

    }

}

#[test]
fn one_replaced_character_preserves_the_other_players_motion() {

    let mut memory = Memory::fixture();
    let mut next = request(true);
    let mut players = next.players.players.to_vec();
    let other = memory.other_player(&players[0]);
    players.push(other);
    next.players.players = players.into();
    memory.set(10 + offsets::player::model_instance(), 101usize);
    let scan = scan_motion(&memory, next).unwrap();

    assert_eq!(scan.samples.len(), 2);
    assert_eq!(scan.samples[0].position, None);
    assert!(scan.samples[0].parts.values().all(|part| *part == PlayerPartMotion::default()));
    assert_eq!(scan.samples[1].position, Some(Vec3 { x: 1.0, y: 0.0, z: 0.0 }));
    assert_eq!(scan.samples[1].root_velocity, Some(Vec3::default()));
    assert!(scan.samples.iter().all(|sample| sample.rotations_requested));

}

#[test]
fn universal_idle_omits_full_pose_reads_and_enabled_esp_restores_them() {

    use crate::games::runtime::GameRuntime;

    let runtime = crate::games::universal::Runtime;
    let mut settings = crate::settings::AppSettings::default();
    let mut memory = Memory::fixture();
    let hand_primitive = 0xc0000;
    memory.set(head + offsets::base_part::primitive(), head_primitive);
    memory.set(head_primitive + offsets::primitive::position(), Vec3::default());
    memory.set(hand + offsets::base_part::primitive(), hand_primitive);
    memory.set(hand_primitive + offsets::primitive::position(), Vec3::default());
    for primitive in [head_primitive, hand_primitive, root_primitive] {
        memory.set(primitive + offsets::primitive::rotation(), Mat3 { data: [1.0; 9] });
    }

    let mut idle_request = request(runtime.demand(&settings).full_skeleton);
    idle_request.local_root_address = local_root;
    let idle = scan_motion(&memory, idle_request).unwrap();
    let idle_reads = memory.reads.lock().unwrap().clone();
    assert_eq!(idle.samples.len(), 1);
    assert!(idle.samples[0].position.is_some());
    assert!(idle.samples[0].root_velocity.is_some());
    assert!(idle.local_position.is_some());
    assert!(!idle.samples[0].rotations_requested);
    assert!(!idle.samples[0].parts.contains_key("LeftHand"));
    assert!(!idle_reads.contains(&(hand + offsets::base_part::primitive())));
    assert!(idle_reads.iter().all(|address| ![head_primitive, hand_primitive, root_primitive]
        .iter().any(|primitive| *address == primitive + offsets::primitive::rotation())));
    let velocity_read = usize::from(
        offsets::primitive::assembly_linear_velocity() != offsets::primitive::position() + std::mem::size_of::<Vec3>(),
    );
    assert_eq!(idle_reads.len(), 19 + velocity_read);

    memory.reads.lock().unwrap().clear();
    settings.universal.esp.enabled = true;
    let mut esp_request = request(runtime.demand(&settings).full_skeleton);
    esp_request.local_root_address = local_root;
    let esp = scan_motion(&memory, esp_request).unwrap();
    let esp_reads = memory.reads.lock().unwrap();
    assert_eq!(esp.samples.len(), idle.samples.len());
    assert_eq!(esp.samples[0].position, idle.samples[0].position);
    assert_eq!(esp.local_position, idle.local_position);
    assert!(esp.samples[0].rotations_requested);
    assert!(esp.samples[0].parts["LeftHand"].rotation.is_some());
    assert!(esp_reads.contains(&(hand + offsets::base_part::primitive())));
    assert_eq!(esp_reads.len(), 25 + velocity_read);

}

#[path = "motion_selection.rs"]
mod selection_tests;
