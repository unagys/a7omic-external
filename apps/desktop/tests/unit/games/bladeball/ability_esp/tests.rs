use super::*;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use bytemuck::{Pod, bytes_of};

    use crate::offsets;
    use crate::process::{ProcessError, ProcessIo};

    use super::*;

    const test_component_map: usize = 0x38;
    const test_attribute_key_name: usize = 0x8;
    const test_attribute_value: usize = 0x18;
    const test_attribute_size: usize = 0x58;
    const test_component_stride: usize = 0x10;

    struct FakeProcess {
        bytes: Mutex<HashMap<usize, u8>>,
    }

    fn set_string_attribute(process: &FakeProcess, player: usize, name: &str, value: &str, index: usize) {

        let component = player + 0x1000;
        let components = player + 0x2000;
        let bucket = index / 128;
        let slot = index % 128;
        let entry = player + 0x3000 + bucket * 0x100;
        let listing = player + 0x4000 + bucket * 0x1000;
        let name_address = player + 0x8000 + index * 0x100;

        process.set(player + test_component_map, component);
        process.set(component, components);
        process.set(component + 0x8, components + (bucket + 1) * test_component_stride);
        process.set(components + bucket * test_component_stride, entry);
        process.set(entry, (slot + 1) as u32);
        process.set(entry + 0x10, listing);
        process.set(listing + slot * test_attribute_size, name_address);
        process.set_string(name_address + test_attribute_key_name, name);
        process.set_string(listing + slot * test_attribute_size + test_attribute_value, value);

    }

    fn set_bool_attribute(process: &FakeProcess, instance: usize, name: &str, value: bool, index: usize) {

        let component = instance + 0x1000;
        let components = instance + 0x2000;
        let entry = instance + 0x3000;
        let listing = instance + 0x4000;
        let name_address = instance + 0x8000 + index * 0x100;

        process.set(instance + test_component_map, component);
        process.set(component, components);
        process.set(component + 0x8, components + test_component_stride);
        process.set(components, entry);
        process.set(entry, (index + 1) as u32);
        process.set(entry + 0x10, listing);
        process.set(listing + index * test_attribute_size, name_address);
        process.set_string(name_address + test_attribute_key_name, name);
        process.set(listing + index * test_attribute_size + test_attribute_value, u8::from(value));

    }

    impl FakeProcess {
        fn new() -> Self {

            Self { bytes: Mutex::new(HashMap::new()) }

        }

        fn set<T: Pod>(&self, address: usize, value: T) {

            let mut memory = self.bytes.lock().unwrap();
            for (index, byte) in bytes_of(&value).iter().enumerate() {
                memory.insert(address + index, *byte);
            }

        }

        fn set_string(&self, address: usize, value: &str) {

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
            self.set(address + offsets::misc::string_length(), value.len() as u64);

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
    fn reads_equipped_ability_from_player_attributes() {

        let process = FakeProcess::new();
        let player = 0x1000;
        set_string_attribute(&process, player, "EquippedAbility", "Continuity Zero", 0);

        assert_eq!(
            read_target_ability(Instance::new(&process, player), 0x9000).as_deref(),
            Some("Continuity Zero")
        );

    }

    #[test]
    fn current_ability_wins_when_the_loadout_attribute_is_stale() {

        let process = FakeProcess::new();
        let player = 0x1000;
        set_string_attribute(&process, player, equipped_ability_attribute, "Infinity", 0);
        set_string_attribute(&process, player, current_ability_attribute, "Rapture", 1);

        assert_eq!(
            read_equipped_ability(Instance::new(&process, player)).as_deref(),
            Some("Rapture")
        );

    }

    #[test]
    fn ignores_players_without_equipped_ability() {

        let process = FakeProcess::new();

        assert_eq!(
            read_target_ability(Instance::new(&process, 0x1000), 0x9000),
            None
        );

    }

    #[test]
    fn reads_equipped_ability_after_sparse_attribute_slots() {

        let process = FakeProcess::new();
        let player = 0x1000;
        set_string_attribute(&process, player, equipped_ability_attribute, "Pull", 40);

        assert_eq!(
            read_target_ability(Instance::new(&process, player), 0x9000).as_deref(),
            Some("Pull")
        );

    }

    #[test]
    fn never_uses_the_local_players_ability_for_a_target() {

        let process = FakeProcess::new();
        let local_player = 0x1000;
        let target_player = 0x20_000;
        set_string_attribute(&process, local_player, equipped_ability_attribute, "Guardian Angel", 0);
        set_string_attribute(&process, target_player, equipped_ability_attribute, "Rapture", 0);

        assert_eq!(
            read_target_ability(Instance::new(&process, local_player), local_player),
            None
        );
        assert_eq!(
            read_target_ability(Instance::new(&process, target_player), local_player).as_deref(),
            Some("Rapture")
        );

    }

    #[test]
    fn reads_ability_and_parry_cooldowns_from_the_target_only() {

        let process = FakeProcess::new();
        let local_player = 0x1000;
        let target_player = 0x20_000;
        let target_character = 0x40_000;
        set_bool_attribute(&process, target_player, "AbilityCooldown", true, 0);
        set_bool_attribute(&process, target_player, "ParryCooldown", true, 1);
        set_bool_attribute(&process, local_player, "AbilityCooldown", false, 0);
        set_bool_attribute(&process, local_player, "ParryCooldown", false, 1);
        let player_attribute_names = Instance::new(&process, target_player).attribute_names().ok();

        assert_eq!(
            read_target_readiness(
                Instance::new(&process, target_player),
                Instance::new(&process, target_character),
                local_player,
                true,
                true,
                player_attribute_names.as_deref(),
            ),
            AbilityReadiness {
                ability: false,
                parry: false,
            }
        );

    }

    #[test]
    fn local_cooldowns_never_hide_a_targets_ready_icons() {

        let process = FakeProcess::new();
        let local_player = 0x1000;
        let target_player = 0x20_000;
        let target_character = 0x40_000;
        set_bool_attribute(&process, local_player, "AbilityCooldown", true, 0);
        set_bool_attribute(&process, local_player, "ParryCooldown", true, 1);
        let player_attribute_names = Instance::new(&process, target_player).attribute_names().ok();

        assert_eq!(
            read_target_readiness(
                Instance::new(&process, target_player),
                Instance::new(&process, target_character),
                local_player,
                true,
                true,
                player_attribute_names.as_deref(),
            ),
            AbilityReadiness {
                ability: true,
                parry: true,
            }
        );

    }

    #[test]
    fn local_player_never_gets_target_readiness() {

        let process = FakeProcess::new();
        let local_player = 0x1000;
        let local_character = 0x20_000;

        assert_eq!(
            read_target_readiness(
                Instance::new(&process, local_player),
                Instance::new(&process, local_character),
                local_player,
                true,
                true,
                None,
            ),
            AbilityReadiness::default()
        );

    }

    #[test]
    fn explicit_target_ready_flags_hide_unavailable_icons() {

        let process = FakeProcess::new();
        let local_player = 0x1000;
        let target_player = 0x20_000;
        let target_character = 0x40_000;
        set_bool_attribute(&process, target_player, "CanUseAbility", false, 0);
        set_bool_attribute(&process, target_player, "CanParry", false, 1);
        let player_attribute_names = Instance::new(&process, target_player).attribute_names().ok();

        assert_eq!(
            read_target_readiness(
                Instance::new(&process, target_player),
                Instance::new(&process, target_character),
                local_player,
                true,
                true,
                player_attribute_names.as_deref(),
            ),
            AbilityReadiness {
                ability: false,
                parry: false,
            }
        );

    }

    #[test]
    fn draws_centered_text_with_only_username_and_ability() {

        let player = PlayerData {
            name: "Blue_Khezu".to_string(),
            equipped_ability: Some("Rapture".to_string()),
            ability_ready: true,
            parry_ready: true,
            ..Default::default()
        };
        let mut frame = RenderFrame { width: 798, height: 932, ..Default::default() };
        let settings = EspSettings {
            names: true,
            names_color: "#FFFFFF".to_string(),
            ability_esp: true,
            ability_esp_color: "#FF6B6B".to_string(),
            distance: true,
            ..Default::default()
        };

        draw_labels(&mut frame, &player, Vec2 { x: 320.0, y: 200.0 }, Vec2 { x: 478.0, y: 840.0 }, &settings);

        assert_eq!(frame.commands.len(), 2);
        for (command, (text, color, y)) in frame.commands.iter().zip([
            ("Blue_Khezu", [255, 255, 255, 255], 178.0),
            ("Rapture", [255, 107, 107, 255], 194.0),
        ]) {

            let DrawCommand::TextLine { position, segments, size, font, centered } = command else {
                panic!("expected text without a background or icon");
            };
            assert_eq!(*position, Vec2 { x: 399.0, y });
            assert_eq!(segments.len(), 1);
            assert_eq!(segments[0].text, text);
            assert_eq!(segments[0].color, color);
            assert_eq!(*size, 13.0);
            assert_eq!(*font, TextFont::Inter);
            assert!(*centered);

        }

    }

    #[test]
    fn ability_toggle_does_not_add_player_name() {

        let player = PlayerData {
            name: "Za_yed155".to_string(),
            staff_signal: false,
            equipped_ability: Some("Continuity Zero".to_string()),
            equipped_tool: None,
            distance: Some(10.0),
            parts: HashMap::new(),
            part_addresses: HashMap::new(),
            root_velocity: None,
            ..Default::default()
        };
        let mut frame = RenderFrame { width: 800, height: 600, ..Default::default() };
        let settings = EspSettings { ability_esp: true, ..Default::default() };

        draw_labels(&mut frame, &player, Vec2 { x: 180.0, y: 200.0 }, Vec2 { x: 220.0, y: 500.0 }, &settings);

        let labels = frame
            .commands
            .iter()
            .filter_map(|command| match command {

                DrawCommand::TextLine { segments, .. } => Some(segments[0].text.as_str()),
                _ => None,

            })
            .collect::<Vec<_>>();
        assert_eq!(labels, ["Continuity Zero"]);

    }

    #[test]
    fn readiness_never_adds_a_status_label() {

        let player = PlayerData {
            name: "Blue_Khezu".to_string(),
            equipped_ability: Some("Rapture".to_string()),
            ability_ready: false,
            parry_ready: true,
            ..Default::default()
        };
        let mut frame = RenderFrame { width: 800, height: 600, ..Default::default() };
        let settings = EspSettings { ability_esp: true, ..Default::default() };

        draw_labels(&mut frame, &player, Vec2 { x: 180.0, y: 200.0 }, Vec2 { x: 220.0, y: 500.0 }, &settings);

        assert!(!frame.commands.iter().any(|command| matches!(
            command,
            DrawCommand::Polygon { .. } | DrawCommand::FilledCircle { .. }
        )));
        assert_eq!(frame.commands.len(), 1);
        assert!(matches!(frame.commands[0], DrawCommand::TextLine { .. }));

    }

    #[test]
    fn external2_layout_uses_tool_fallback_and_outlined_stack() {

        let player = PlayerData {
            name: "Za_yed155".to_string(),
            staff_signal: false,
            equipped_ability: None,
            equipped_tool: Some("Rapture".to_string()),
            distance: Some(10.0),
            parts: HashMap::new(),
            part_addresses: HashMap::new(),
            root_velocity: None,
            ..Default::default()
        };
        let mut frame = RenderFrame { width: 800, height: 600, ..Default::default() };
        let settings = EspSettings {
            ability_esp: true,
            ability_esp_color: "#FF6B6B".to_string(),
            layout: EspLayout::External2,
            ..Default::default()
        };

        draw_labels(&mut frame, &player, Vec2 { x: 15.0, y: 34.0 }, Vec2 { x: 25.0, y: 134.0 }, &settings);

        assert_eq!(frame.commands.len(), 5);
        let DrawCommand::TextLine { position, segments, size, centered, .. } = frame.commands.last().unwrap() else {
            panic!("expected text line");
        };
        assert_eq!(*position, Vec2 { x: 20.0, y: 10.0 });
        assert_eq!(segments[0].text, "Rapture");
        assert_eq!(segments[0].color, [255, 107, 107, 255]);
        assert_eq!(*size, 15.0);
        assert!(*centered);
        let DrawCommand::TextLine { segments, .. } = &frame.commands[0] else {
            panic!("expected text line");
        };
        assert_eq!(segments[0].color, [0, 0, 0, 255]);

    }

    #[test]
    fn external2_layout_marks_missing_ability_and_tool_as_dead() {

        let player = PlayerData {
            name: "Za_yed155".to_string(),
            staff_signal: false,
            equipped_ability: None,
            equipped_tool: None,
            distance: Some(10.0),
            parts: HashMap::new(),
            part_addresses: HashMap::new(),
            root_velocity: None,
            ..Default::default()
        };
        let mut frame = RenderFrame { width: 800, height: 600, ..Default::default() };
        let settings = EspSettings {
            ability_esp: true,
            layout: EspLayout::External2,
            ..Default::default()
        };

        draw_labels(&mut frame, &player, Vec2 { x: 15.0, y: 34.0 }, Vec2 { x: 25.0, y: 134.0 }, &settings);

        let DrawCommand::TextLine { segments, .. } = frame.commands.last().unwrap() else {
            panic!("expected text line");
        };
        assert_eq!(segments[0].text, "[DEAD]");

    }
}
