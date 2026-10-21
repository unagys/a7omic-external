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

        self.0[address..address + value.len()].copy_from_slice(value.as_bytes());
        self.set(address + offsets::misc::__string_length, value.len() as u64);

    }
}

impl ProcessIo for Memory {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = self.0.get(address + index).copied().unwrap_or(0);
        }
        Ok(())

    }
}

fn attribute(kind: &str) -> Memory {

    let mut memory = Memory(vec![0; 0x10000]);
    memory.set(0x1038, 0x2000_usize);
    memory.set(0x2000, [0x2100_usize, 0x2120]);
    memory.set(0x2100, [0x3100_usize, 15]);
    memory.set(0x2110, [0x3000_usize, 10]);
    memory.set(0x3000, [0_u64, 0x4000, 0x100000001, 0, 0, 0]);
    memory.set(0x4000, [0x5000_usize, 0x6000, 0]);
    memory.string(0x5008, "IsHooked");
    memory.set(0x6008, 0x7000_usize);
    memory.string(0x7000, kind);
    memory.set(0x4018, 1_u64);
    memory

}

fn state(memory: &Memory) -> ViolenceDistrictPlayerState {

    read_survivor_state(memory, 0x1000, CharacterHealth { current: Some(60.0), maximum: Some(100.0) })

}

#[test]
fn typed_hooked_state_overrides_health() {

    assert_eq!(
        state(&attribute("bool")),
        ViolenceDistrictPlayerState::Hooked
    );

}

#[test]
fn hook_count_requires_current_whole_typed_number() {

    let mut memory = attribute("double");
    memory.string(0x5008, "HookCount");
    let health = CharacterHealth { current: Some(100.0), maximum: Some(100.0) };
    for (value, expected) in [
        (0.0, Some(0)),
        (2.0, Some(2)),
        (-1.0, None),
        (1.5, None),
        (f64::NAN, None),
        (f64::INFINITY, None),
        (u32::MAX as f64 + 1.0, None),
    ] {

        memory.set(0x4018, value);
        assert_eq!(
            read_actor_state(&memory, 0x1000, health).1.hook_count,
            expected
        );

    }
    memory.string(0x7000, "bool");
    memory.set(0x4018, 1_u64);
    assert_eq!(read_actor_state(&memory, 0x1000, health).1.hook_count, None);
    memory.string(0x5008, "PreviousHooks");
    memory.string(0x7000, "double");
    memory.set(0x4018, 2.0_f64);
    assert_eq!(read_actor_state(&memory, 0x1000, health).1.hook_count, None);

}

#[test]
fn typed_item_strings_require_the_string_descriptor_and_support_both_storage_sizes() {

    let mut memory = attribute("string");
    memory.string(0x5008, "EquippedItem");
    memory.string(0x4018, "Twist of Fate");
    let attributes = Instance::new(&memory, 0x1000).typed_attributes().unwrap().unwrap();
    assert_eq!(attributes.string("EquippedItem"), Some("Twist of Fate"));
    assert_eq!(attributes.boolean("EquippedItem"), None);
    memory.string(0x4018, "");
    assert_eq!(
        Instance::new(&memory, 0x1000)
            .typed_attributes()
            .unwrap()
            .unwrap()
            .string("EquippedItem"),
        Some("")
    );
    let long = "A longer item identity";
    memory.set(0x4018, 0x8000_usize);
    memory.set(0x4018 + offsets::misc::__string_length, long.len() as u64);
    memory.0[0x8000..0x8000 + long.len()].copy_from_slice(long.as_bytes());
    assert_eq!(
        Instance::new(&memory, 0x1000)
            .typed_attributes()
            .unwrap()
            .unwrap()
            .string("EquippedItem"),
        Some(long)
    );
    memory.string(0x7000, "double");
    assert_eq!(
        Instance::new(&memory, 0x1000)
            .typed_attributes()
            .unwrap()
            .unwrap()
            .string("EquippedItem"),
        None
    );

}

#[test]
fn invalid_string_length_does_not_invent_an_item_identity() {

    let mut memory = attribute("string");
    memory.string(0x5008, "EquippedItem");
    memory.set(0x4018 + offsets::misc::__string_length, 256_u64);
    assert_eq!(
        Instance::new(&memory, 0x1000)
            .typed_attributes()
            .unwrap()
            .unwrap()
            .string("EquippedItem"),
        None
    );

}

#[test]
fn spear_aim_mode_requires_the_current_typed_boolean() {

    let mut memory = attribute("bool");
    memory.string(0x5008, "spearmode");
    let health = CharacterHealth { current: Some(100.0), maximum: Some(100.0) };
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.weapon_aiming,
        Some(true)
    );
    memory.set(0x4018, 0_u64);
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.weapon_aiming,
        Some(false)
    );
    memory.string(0x7000, "double");
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.weapon_aiming,
        None
    );
    memory.string(0x5008, "IsChasing");
    memory.string(0x7000, "bool");
    memory.set(0x4018, 1_u64);
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.weapon_aiming,
        None
    );

}

#[test]
fn spear_resources_require_whole_nonnegative_typed_numbers() {

    let mut memory = attribute("double");
    memory.string(0x5008, "Spears");
    let health = CharacterHealth { current: Some(100.0), maximum: Some(100.0) };
    for (value, expected) in [
        (0.0, Some(0)),
        (3.0, Some(3)),
        (-1.0, None),
        (2.5, None),
        (f64::NAN, None),
        (f64::INFINITY, None),
        (u32::MAX as f64 + 1.0, None),
    ] {

        memory.set(0x4018, value);
        assert_eq!(
            read_actor_state(&memory, 0x1000, health).1.spear_count,
            expected
        );

    }
    memory.string(0x7000, "bool");
    memory.set(0x4018, 1_u64);
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.spear_count,
        None
    );

}

#[test]
fn numeric_payload_cannot_become_a_hooked_flag() {

    let memory = attribute("double");
    assert_eq!(
        Instance::new(&memory, 0x1000)
            .attribute_bool("IsHooked")
            .unwrap(),
        Some(true)
    );
    assert_eq!(state(&memory), ViolenceDistrictPlayerState::Unknown);

}

#[test]
fn spear_passive_tracks_true_false_and_missing_without_numeric_coercion() {

    let mut memory = attribute("bool");
    memory.string(0x5008, "special");
    let health = CharacterHealth { current: Some(100.0), maximum: Some(100.0) };
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.spear_passive,
        Some(true)
    );
    memory.set(0x4018, 0_u64);
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.spear_passive,
        Some(false)
    );
    memory.string(0x7000, "double");
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.spear_passive,
        None
    );
    memory.string(0x5008, "IsChasing");
    memory.string(0x7000, "bool");
    memory.set(0x4018, 1_u64);
    assert_eq!(
        read_actor_state(&memory, 0x1000, health).1.spear_passive,
        None
    );

}

#[test]
fn unsupported_layout_cannot_fall_back_to_untyped_flags() {

    let mut memory = attribute("bool");
    memory.set(0x3000, 2_u64);
    assert!(
        Instance::new(&memory, 0x1000)
            .typed_attributes()
            .unwrap()
            .is_none()
    );
    assert_eq!(
        Instance::new(&memory, 0x1000)
            .attribute_bool("IsHooked")
            .unwrap(),
        Some(true)
    );
    assert_eq!(state(&memory), ViolenceDistrictPlayerState::Unknown);

}
