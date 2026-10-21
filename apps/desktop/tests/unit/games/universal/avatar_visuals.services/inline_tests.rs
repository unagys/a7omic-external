use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bytemuck::{Pod, bytes_of};

use super::*;
use crate::process::{ProcessError, ProcessWrite};

#[derive(Default)]
struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    reads: AtomicUsize,
    child_reads: AtomicUsize,
    writes: AtomicUsize,
    fail_write: AtomicBool,
    partial_write: AtomicBool,
}

impl Memory {
    fn put<T: Pod>(&self, address: usize, value: T) {

        self.put_bytes(address, bytes_of(&value));

    }

    fn put_bytes(&self, address: usize, value: &[u8]) {

        let mut bytes = self.bytes.lock().unwrap();
        for (index, byte) in value.iter().enumerate() {
            bytes.insert(address + index, *byte);
        }

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, Ordering::Relaxed);
        if address == 0x3000 + offsets::instance::children_start() {
            self.child_reads.fetch_add(1, Ordering::Relaxed);
        }
        let bytes = self.bytes.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *bytes.get(&(address + index)).ok_or(ProcessError::InvalidString)?;
        }
        Ok(())

    }
}

impl ProcessWrite for Memory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        if self.fail_write.load(Ordering::Relaxed) {
            return Err(ProcessError::WriteUnavailable);
        }
        self.writes.fetch_add(1, Ordering::Relaxed);
        if self.partial_write.load(Ordering::Relaxed) {

            self.put_bytes(address, &buffer[..2]);
            return Err(ProcessError::PartialTransfer { address, actual: 2, expected: buffer.len() });

        }
        self.put_bytes(address, buffer);
        Ok(())

    }
}

fn fixture(value: f32) -> (Memory, HeadTarget) {

    let memory = Memory::default();
    let target = HeadTarget {
        player: 0x1000,
        workspace: 0x2000,
        character: 0x3000,
        character_descriptor: 0x7000,
        head: 0x4000,
        descriptor: 0x5000,
        name_container: 0x6000,
        primitive: 0x8000,
    };
    memory.put(target.player + offsets::player::model_instance(), target.character);
    memory.put(target.character + offsets::instance::parent(), target.workspace);
    memory.put(target.character + offsets::instance::class_descriptor(), target.character_descriptor);
    memory.put(target.head + offsets::instance::parent(), target.character);
    memory.put(target.head + offsets::instance::class_descriptor(), target.descriptor);
    memory.put(target.head + offsets::instance::name_container(), target.name_container);
    memory.put(target.head + offsets::base_part::primitive(), target.primitive);
    memory.put(target.modifier_address().unwrap(), value);
    (memory, target)

}

fn update(engine: &mut AvatarVisuals, memory: &Memory, enabled: bool, target: HeadTarget) -> AvatarVisualStateDto {

    engine.update(memory, (target.player, target.workspace), enabled, Some(target), None)

}

#[test]
fn disabled_features_do_not_read_or_write() {

    let memory = Memory::default();
    let mut cache = HeadCache::default();
    assert_eq!(
        cache.resolve(&memory, 0, 0, false, Instant::now()).unwrap(),
        None
    );
    let mut engine = AvatarVisuals::default();
    assert_eq!(
        engine.update(&memory, (0, 0), false, None, None).status,
        "disabled"
    );
    assert_eq!(memory.reads.load(Ordering::Relaxed), 0);
    assert_eq!(memory.writes.load(Ordering::Relaxed), 0);

}

#[test]
fn write_once_then_restore_original_visibility() {

    let (memory, target) = fixture(0.25);
    let mut engine = AvatarVisuals::default();
    assert_eq!(
        update(&mut engine, &memory, true, target).status,
        "write_confirmed"
    );
    for _ in 0..10 {
        update(&mut engine, &memory, true, target);
    }
    assert_eq!(memory.writes.load(Ordering::Relaxed), 1);
    assert_eq!(memory.child_reads.load(Ordering::Relaxed), 0);
    assert_eq!(
        update(&mut engine, &memory, false, target).status,
        "disabled"
    );
    assert_eq!(read_modifier(&memory, target).unwrap(), 0.25);
    assert_eq!(memory.writes.load(Ordering::Relaxed), 2);
    update(&mut engine, &memory, false, target);
    assert_eq!(memory.writes.load(Ordering::Relaxed), 2);

}

