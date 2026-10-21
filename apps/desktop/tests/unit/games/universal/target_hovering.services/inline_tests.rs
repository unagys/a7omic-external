use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use bytemuck::Pod;

use crate::process::{ProcessError, ProcessIo, ProcessWrite};

use super::*;

struct Memory {
    bytes: Mutex<Vec<u8>>,
    fail_once_at: AtomicUsize,
}

impl Memory {
    fn new(size: usize) -> Self {

        Self {
            bytes: Mutex::new(vec![0; size]),
            fail_once_at: AtomicUsize::new(0),
        }

    }

    fn set<T: Pod>(&self, address: usize, value: T) {

        let bytes = bytemuck::bytes_of(&value);

        self.bytes.lock().unwrap()[address..address + bytes.len()].copy_from_slice(bytes);

    }

    fn fail_once_at(&self, address: usize) {

        self.fail_once_at.store(address, Ordering::Release);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.bytes.lock().unwrap();
        let source = bytes.get(address..address + buffer.len()).ok_or(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: buffer.len(),
        })?;

        buffer.copy_from_slice(source);
        Ok(())

    }
}

impl ProcessWrite for Memory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        if self.fail_once_at.compare_exchange(address, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            return Err(ProcessError::WriteUnavailable);
        }
        let mut bytes = self.bytes.lock().unwrap();
        let expected = buffer.len();
        let target = bytes.get_mut(address..address + expected).ok_or(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected,
        })?;

        target.copy_from_slice(buffer);
        Ok(())

    }
}

#[test]
fn applies_and_reads_back_the_orbit_destination() {

    let memory = Memory::new(0x2000);
    let part = 0x100;
    let primitive = 0x1000;
    let destination = Vec3 { x: 4.0, y: 5.0, z: 6.0 };

    memory.set(part + offsets::base_part::__primitive, primitive);
    memory.set(primitive + offsets::primitive::__position, Vec3 { x: 1.0, y: 2.0, z: 3.0 });
    memory.set(primitive + offsets::primitive::__assembly_linear_velocity, Vec3 { x: 7.0, y: 8.0, z: 9.0 });
    apply_position(&memory, part, destination).unwrap();

    assert_eq!(
        read_value::<Vec3>(&memory, primitive + offsets::primitive::__position).unwrap(),
        destination
    );
    assert_eq!(
        read_value::<Vec3>(
            &memory,
            primitive + offsets::primitive::__assembly_linear_velocity
        )
        .unwrap(),
        Vec3::default()
    );

}

#[test]
fn failed_position_write_rolls_velocity_back() {

    let memory = Memory::new(0x2000);
    let part = 0x100;
    let primitive = 0x1000;
    let original_position = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
    let original_velocity = Vec3 { x: 7.0, y: 8.0, z: 9.0 };

    memory.set(part + offsets::base_part::__primitive, primitive);
    memory.set(primitive + offsets::primitive::__position, original_position);
    memory.set(primitive + offsets::primitive::__assembly_linear_velocity, original_velocity);
    memory.fail_once_at(primitive + offsets::primitive::__position);

    assert!(
        apply_position(
            &memory,
            part,
            Vec3 {
                x: 4.0,
                y: 5.0,
                z: 6.0,
            },
        )
        .is_err()
    );
    assert_eq!(
        read_value::<Vec3>(&memory, primitive + offsets::primitive::__position).unwrap(),
        original_position
    );
    assert_eq!(
        read_value::<Vec3>(
            &memory,
            primitive + offsets::primitive::__assembly_linear_velocity
        )
        .unwrap(),
        original_velocity
    );

}

#[test]
fn closest_target_rejects_the_local_actor_and_teammates() {

    let settings = UniversalTargetHoveringSettings::default();
    let bounds = WindowBounds { width: 100, height: 100, ..Default::default() };
    let matrix = Mat4 {
        data: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -0.1, 0.0, 0.0, 1.0, 0.0],
    };
    let actor = |address, x, local, teammate| PlayerData {
        key: PlayerKey { player_address: address, generation: 1 },
        position: Some(Vec3 { x, y: 0.0, z: 10.0 }),
        health: 100.0,
        teammate,
        control: crate::services::players::PlayerControlState { profile_actor: local, ..Default::default() },
        ..Default::default()
    };
    let players = [
        actor(1, 0.0, true, false),
        actor(2, 0.1, false, true),
        actor(3, 0.3, false, false),
    ];

    assert_eq!(
        closest_target(
            &players,
            matrix,
            bounds,
            Vec2 { x: 50.0, y: 50.0 },
            &settings
        )
        .unwrap()
        .key
        .player_address,
        3
    );

}
