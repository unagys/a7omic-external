use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};

use super::*;

struct FakeMemory {
    bytes: Mutex<Vec<u8>>,
    fail_writes: AtomicBool,
}

impl FakeMemory {
    fn new(value: f32) -> Self {

        Self {
            bytes: Mutex::new(bytemuck::bytes_of(&value).to_vec()),
            fail_writes: AtomicBool::new(false),
        }

    }
}

impl ProcessIo for FakeMemory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.bytes.lock().unwrap();
        let Some(source) = bytes.get(address..address + buffer.len()) else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        buffer.copy_from_slice(source);
        Ok(())

    }
}

impl ProcessWrite for FakeMemory {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        if self.fail_writes.load(Ordering::Acquire) {
            return Err(ProcessError::WriteUnavailable);
        }
        let mut bytes = self.bytes.lock().unwrap();
        let Some(target) = bytes.get_mut(address..address + buffer.len()) else {
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });
        };
        target.copy_from_slice(buffer);
        Ok(())

    }
}

#[test]
fn lease_restores_the_first_observed_value() {

    let memory = FakeMemory::new(16.5);
    let mut lease = ValueLease::<f32>::default();

    assert_eq!(lease.apply(&memory, 0, 80.0), Ok(true));
    assert_eq!(lease.apply(&memory, 0, 90.0), Ok(true));
    assert_eq!(lease.restore(&memory), Ok(true));
    assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 16.5);
    assert!(!lease.active());

}

#[test]
fn failed_restore_keeps_the_lease_for_retry() {

    let memory = FakeMemory::new(24.0);
    let mut lease = ValueLease::<f32>::default();
    lease.apply(&memory, 0, 64.0).unwrap();

    memory.fail_writes.store(true, Ordering::Release);
    assert!(lease.restore(&memory).is_err());
    assert!(lease.active());

    memory.fail_writes.store(false, Ordering::Release);
    assert_eq!(lease.restore(&memory), Ok(true));
    assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 24.0);

}
