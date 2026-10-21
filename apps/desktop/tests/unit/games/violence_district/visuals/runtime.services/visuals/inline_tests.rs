use std::sync::Mutex;

use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};

use super::*;

struct FakeMemory(Mutex<Vec<u8>>);

impl FakeMemory {
    fn new(values: [f32; 2]) -> Self {

        Self(Mutex::new(bytemuck::cast_slice(&values).to_vec()))

    }
}

impl ProcessIo for FakeMemory {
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

impl ProcessWrite for FakeMemory {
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

#[test]
fn removed_effect_restores_its_original_value() {

    let memory = FakeMemory::new([0.25, 0.75]);
    let mut leases = HashMap::new();

    apply_values(&mut leases, &memory, &[0, 4], 0, Some(0.0_f32)).unwrap();
    apply_values(&mut leases, &memory, &[0], 0, Some(0.0_f32)).unwrap();

    assert_eq!(read_value::<f32>(&memory, 4).unwrap(), 0.75);
    assert!(!leases.contains_key(&4));

}
