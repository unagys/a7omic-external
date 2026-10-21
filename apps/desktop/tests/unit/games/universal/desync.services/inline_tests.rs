use std::sync::Mutex;

use crate::process::{ProcessError, ProcessWrite};

use super::*;

#[derive(Default)]
struct Memory(Mutex<HashMap<usize, u8>>);

impl Memory {
    fn set<T: bytemuck::Pod>(&self, address: usize, value: T) {

        let mut bytes = self.0.lock().unwrap();
        for (index, byte) in bytemuck::bytes_of(&value).iter().copied().enumerate() {
            bytes.insert(address + index, byte);
        }

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, output: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.0.lock().unwrap();
        let expected = output.len();
        for (index, target) in output.iter_mut().enumerate() {
            *target = *bytes.get(&(address + index)).ok_or(ProcessError::PartialTransfer {
                address,
                actual: index,
                expected,
            })?;
        }
        Ok(())

    }
}

impl ProcessWrite for Memory {
    fn write_bytes(&self, address: usize, input: &[u8]) -> Result<(), ProcessError> {

        let mut bytes = self.0.lock().unwrap();
        for (index, byte) in input.iter().copied().enumerate() {
            bytes.insert(address + index, byte);
        }
        Ok(())

    }
}

#[test]
fn network_gate_restores_all_captured_values() {

    let memory = Memory::default();
    let addresses = [0x1000, 0x2000, 0x3000];
    let originals = [15, 38_760, 5];
    for (address, value) in addresses.into_iter().zip(originals) {
        memory.set(address, value);
    }
    let mut network = NetworkControls::default();

    network.capture(&memory, addresses).unwrap();
    network.apply(&memory, __gate_values).unwrap();
    assert_eq!(
        addresses.map(|address| read_value::<i32>(&memory, address).unwrap()),
        __gate_values
    );
    network.restore(&memory).unwrap();
    assert_eq!(
        addresses.map(|address| read_value::<i32>(&memory, address).unwrap()),
        originals
    );

}

#[test]
fn reserved_desync_flags_are_removed_from_custom_fastflags() {

    let mut values = serde_json::json!({
        "DFIntS2PhysicsSenderRate": 500,
        "FIntPhysicsSenderMaxBandwidthBps": 1,
        "DFIntDataSenderRate": 120
    })
    .as_object()
    .unwrap()
    .clone();

    reserve_fastflags(&mut values);

    assert_eq!(values.len(), 1);
    assert_eq!(values["DFIntDataSenderRate"], 120);

}

#[test]
fn disabling_desync_resets_position_and_velocity_before_restoring_network() {

    let memory = Memory::default();
    let local_root = 0x10_000;
    let primitive = 0x20_000;
    let position_address = primitive + offsets::primitive::__position;
    let velocity_address = primitive + offsets::primitive::__assembly_linear_velocity;
    let network_addresses = [0x30_000, 0x31_000, 0x32_000];
    let network_originals = [15, 38_760, 5];
    let server_position = Vec3 { x: 4.0, y: 5.0, z: 6.0 };

    memory.set(local_root + offsets::base_part::__primitive, primitive);
    memory.set(position_address, Vec3 { x: 40.0, y: 50.0, z: 60.0 });
    memory.set(velocity_address, Vec3 { x: 8.0, y: 9.0, z: 10.0 });
    for (address, value) in network_addresses.into_iter().zip(network_originals) {
        memory.set(address, value);
    }
    let mut desync = Desync {
        local_root,
        server_position: Some(server_position),
        ..Default::default()
    };
    desync.network.capture(&memory, network_addresses).unwrap();
    desync.network.apply(&memory, __gate_values).unwrap();
    let settings = UniversalDesyncSettings {
        reset_on_desync_off: true,
        display_server_position: true,
        ..Default::default()
    };

    desync.restore_as(&memory, "ready", &settings, None, 77);

    assert_eq!(desync.state.status, "ready");
    assert_eq!(desync.state.server_position, Some(server_position));
    assert_eq!(desync.state.error, None);
    assert_eq!(
        read_value::<Vec3>(&memory, position_address).unwrap(),
        server_position
    );
    assert_eq!(
        read_value::<Vec3>(&memory, velocity_address).unwrap(),
        Vec3::default()
    );
    assert_eq!(
        network_addresses.map(|address| read_value::<i32>(&memory, address).unwrap()),
        network_originals
    );

}
