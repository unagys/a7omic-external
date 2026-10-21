use std::sync::Mutex;

use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value, write_value};

use super::*;

struct FakeMemory(Mutex<Vec<u8>>);

impl FakeMemory {
    fn new() -> Self {

        Self(Mutex::new(vec![0; 32]))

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
fn world_property_lease_restores_the_observed_value() {

    let process = FakeMemory::new();
    write_value(&process, 8, &1.25_f32).unwrap();
    let mut lease = None;

    apply_or_restore(&process, &mut lease, 8, Some(3.0_f32)).unwrap();
    assert_eq!(read_value::<f32>(&process, 8).unwrap(), 3.0);
    apply_or_restore(&process, &mut lease, 8, None).unwrap();
    assert_eq!(read_value::<f32>(&process, 8).unwrap(), 1.25);
    assert!(lease.is_none());

}
