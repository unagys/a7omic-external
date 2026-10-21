use super::*;
use crate::offsets;
use crate::process::ProcessError;
use bytemuck::{Pod, bytes_of};

struct Memory(Vec<u8>);

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {

        let bytes = bytes_of(&value);
        self.0[address..address + bytes.len()].copy_from_slice(bytes);

    }

    fn string(&mut self, address: usize, value: &str) {

        assert!(value.len() < 16);
        self.0[address..address + 16].fill(0);
        self.0[address..address + value.len()].copy_from_slice(value.as_bytes());
        self.set(address + offsets::misc::__string_length, value.len() as u64);

    }

    fn item(&mut self, address: usize, name: &str, class: &str) {

        self.set(address + offsets::instance::__parent, 0x2000_usize);
        self.set(address + offsets::instance::__name_container, address + 0x400);
        self.string(address + 0x408, name);
        self.set(address + offsets::instance::__class_descriptor, address + 0x500);
        self.set(address + 0x500 + offsets::instance::__class_name, address + 0x600);
        self.string(address + 0x600, class);

    }

    fn equipped(&mut self, name: &str) {

        self.set(0x1038, 0xa000_usize);
        self.set(0xa000, [0xa100_usize, 0xa110]);
        self.set(0xa100, [0xa200_usize, 10]);
        self.set(0xa200, [0_u64, 0xa300, 0x100000001, 0, 0, 0]);
        self.set(0xa300, [0xa400_usize, 0xa500, 0]);
        self.string(0xa408, "EquippedItem");
        self.set(0xa508, 0xa600_usize);
        self.string(0xa600, "string");
        self.string(0xa318, name);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.0.get(address..address + buffer.len()).ok_or(ProcessError::InvalidString)?;
        buffer.copy_from_slice(bytes);
        Ok(())

    }
}

fn fixture() -> Memory {

    let mut memory = Memory(vec![0; 0x20000]);
    memory.set(0x1000 + offsets::player::__model_instance, 0x2000_usize);
    memory.set(0x2000 + offsets::instance::__children_start, 0x3000_usize);
    memory.set(0x3000, [0x3100_usize, 0x3110]);
    memory.set(0x3100, 0x4000_usize);
    memory.item(0x4000, "Twist of Fate", "Model");
    memory

}

#[test]
fn declared_item_requires_the_current_matching_model() {

    let mut memory = fixture();
    assert!(read(&memory, 0x1000, 0x2000).is_none());
    memory.equipped("Twist of Fate");
    let item = read(&memory, 0x1000, 0x2000).unwrap();
    assert_eq!(item.name, "Twist of Fate");
    assert_eq!(item.address, 0x4000);
    memory.equipped("AWP");
    assert!(read(&memory, 0x1000, 0x2000).is_none());
    memory.item(0x4000, "AWP", "Model");
    assert_eq!(read(&memory, 0x1000, 0x2000).unwrap().name, "AWP");

}

#[test]
fn item_drop_respawn_or_ambiguous_children_clear_identity() {

    for changed in 0..5 {

        let mut memory = fixture();
        memory.equipped("Twist of Fate");
        match changed {

            0 => memory.set(0x3000, [0x3100_usize, 0x3100]),
            1 => memory.set(0x1000 + offsets::player::__model_instance, 0x9000_usize),
            2 => memory.set(0x4000 + offsets::instance::__parent, 0x9000_usize),
            3 => memory.equipped(""),
            _ => {

                memory.item(0x5000, "Twist of Fate", "Tool");
                memory.set(0x3000, [0x3100_usize, 0x3120]);
                memory.set(0x3110, 0x5000_usize);

            }

        }
        assert!(read(&memory, 0x1000, 0x2000).is_none(), "case {changed}");

    }

}

#[test]
fn tool_fallback_does_not_treat_cosmetic_models_as_equipped_items() {

    let mut memory = fixture();
    memory.item(0x4000, "Flashlight", "Tool");
    assert_eq!(read(&memory, 0x1000, 0x2000).unwrap().name, "Flashlight");
    memory.item(0x5000, "Cosmetic", "Model");
    memory.set(0x3000, [0x3100_usize, 0x3120]);
    memory.set(0x3110, 0x5000_usize);
    assert_eq!(read(&memory, 0x1000, 0x2000).unwrap().name, "Flashlight");
    memory.item(0x5000, "AWP", "Tool");
    assert!(read(&memory, 0x1000, 0x2000).is_none());

}
