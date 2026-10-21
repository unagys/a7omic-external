use bytemuck::{Pod, bytes_of};

use super::*;
use crate::offsets;
use crate::process::ProcessError;

struct FakeProcess(Vec<u8>);

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        buffer.copy_from_slice(&self.0[address..address + buffer.len()]);
        Ok(())

    }
}

impl FakeProcess {
    fn set<T: Pod>(&mut self, address: usize, value: T) {

        self.0[address..address + size_of::<T>()].copy_from_slice(bytes_of(&value));

    }

    fn node(&mut self, address: usize, name: &str, children: &[usize]) {

        let container = address + 0x400;
        let string = container + offsets::instance::__name;
        self.set(address + offsets::instance::__name_container, container);
        self.set(string + offsets::misc::__string_length, name.len() as u64);
        let data = if name.len() < 16 {
            string
        } else {

            self.set(string, address + 0x440);
            address + 0x440

        };
        self.0[data..data + name.len()].copy_from_slice(name.as_bytes());
        self.set(address + offsets::instance::__children_start, address + 0x500);
        self.set(address + 0x500, address + 0x520);
        self.set(address + 0x500 + offsets::instance::__children_end, address + 0x520 + children.len() * 0x10);
        for (index, child) in children.iter().enumerate() {
            self.set(address + 0x520 + index * 0x10, *child);
        }

    }
}

#[test]
fn skips_a_bad_peer_and_keeps_the_valid_nearest() {

    let mut process = FakeProcess(vec![0; 0x7000]);
    process.node(0x1000, "Workspace", &[0x2000]);
    process.node(0x2000, "Alive", &[0x3000, 0x4000]);
    process.node(0x3000, "first", &[0x5000]);
    process.node(0x4000, "peer", &[0x6000]);
    process.node(0x5000, "HumanoidRootPart", &[]);
    process.node(0x6000, "HumanoidRootPart", &[]);
    process.set(0x5000 + offsets::base_part::__primitive, 0x5600_usize);
    process.set(0x6000 + offsets::base_part::__primitive, 0x6600_usize);
    process.set(0x5600 + offsets::primitive::__position, 5.0_f32);
    let peer_position = 0x6600 + offsets::primitive::__position;
    process.set(peer_position, 10.0_f32);
    let read = |process: &FakeProcess| read_nearest(process, 0x1000, "local", Vec3::default());

    assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);
    process.set(peer_position, f32::NAN);
    assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);
    process.set(peer_position, f32::MAX);
    assert_eq!(read(&process).unwrap().unwrap().character, 0x3000);

}
