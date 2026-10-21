use std::sync::Mutex;

use super::*;

#[test]
fn process_identity_and_auth_fields_support_shared_access() {

    fn require_send_sync<T: Send + Sync>() {}

    require_send_sync::<crate::auth_services::AuthService>();
    require_send_sync::<super::identity::TargetIdentityManifest>();

}

struct FakeProcess {
    bytes: Mutex<Vec<u8>>,
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        buffer.copy_from_slice(&self.bytes.lock().unwrap()[address..address + buffer.len()]);
        Ok(())

    }
}

impl ProcessWrite for FakeProcess {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        self.bytes.lock().unwrap()[address..address + buffer.len()].copy_from_slice(buffer);
        Ok(())

    }
}

#[test]
fn fake_process_reads_typed_values() {

    let fake = FakeProcess { bytes: Mutex::new(vec![0x78, 0x56, 0x34, 0x12]) };
    assert_eq!(read_value::<u32>(&fake, 0).unwrap(), 0x12345678);

}

#[test]
fn fake_process_writes_typed_values() {

    let fake = FakeProcess { bytes: Mutex::new(vec![0; 4]) };

    write_value(&fake, 0, &0x12345678_u32).unwrap();

    assert_eq!(read_value::<u32>(&fake, 0).unwrap(), 0x12345678);

}
