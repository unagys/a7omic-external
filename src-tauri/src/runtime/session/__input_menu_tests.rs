use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use bytemuck::{Pod, bytes_of};

use super::*;
use crate::process::ProcessError;

#[derive(Default)]
struct Memory(HashMap<usize, u8>);

impl Memory {
    fn set<T: Pod>(&mut self, address: usize, value: T) {
        self.0.extend(
            bytes_of(&value)
                .iter()
                .enumerate()
                .map(|(index, byte)| (address + index, *byte)),
        );
    }

    fn text(&mut self, address: usize, text: &str) {
        let data = if text.len() < 16 {
            address
        } else {
            address + 0x4000
        };
        if data != address {
            self.set(address, data);
        }
        self.0.extend(
            text.bytes()
                .enumerate()
                .map(|(index, byte)| (data + index, byte)),
        );
        self.set(address + offsets::misc::__string_length, text.len() as u64);
    }

    fn node(&mut self, address: usize, parent: usize, name: &str, class: &str) {
        self.set(address + offsets::instance::__parent, parent);
        self.set(
            address + offsets::instance::__name_container,
            address + 0x3000,
        );
        self.text(address + 0x3000 + offsets::instance::__name, name);
        self.set(
            address + offsets::instance::__class_descriptor,
            address + 0x1000,
        );
        self.set(
            address + 0x1000 + offsets::instance::__class_name,
            address + 0x1100,
        );
        self.text(address + 0x1100, class);
        self.set(address + offsets::instance::__children_start, 0_usize);
        let flag = if class == "ScreenGui" {
            offsets::gui_object::__enabled
        } else {
            offsets::gui_object::__visible
        };
        self.set(address + flag, 1_u8);
    }

    fn children(&mut self, address: usize, children: &[usize]) {
        let list = address + 0x2000;
        let entries = address + 0x8000;
        self.set(address + offsets::instance::__children_start, list);
        self.set(list, entries);
        self.set(
            list + offsets::instance::__children_end,
            entries + children.len() * 16,
        );
        for (index, child) in children.iter().enumerate() {
            self.set(entries + index * 16, *child);
            self.set(entries + index * 16 + 8, 0_usize);
        }
    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        let expected = buffer.len();
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = *self
                .0
                .get(&(address + index))
                .ok_or(ProcessError::PartialTransfer {
                    address,
                    actual: index,
                    expected,
                })?;
        }
        Ok(())
    }
}

fn fixture() -> Memory {
    let mut memory = Memory::default();
    for (address, parent, name, class) in [
        (0x10000, 0, "Game", "DataModel"),
        (0x20000, 0x10000, "CoreGui", "CoreGui"),
        (0x30000, 0x20000, "RobloxGui", "ScreenGui"),
        (0x40000, 0x30000, "SettingsClippingShield", "Frame"),
        (0x50000, 0x40000, "SettingsShield", "ImageButton"),
        (0x60000, 0x40000, "DarkenBackground", "ImageButton"),
    ] {
        memory.node(address, parent, name, class);
    }
    for (address, children) in [
        (0x10000, vec![0x20000]),
        (0x20000, vec![0x30000]),
        (0x30000, vec![0x40000]),
        (0x40000, vec![0x50000, 0x60000]),
    ] {
        memory.children(address, &children);
    }
    memory
}

#[test]
fn native_menu_visibility_blocks_for_either_shield_and_releases_when_both_close() {
    let mut memory = fixture();
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    assert_eq!(mapping.open(&memory), Ok(true));
    memory.set(0x50000 + offsets::gui_object::__visible, 0_u8);
    assert_eq!(mapping.open(&memory), Ok(true));
    memory.set(0x60000 + offsets::gui_object::__visible, 0_u8);
    assert_eq!(mapping.open(&memory), Ok(false));
    memory.set(0x50000 + offsets::gui_object::__visible, 1_u8);
    assert_eq!(mapping.open(&memory), Ok(true));
    memory.set(0x30000 + offsets::gui_object::__enabled, 0_u8);
    assert_eq!(mapping.open(&memory), Ok(false));
}

#[test]
fn cached_menu_rejects_reparented_or_unreadable_nodes_even_under_a_hidden_parent() {
    for address in [0x20000, 0x30000, 0x40000, 0x50000, 0x60000] {
        let mut memory = fixture();
        let mapping = Mapping::find(&memory, 0x10000).unwrap();
        memory.set(0x40000 + offsets::gui_object::__visible, 0_u8);
        memory.set(address + offsets::instance::__parent, 0_usize);
        assert!(mapping.open(&memory).is_err(), "{address:#x}");
    }
    for value in [2_u8, 255] {
        let mut memory = fixture();
        let mapping = Mapping::find(&memory, 0x10000).unwrap();
        memory.set(0x50000 + offsets::gui_object::__visible, value);
        assert!(mapping.open(&memory).is_err());
    }
    let mut memory = fixture();
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    memory.0.remove(&(0x60000 + offsets::gui_object::__visible));
    assert!(mapping.open(&memory).is_err());
}

#[test]
fn discovery_rejects_missing_duplicate_and_wrong_class_menu_nodes() {
    let mut memory = fixture();
    memory.children(0x40000, &[0x50000]);
    assert!(Mapping::find(&memory, 0x10000).is_err());
    memory.node(0x70000, 0x40000, "SettingsShield", "ImageButton");
    memory.children(0x40000, &[0x50000, 0x60000, 0x70000]);
    assert!(Mapping::find(&memory, 0x10000).is_err());
    let mut memory = fixture();
    memory.node(0x50000, 0x40000, "SettingsShield", "TextLabel");
    assert!(Mapping::find(&memory, 0x10000).is_err());
    assert!(Mapping::find(&memory, 0).is_err());
}

#[test]
fn discovery_ignores_a_same_name_decoy_when_one_valid_child_exists() {
    let mut memory = fixture();
    memory.node(0x70000, 0x10000, "CoreGui", "TextService");
    memory.children(0x10000, &[0x70000, 0x20000]);

    assert!(Mapping::find(&memory, 0x10000).is_ok());
}

#[test]
fn menu_visibility_changing_during_read_is_not_permission_to_send_input() {
    struct Changing {
        memory: Memory,
        reads: AtomicUsize,
    }
    impl ProcessIo for Changing {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            self.memory.read_bytes(address, buffer)?;
            if address == 0x50000 + offsets::gui_object::__visible {
                buffer[0] = u8::from(self.reads.fetch_add(1, Ordering::Relaxed) != 0);
            }
            Ok(())
        }
    }
    let mut memory = fixture();
    memory.set(0x60000 + offsets::gui_object::__visible, 0_u8);
    let mapping = Mapping::find(&memory, 0x10000).unwrap();
    let process = Changing {
        memory,
        reads: AtomicUsize::new(0),
    };
    assert!(mapping.open(&process).is_err());
}
