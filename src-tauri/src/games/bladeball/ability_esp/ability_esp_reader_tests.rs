use super::*;

use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use crate::offsets;
use crate::process::{ProcessError, ProcessIo};

const __test_component_map: usize = 0x38;
const __test_attribute_key_name: usize = 0x8;
const __test_attribute_value: usize = 0x18;
const __test_attribute_size: usize = 0x58;
const __test_component_stride: usize = 0x10;

struct FakeProcess {
    bytes: Mutex<HashMap<usize, u8>>,
}

struct FailingProcess;

impl FakeProcess {
    fn new() -> Self {
        Self {
            bytes: Mutex::new(HashMap::new()),
        }
    }

    fn set<T: Pod>(&self, address: usize, value: T) {
        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in bytes_of(&value).iter().enumerate() {
            memory.insert(address + index, *byte);
        }
    }

    fn set_string(&self, address: usize, value: &str) {
        assert!(value.len() <= 255);
        let data = if value.len() >= 16 {
            let data = address + 0x10_0000;
            self.set(address, data);
            data
        } else {
            address
        };
        let mut memory = self.bytes.lock().unwrap();
        for (index, byte) in value.as_bytes().iter().enumerate() {
            memory.insert(data + index, *byte);
        }
        drop(memory);
        self.set(address + offsets::misc::STRING_LENGTH, value.len() as u64);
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

impl ProcessIo for FailingProcess {
    fn read_bytes(&self, address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {
        Err(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: 1,
        })
    }
}

fn set_string_attribute(
    process: &FakeProcess,
    instance: usize,
    name: &str,
    value: &str,
    index: usize,
) {
    let component = instance + 0x1000;
    let components = instance + 0x2000;
    let bucket = index / 128;
    let slot = index % 128;
    let entry = instance + 0x3000 + bucket * 0x100;
    let listing = instance + 0x4000 + bucket * 0x1000;
    let name_address = instance + 0x8000 + index * 0x100;

    process.set(instance + __test_component_map, component);
    process.set(component, components);
    process.set(
        component + 0x8,
        components + (bucket + 1) * __test_component_stride,
    );
    process.set(components + bucket * __test_component_stride, entry);
    process.set(entry, (slot + 1) as u32);
    process.set(entry + 0x10, listing);
    process.set(listing + slot * __test_attribute_size, name_address);
    process.set_string(name_address + __test_attribute_key_name, name);
    process.set_string(
        listing + slot * __test_attribute_size + __test_attribute_value,
        value,
    );
}

#[test]
fn reads_only_the_canonical_player_ability() {
    let process = FakeProcess::new();
    let player = 0x10_000;
    let character = 0x20_000;
    let fallback_player = 0x30_000;
    let fallback_character = 0x40_000;
    set_string_attribute(&process, player, "EquippedAbility", "Pull", 2);
    set_string_attribute(&process, player, "CurrentlyEquippedAbility", "Rapture", 40);
    set_string_attribute(&process, character, "Ability", "Continuity Zero", 3);
    set_string_attribute(&process, fallback_player, "EquippedAbility", "Pull", 2);
    set_string_attribute(&process, fallback_character, "Ability", "Rapture", 40);

    assert_eq!(
        read_target_ability(Instance::new(&process, player), 0x90_000)
            .unwrap()
            .as_deref(),
        Some("Rapture")
    );
    assert_eq!(
        read_target_ability(Instance::new(&process, fallback_player), 0x90_000).unwrap(),
        None
    );
    assert_eq!(
        read_target_ability(Instance::new(&process, player), player).unwrap(),
        None
    );
}

#[test]
fn rejects_an_unreadable_canonical_player_ability() {
    let error = read_target_ability(Instance::new(&FailingProcess, 0x10_000), 0x90_000)
        .expect_err("canonical ability read must fail closed");

    assert!(error.starts_with("ability ESP attribute is unavailable:"));
}

#[test]
fn ability_esp_draws_only_the_ability_pill() {
    let player = PlayerData {
        equipped_ability: Some("Rapture".to_string()),
        ..Default::default()
    };
    let settings = BladeBallEspSettings {
        enabled: true,
        ability_esp: true,
        ability_esp_color: "#FF6B6B".to_string(),
    };
    let mut frame = RenderFrame {
        width: 800,
        height: 600,
        ..Default::default()
    };

    draw_label(
        &mut frame,
        &player,
        Vec2 { x: 300.0, y: 200.0 },
        Vec2 { x: 400.0, y: 500.0 },
        &settings,
    );

    assert!(
        frame
            .commands
            .iter()
            .any(|command| matches!(command, DrawCommand::FilledRoundedRect { .. }))
    );
    assert!(frame.commands.iter().any(|command| {
        matches!(
            command,
            DrawCommand::TextLine { segments, .. }
                if segments.iter().any(|segment| segment.text == "Rapture"
                    && segment.color == [255, 107, 107, 255])
        )
    }));
    assert!(
        !frame
            .commands
            .iter()
            .any(|command| { matches!(command, DrawCommand::AvatarCircle { .. }) })
    );
}

#[test]
fn stale_ability_esp_does_not_draw() {
    let player = PlayerData {
        equipped_ability: Some("Rapture".to_string()),
        ..Default::default()
    };
    let mut frame = RenderFrame {
        width: 800,
        height: 600,
        ..Default::default()
    };

    draw_frame(
        &mut frame,
        &[player],
        PlayerRosterStatus::Stale,
        Mat4::default(),
        WindowBounds {
            width: 800,
            height: 600,
            ..Default::default()
        },
        &BladeBallEspSettings {
            enabled: true,
            ability_esp: true,
            ability_esp_color: "#FFFFFF".to_string(),
        },
    );

    assert!(frame.commands.is_empty());
}
