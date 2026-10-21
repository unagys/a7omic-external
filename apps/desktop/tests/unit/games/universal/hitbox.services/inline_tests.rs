use std::sync::Mutex;

use bytemuck::Pod;

use crate::process::{ProcessError, ProcessIo, ProcessWrite};
use crate::services::players::PlayerKey;

use super::*;

struct Memory(Mutex<Vec<u8>>);

impl Memory {
    fn new(size: usize) -> Self {

        Self(Mutex::new(vec![0; size]))

    }

    fn set<T: Pod>(&self, address: usize, value: T) {

        let bytes = bytemuck::bytes_of(&value);

        self.0.lock().unwrap()[address..address + bytes.len()].copy_from_slice(bytes);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.0.lock().unwrap();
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

        let mut bytes = self.0.lock().unwrap();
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

fn player(part: usize, teammate: bool, local: bool) -> PlayerData {

    PlayerData {
        key: PlayerKey { player_address: part + 1, generation: 7 },
        user_id: Some(part as u64),
        name: "target".to_string(),
        health: 100.0,
        teammate,
        control: crate::services::players::PlayerControlState { profile_actor: local, ..Default::default() },
        part_addresses: [("Head".to_string(), part)].into(),
        parts: [("Head".to_string(), Vec3 { x: 0.0, y: 0.0, z: 5.0 })].into(),
        ..Default::default()
    }

}

#[test]
fn applies_and_restores_the_exact_original_size() {

    let memory = Memory::new(0x2000);
    let part = 0x100;
    let primitive = 0x1000;
    let original = Vec3 { x: 2.0, y: 1.0, z: 1.0 };

    memory.set(part + offsets::base_part::__primitive, primitive);
    memory.set(primitive + offsets::primitive::__size, original);
    let mut extender = HitboxExtender::default();
    let mut settings = UniversalHitboxSettings { enabled: true, ..Default::default() };

    extender.update_with(&memory, true, &[player(part, false, false)], &settings, Instant::now());
    assert_eq!(extender.state.status, "applied");
    assert_eq!(
        read_value::<Vec3>(&memory, primitive + offsets::primitive::__size).unwrap(),
        Vec3 {
            x: 8.0,
            y: 8.0,
            z: 8.0
        }
    );

    settings.enabled = false;
    extender.update_with(&memory, true, &[], &settings, Instant::now());
    assert_eq!(extender.state.status, "disabled");
    assert_eq!(
        read_value::<Vec3>(&memory, primitive + offsets::primitive::__size).unwrap(),
        original
    );

}

#[test]
fn team_check_never_writes_an_allied_player() {

    let memory = Memory::new(0x2000);
    let part = 0x100;
    let primitive = 0x1000;
    let original = Vec3 { x: 2.0, y: 1.0, z: 1.0 };

    memory.set(part + offsets::base_part::__primitive, primitive);
    memory.set(primitive + offsets::primitive::__size, original);
    let mut extender = HitboxExtender::default();
    let settings = UniversalHitboxSettings { enabled: true, ..Default::default() };

    extender.update_with(&memory, true, &[player(part, true, false)], &settings, Instant::now());
    assert_eq!(extender.state.status, "waiting_for_targets");
    assert_eq!(
        read_value::<Vec3>(&memory, primitive + offsets::primitive::__size).unwrap(),
        original
    );

}

#[test]
fn local_actor_is_never_modified_when_team_check_is_off() {

    let memory = Memory::new(0x2000);
    let part = 0x100;
    let primitive = 0x1000;
    let original = Vec3 { x: 2.0, y: 1.0, z: 1.0 };

    memory.set(part + offsets::base_part::__primitive, primitive);
    memory.set(primitive + offsets::primitive::__size, original);
    let mut extender = HitboxExtender::default();
    let settings = UniversalHitboxSettings { enabled: true, team_check: false, ..Default::default() };

    extender.update_with(&memory, true, &[player(part, false, true)], &settings, Instant::now());

    assert_eq!(extender.state.status, "waiting_for_targets");
    assert_eq!(extender.state.eligible_players, 0);
    assert_eq!(
        read_value::<Vec3>(&memory, primitive + offsets::primitive::__size).unwrap(),
        original
    );

}
