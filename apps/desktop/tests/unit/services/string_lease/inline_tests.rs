use std::sync::Mutex;

use crate::process::{ProcessError, ProcessIo, ProcessWrite};

use super::*;

struct FakeMemory(Mutex<Vec<u8>>);

impl FakeMemory {
    fn new() -> Self {

        Self(Mutex::new(vec![0; 0x400]))

    }

    fn heap_string(&self, address: usize, storage: usize, value: &str, capacity: usize) {

        let mut bytes = self.0.lock().unwrap();
        bytes[address..address + 8].copy_from_slice(&storage.to_ne_bytes());
        let length = address + offsets::misc::__string_length;
        bytes[length..length + 8].copy_from_slice(&(value.len() as u64).to_ne_bytes());
        bytes[length + 8..length + 16].copy_from_slice(&(capacity as u64).to_ne_bytes());
        bytes[storage..storage + value.len()].copy_from_slice(value.as_bytes());

    }
}

impl ProcessIo for FakeMemory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.0.lock().unwrap();
        let Some(source) = bytes.get(address..address + buffer.len()) else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        buffer.copy_from_slice(source);
        Ok(())

    }
}

impl ProcessWrite for FakeMemory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        let mut bytes = self.0.lock().unwrap();
        let Some(target) = bytes.get_mut(address..address + buffer.len()) else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        target.copy_from_slice(buffer);
        Ok(())

    }
}

#[test]
fn applies_reapplies_and_restores_a_heap_string() {

    let memory = FakeMemory::new();
    let original = "rbxassetid://100000001";
    let first = "rbxassetid://162001887";
    let second = "rbxassetid://159454299";
    memory.heap_string(0x40, 0x180, original, 31);
    let mut lease = StringLease::default();

    assert_eq!(lease.apply(&memory, 0x40, first), Ok(true));
    assert_eq!(read_string(&memory, 0x40).unwrap(), first);
    assert_eq!(lease.ensure(&memory, 0x40, first), Ok(false));
    assert_eq!(lease.apply(&memory, 0x40, second), Ok(true));
    assert_eq!(lease.restore(&memory), Ok(true));
    assert_eq!(read_string(&memory, 0x40).unwrap(), original);

}

#[test]
fn rejects_growth_past_the_existing_allocation_without_corrupting_it() {

    let memory = FakeMemory::new();
    let original = "rbxassetid://100000001";
    memory.heap_string(0x40, 0x180, original, original.len());
    let mut lease = StringLease::default();

    let error = lease.apply(&memory, 0x40, "rbxassetid://10000000000000000000").unwrap_err();
    assert!(error.contains("existing Roblox allocation"), "{error}");
    assert_eq!(lease.restore(&memory), Ok(true));
    assert_eq!(read_string(&memory, 0x40).unwrap(), original);

}