#[test]
fn detached_and_reused_parts_are_never_restored() {

    for offset in [
        offsets::instance::parent(),
        offsets::instance::class_descriptor(),
        offsets::base_part::primitive(),
    ] {

        let (memory, target) = fixture(0.0);
        let mut engine = AvatarVisuals::default();
        update(&mut engine, &memory, true, target);
        memory.put(target.head + offset, 0x9000usize);
        update(&mut engine, &memory, false, target);
        assert_eq!(memory.writes.load(Ordering::Relaxed), 1);
        assert!(engine.lease.is_none());

    }

}

#[test]
fn respawn_and_local_player_replacement_discard_old_leases() {

    let (memory, target) = fixture(0.0);
    let mut engine = AvatarVisuals::default();
    update(&mut engine, &memory, true, target);
    memory.put(target.player + offsets::player::model_instance(), 0x9000usize);
    update(&mut engine, &memory, false, target);
    assert_eq!(memory.writes.load(Ordering::Relaxed), 1);

    let (memory, target) = fixture(0.0);
    let mut engine = AvatarVisuals::default();
    update(&mut engine, &memory, true, target);
    engine.update(&memory, (0xa000, target.workspace), false, Some(target), None);
    assert_eq!(memory.writes.load(Ordering::Relaxed), 1);

}

#[test]
fn game_changes_are_preserved_until_a_new_toggle() {

    let (memory, target) = fixture(0.25);
    let mut engine = AvatarVisuals::default();
    update(&mut engine, &memory, true, target);
    memory.put(target.modifier_address().unwrap(), 0.5f32);
    for _ in 0..10 {
        assert_eq!(
            update(&mut engine, &memory, true, target).status,
            "overridden"
        );
    }
    update(&mut engine, &memory, false, target);
    assert_eq!(read_modifier(&memory, target).unwrap(), 0.5);
    assert_eq!(memory.writes.load(Ordering::Relaxed), 1);
    update(&mut engine, &memory, true, target);
    update(&mut engine, &memory, false, target);
    assert_eq!(read_modifier(&memory, target).unwrap(), 0.5);

}

#[test]
fn failed_restore_retains_original_for_retry() {

    let (memory, target) = fixture(0.25);
    let mut engine = AvatarVisuals::default();
    update(&mut engine, &memory, true, target);
    memory.fail_write.store(true, Ordering::Relaxed);
    assert_eq!(update(&mut engine, &memory, false, target).status, "error");
    assert!(engine.lease.is_some());
    memory.fail_write.store(false, Ordering::Relaxed);
    assert_eq!(
        update(&mut engine, &memory, false, target).status,
        "disabled"
    );
    assert_eq!(read_modifier(&memory, target).unwrap(), 0.25);

}

#[test]
fn partial_apply_can_restore_its_original_bytes() {

    let original = 0.123456f32;
    let (memory, target) = fixture(original);
    let mut engine = AvatarVisuals::default();
    memory.partial_write.store(true, Ordering::Relaxed);
    assert_eq!(update(&mut engine, &memory, true, target).status, "error");
    assert!(engine.lease.is_some());
    memory.partial_write.store(false, Ordering::Relaxed);
    update(&mut engine, &memory, false, target);
    assert_eq!(
        read_modifier(&memory, target).unwrap().to_bits(),
        original.to_bits()
    );

}

#[test]
fn invalid_scalar_is_rejected_before_a_write() {

    for value in [f32::NAN, f32::INFINITY, -1.0, 2.0] {

        let (memory, target) = fixture(value);
        let mut engine = AvatarVisuals::default();
        assert_eq!(update(&mut engine, &memory, true, target).status, "error");
        assert_eq!(memory.writes.load(Ordering::Relaxed), 0);

    }

}

#[test]
fn cached_discovery_does_not_enumerate_children() {

    let (memory, target) = fixture(0.0);
    let mut cache = HeadCache {
        target: Some(target),
        owner: Some((target.player, target.workspace, target.character)),
        retry_at: None,
    };
    for _ in 0..10 {
        assert_eq!(
            cache
                .resolve(
                    &memory,
                    target.player,
                    target.workspace,
                    true,
                    Instant::now()
                )
                .unwrap(),
            Some(target)
        );
    }
    assert_eq!(memory.child_reads.load(Ordering::Relaxed), 0);

}

