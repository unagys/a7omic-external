use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};

use super::*;

struct Memory {
    bytes: Mutex<Vec<u8>>,
    writes: Mutex<usize>,
}

impl Default for Memory {
    fn default() -> Self {

        Self { bytes: Mutex::new(vec![0; 0x10_000]), writes: Mutex::new(0) }

    }
}

impl Memory {
    fn set<T: Pod>(&self, address: usize, value: T) {

        let value = bytes_of(&value);
        self.bytes.lock().unwrap()[address..address + value.len()].copy_from_slice(value);

    }

    fn text(&self, address: usize, value: &str) {

        self.bytes.lock().unwrap()[address..address + value.len()].copy_from_slice(value.as_bytes());
        self.set(address + offsets::misc::__string_length, value.len() as u64);

    }

    fn class(&self, address: usize, value: &str) {

        let descriptor = address + 0x400;
        let name = address + 0x600;
        self.set(address + offsets::instance::__class_descriptor, descriptor);
        self.set(descriptor + offsets::instance::__class_name, name);
        self.text(name, value);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        buffer.copy_from_slice(&self.bytes.lock().unwrap()[address..address + buffer.len()]);
        Ok(())

    }
}

impl ProcessWrite for Memory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        self.bytes.lock().unwrap()[address..address + buffer.len()].copy_from_slice(buffer);
        *self.writes.lock().unwrap() += 1;
        Ok(())

    }
}

fn lighting_effect(memory: &Memory) -> (Effect, usize) {

    let data_model = 0x1000;
    let lighting = 0x3000;
    let address = 0x5000;
    memory.class(lighting, "Lighting");
    memory.class(address, "BlurEffect");
    memory.set(lighting + offsets::instance::__parent, data_model);
    memory.set(address + offsets::instance::__parent, lighting);
    (
        Effect {
            address,
            owner: Owner::Lighting { data_model, lighting },
            class: "BlurEffect",
            offset: offsets::blur_effect::__enabled,
        },
        address + offsets::blur_effect::__enabled,
    )

}

#[test]
fn detached_or_reused_lighting_effect_is_not_restored() {

    let memory = Memory::default();
    let (effect, enabled) = lighting_effect(&memory);
    memory.set(enabled, 1_u8);
    let mut lease = Lease { effect, value: ValueLease::default() };
    lease.value.ensure(&memory, enabled, 0).unwrap();
    let writes = *memory.writes.lock().unwrap();

    memory.class(effect.address, "Part");
    lease.restore(&memory).unwrap();

    assert_eq!(read_value::<u8>(&memory, enabled).unwrap(), 0);
    assert_eq!(*memory.writes.lock().unwrap(), writes);
    assert!(!lease.value.active());

}

#[test]
fn newer_game_effect_value_wins_during_restore() {

    let memory = Memory::default();
    let (effect, enabled) = lighting_effect(&memory);
    memory.set(enabled, 1_u8);
    let mut lease = Lease { effect, value: ValueLease::default() };
    lease.value.ensure(&memory, enabled, 0).unwrap();
    memory.set(enabled, 1_u8);
    let writes = *memory.writes.lock().unwrap();

    lease.restore(&memory).unwrap();

    assert_eq!(read_value::<u8>(&memory, enabled).unwrap(), 1);
    assert_eq!(*memory.writes.lock().unwrap(), writes);
    assert!(!lease.value.active());

}
