use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use super::*;
use crate::offsets;
use crate::process::ProcessError;
use crate::shared::shared_math::Vec3;

#[derive(Default)]
struct FakeProcess {
    bytes: Mutex<HashMap<usize, u8>>,
}

impl FakeProcess {
    fn set<T: Pod>(&self, address: usize, value: T) {
        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in bytes_of(&value).iter().enumerate() {
            memory.insert(address + index, *byte);
        }
    }

    fn set_string(&self, address: usize, value: &str) {
        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in value.as_bytes().iter().enumerate() {
            memory.insert(address + index, *byte);
        }
        drop(memory);
        self.set(address + offsets::misc::__string_length, value.len() as u64);
    }
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let memory = self.bytes.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *memory.get(&(address + index)).unwrap_or(&0);
        }
        Ok(())
    }
}

#[test]
fn scans_live_nodes_and_reads_properties_for_their_class() {
    let fake = FakeProcess::default();
    let data_model = 0x1000;
    let part = 0x3000;
    let primitive = 0x7000;

    fake.set(
        data_model + offsets::instance::__children_start,
        0x2000_usize,
    );
    fake.set(0x2000, 0x2100_usize);
    fake.set(0x2000 + offsets::instance::__children_end, 0x2110_usize);
    fake.set(0x2100, part);
    fake.set(part + offsets::instance::__name_container, 0x4000_usize);
    fake.set_string(0x4000 + offsets::instance::__name, "LivePart");
    fake.set(part + offsets::instance::__class_descriptor, 0x5000_usize);
    fake.set(0x5000 + offsets::instance::__class_name, 0x6000_usize);
    fake.set_string(0x6000, "Part");
    fake.set(part + offsets::instance::__parent, data_model);
    fake.set(part + offsets::base_part::__primitive, primitive);
    fake.set(
        primitive + offsets::primitive::__position,
        Vec3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        },
    );
    fake.set(
        primitive + offsets::primitive::__flags,
        offsets::primitive_flags::__can_collide as u8 | 0x2,
    );

    let state = scan_explorer(
        &fake,
        data_model,
        &ExplorerRequestDto {
            selected_id: Some(format!("{part:016x}")),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(state.nodes[0].name, "LivePart");
    assert_eq!(state.nodes[0].class_name, "Part");
    assert!(state.properties.iter().any(|property| {
        property.name == "Position" && property.value == "1, 2, 3" && property.readable
    }));
    assert!(state.properties.iter().any(|property| {
        property.name == "Anchored" && property.value == "true" && property.readable
    }));
}

#[test]
fn keeps_a_selected_descendant_when_its_parent_is_collapsed() {
    let fake = FakeProcess::default();
    let data_model = 0x1000;
    let folder = 0x3000;
    let part = 0x7000;

    fake.set(
        data_model + offsets::instance::__children_start,
        0x2000_usize,
    );
    fake.set(0x2000, 0x2100_usize);
    fake.set(0x2000 + offsets::instance::__children_end, 0x2110_usize);
    fake.set(0x2100, folder);
    fake.set(folder + offsets::instance::__name_container, 0x4000_usize);
    fake.set_string(0x4000 + offsets::instance::__name, "Folder");
    fake.set(folder + offsets::instance::__class_descriptor, 0x5000_usize);
    fake.set(0x5000 + offsets::instance::__class_name, 0x6000_usize);
    fake.set_string(0x6000, "Folder");
    fake.set(folder + offsets::instance::__parent, data_model);
    fake.set(folder + offsets::instance::__children_start, 0x8000_usize);
    fake.set(0x8000, 0x8100_usize);
    fake.set(0x8000 + offsets::instance::__children_end, 0x8110_usize);
    fake.set(0x8100, part);
    fake.set(part + offsets::instance::__name_container, 0x9000_usize);
    fake.set_string(0x9000 + offsets::instance::__name, "HiddenPart");
    fake.set(part + offsets::instance::__class_descriptor, 0xa000_usize);
    fake.set(0xa000 + offsets::instance::__class_name, 0xb000_usize);
    fake.set_string(0xb000, "Part");
    fake.set(part + offsets::instance::__parent, folder);

    let state = scan_explorer(
        &fake,
        data_model,
        &ExplorerRequestDto {
            selected_id: Some(format!("{part:016x}")),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(state.nodes[0].children.is_empty());
    assert_eq!(state.selected_id.as_deref(), Some("0000000000007000"));
    assert!(state.properties.iter().any(|property| {
        property.name == "Name" && property.value == "HiddenPart" && property.readable
    }));
}