#[test]
fn missing_heads_use_bounded_worker_retries() {

    let (memory, target) = fixture(0.0);
    memory.put(target.character_descriptor + offsets::instance::class_name(), 0xa000usize);
    memory.put_bytes(0xa000, b"Model");
    memory.put(0xa000 + offsets::misc::string_length(), 5u64);
    memory.put(target.character + offsets::instance::children_start(), 0xb000usize);
    memory.put(0xb000, 0xc000usize);
    memory.put(0xb000 + offsets::instance::children_end(), 0xc000usize);
    let mut cache = HeadCache::default();
    let now = Instant::now();
    for index in 0..10 {
        assert_eq!(
            cache
                .resolve(
                    &memory,
                    target.player,
                    target.workspace,
                    true,
                    now + Duration::from_millis(index)
                )
                .unwrap(),
            None
        );
    }
    assert_eq!(memory.child_reads.load(Ordering::Relaxed), 1);
    cache.resolve(&memory, target.player, target.workspace, true, now + discovery_retry).unwrap();
    assert_eq!(memory.child_reads.load(Ordering::Relaxed), 2);

}

#[test]
fn partial_restore_retains_the_original_for_retry() {

    let original = 0.123456f32;
    let (memory, target) = fixture(original);
    let mut engine = AvatarVisuals::default();
    update(&mut engine, &memory, true, target);
    memory.partial_write.store(true, Ordering::Relaxed);
    assert_eq!(update(&mut engine, &memory, false, target).status, "error");
    assert!(engine.lease.is_some());
    memory.partial_write.store(false, Ordering::Relaxed);
    assert_eq!(
        update(&mut engine, &memory, false, target).status,
        "disabled"
    );
    assert_eq!(
        read_modifier(&memory, target).unwrap().to_bits(),
        original.to_bits()
    );

}

#[test]
fn discovers_head_once_and_invalidates_reparenting() {

    let (memory, target) = fixture(0.0);
    memory.put(target.character_descriptor + offsets::instance::class_name(), 0xa000usize);
    memory.put_bytes(0xa000, b"Model");
    memory.put(0xa000 + offsets::misc::string_length(), 5u64);
    memory.put(target.character + offsets::instance::children_start(), 0xb000usize);
    memory.put(0xb000, 0xc000usize);
    memory.put(0xb000 + offsets::instance::children_end(), 0xc010usize);
    memory.put(0xc000, target.head);
    memory.put(target.descriptor + offsets::instance::class_name(), 0xd000usize);
    memory.put_bytes(0xd000, b"MeshPart");
    memory.put(0xd000 + offsets::misc::string_length(), 8u64);
    let name = target.name_container + offsets::instance::name();
    memory.put_bytes(name, b"Head");
    memory.put(name + offsets::misc::string_length(), 4u64);
    let mut cache = HeadCache::default();
    let now = Instant::now();
    for _ in 0..10 {
        assert_eq!(
            cache
                .resolve(&memory, target.player, target.workspace, true, now)
                .unwrap(),
            Some(target)
        );
    }
    assert_eq!(memory.child_reads.load(Ordering::Relaxed), 1);
    memory.put(target.head + offsets::instance::parent(), 0x9000usize);
    assert_eq!(
        cache
            .resolve(&memory, target.player, target.workspace, true, now)
            .unwrap(),
        None
    );
    assert_eq!(memory.child_reads.load(Ordering::Relaxed), 2);

}

#[test]
fn oversized_child_lists_are_not_traversed() {

    let (memory, target) = fixture(0.0);
    memory.put(target.character_descriptor + offsets::instance::class_name(), 0xa000usize);
    memory.put_bytes(0xa000, b"Model");
    memory.put(0xa000 + offsets::misc::string_length(), 5u64);
    memory.put(target.character + offsets::instance::children_start(), 0xb000usize);
    memory.put(0xb000, 0xc000usize);
    memory.put(0xb000 + offsets::instance::children_end(), 0xc000usize + (max_children + 1) * 0x10);
    let mut cache = HeadCache::default();
    assert!(
        cache
            .resolve(
                &memory,
                target.player,
                target.workspace,
                true,
                Instant::now()
            )
            .is_err()
    );
    assert_eq!(memory.child_reads.load(Ordering::Relaxed), 1);
    assert_eq!(memory.writes.load(Ordering::Relaxed), 0);

}
