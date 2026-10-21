use super::*;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
struct Memory {
    bytes: Mutex<HashMap<usize, u8>>,
    reads: Mutex<Vec<(usize, usize)>>,
    scalar_only: bool,
}

impl Memory {
    fn bytes(&self, address: usize, value: &[u8]) {

        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in value.iter().enumerate() {
            memory.insert(address + index, *byte);
        }

    }

    fn pointer(&self, address: usize, value: usize) {

        self.bytes(address, &value.to_ne_bytes());

    }

    fn lane_reads(&self) -> usize {

        self.reads.lock().unwrap().iter().filter(|(address, _)| (0x4000..0x7000).contains(address)).count()

    }

    fn install(&self, count: Option<usize>) {

        self.pointer(0x1000 + attribute_component_map, 0x2000);
        self.pointer(0x2000, 0x2100);
        self.pointer(0x2008, 0x2110);
        self.pointer(0x2100, 0x3000);
        self.pointer(0x3000, 0x4000);
        self.pointer(0x3008, count.map_or(0, |count| 0x4000 + count * attribute_size));
        self.pointer(0x4000, 0x8000);
        self.bytes(0x8000 + attribute_key_name, b"target");
        self.pointer(0x8000 + attribute_key_name + offsets::misc::string_length(), 6);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.lock().unwrap().push((address, buffer.len()));
        if self.scalar_only && (0x4000..0x7000).contains(&address) && buffer.len() > size_of::<usize>() {

            buffer.fill(0xff);
            return Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() });

        }
        let memory = self.bytes.lock().unwrap();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = memory.get(&(address + index)).copied().unwrap_or_default();
        }
        Ok(())

    }
}

#[test]
fn missing_attribute_discovery_batches_repeated_lane_reads() {

    let memory = Memory::default();
    memory.install(Some(max_attributes_per_lane));
    let instance = Instance::new(&memory, 0x1000);
    let mut cache = None;
    for _ in 0..100 {
        assert_eq!(instance.cached_attribute_address("from", &mut cache).unwrap(), None);
    }
    assert!(memory.lane_reads() <= 1_000, "{} attribute lane reads", memory.lane_reads());

}

#[test]
fn fallback_attribute_lanes_use_bounded_read_batches() {

    let memory = Memory::default();
    memory.install(None);
    assert_eq!(Instance::new(&memory, 0x1000).attribute_names().unwrap(), ["target"]);
    assert!(memory.lane_reads() <= 10, "{} attribute lane reads", memory.lane_reads());

}

#[test]
fn unreadable_batches_preserve_individually_readable_attribute_keys() {

    let memory = Memory { scalar_only: true, ..Default::default() };
    memory.install(Some(17));
    memory.pointer(0x4000 + attribute_size * 16, 0x9000);
    memory.bytes(0x9000 + attribute_key_name, b"from");
    memory.pointer(0x9000 + attribute_key_name + offsets::misc::string_length(), 4);
    assert_eq!(Instance::new(&memory, 0x1000).attribute_names().unwrap(), ["target", "from"]);

}

#[test]
fn attribute_batches_respect_vector_bounds_and_observe_replacement() {

    let memory = Memory::default();
    memory.install(Some(3));
    let instance = Instance::new(&memory, 0x1000);
    assert_eq!(instance.attribute_names().unwrap(), ["target"]);
    assert!(memory.reads.lock().unwrap().iter().all(|(address, count)| {
        !(0x4000..0x7000).contains(address) || address + count <= 0x4000 + attribute_size * 3
    }));
    memory.pointer(0x4000, 0x9000);
    memory.bytes(0x9000 + attribute_key_name, b"from");
    memory.pointer(0x9000 + attribute_key_name + offsets::misc::string_length(), 4);
    assert_eq!(instance.attribute_names().unwrap(), ["from"]);
    memory.pointer(0x1000 + attribute_component_map, 0);
    assert!(instance.attribute_names().unwrap().is_empty());

}

#[test]
fn complete_catalog_proves_absence_and_invalidates_new_or_replaced_slots() {

    let memory = Memory::default();
    memory.install(Some(3));
    let instance = Instance::new(&memory, 0x1000);
    let catalog = instance.attribute_catalog().unwrap().unwrap();
    assert_eq!(catalog.address("target"), Some(0x4000));
    assert_eq!(catalog.address("SingularityInOrbit"), None);
    assert!(catalog.current(&instance));
    memory.pointer(0x4000 + attribute_size, 0x9000);
    assert!(!catalog.current(&instance));
    memory.pointer(0x4000 + attribute_size, 0);
    memory.pointer(0x1000 + attribute_component_map, 0);
    assert!(!catalog.current(&instance));

}

#[test]
fn fallback_or_oversized_catalog_never_proves_absence() {

    let memory = Memory::default();
    memory.install(None);
    let instance = Instance::new(&memory, 0x1000);
    assert!(instance.attribute_catalog().unwrap().is_none());
    assert_eq!(instance.attribute_names().unwrap(), ["target"]);
    memory.pointer(0x3008, 0x4000 + (max_attributes_per_lane + 1) * attribute_size);
    assert!(instance.attribute_catalog().unwrap().is_none());
    memory.pointer(0x2008, 0x2100 + 65 * component_stride);
    assert!(instance.attribute_catalog().unwrap().is_none());

}
