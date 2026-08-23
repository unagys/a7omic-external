use super::*;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use bytemuck::{Pod, bytes_of};

    use crate::offsets;
    use crate::process::ProcessError;

    use super::*;

    struct FakeProcess {
        bytes: Mutex<HashMap<usize, u8>>,
    }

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
            assert!(value.len() < 16);
            let mut memory = self.bytes.lock().unwrap();
            for (index, byte) in value.as_bytes().iter().enumerate() {
                memory.insert(address + index, *byte);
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

    #[test]
    fn reads_equipped_ability_from_player_attributes() {
        let process = FakeProcess::new();
        let player = 0x1000;
        let component = 0x2000;
        let components = 0x3000;
        let entry = 0x4000;
        let listing = 0x5000;
        let name = 0x6000;
        let type_descriptor = 0x7000;
        let type_name = 0x8000;

        process.set(player + __component_map, component);
        process.set(component, components);
        process.set(component + 0x8, components + __component_stride);
        process.set(components, entry);
        process.set(entry + 0x10, listing);
        process.set(listing + __attribute_key, name);
        process.set(listing + 0x8, type_descriptor);
        process.set(type_descriptor + 0x8, type_name);
        process.set_string(name + __attribute_key_name, "EquippedAbility");
        process.set_string(type_name, "string");
        process.set_string(listing + __attribute_value, "Continuity Zero");

        assert_eq!(
            read_equipped_ability(&process, player).as_deref(),
            Some("Continuity Zero")
        );
    }

    #[test]
    fn ignores_players_without_equipped_ability() {
        let process = FakeProcess::new();

        assert_eq!(read_equipped_ability(&process, 0x1000), None);
    }

    #[test]
    fn reads_equipped_ability_after_first_32_attributes() {
        let process = FakeProcess::new();
        let player = 0x1000;
        let component = 0x2000;
        let components = 0x3000;
        let entry = 0x4000;
        let listing = 0x5000;
        let attribute = listing + 40 * __attribute_size;
        let name = 0x7000;
        let other_name = 0x8000;

        process.set(player + __component_map, component);
        process.set(component, components);
        process.set(component + 0x8, components + __component_stride);
        process.set(components, entry);
        process.set(entry, 41_u32);
        process.set(entry + 0x10, listing);
        process.set_string(other_name + __attribute_key_name, "Other");
        for index in 0..40 {
            process.set(listing + index * __attribute_size, other_name);
        }
        process.set(attribute + __attribute_key, name);
        process.set_string(name + __attribute_key_name, __equipped_ability);
        process.set_string(attribute + __attribute_value, "Pull");

        assert_eq!(
            read_equipped_ability(&process, player).as_deref(),
            Some("Pull")
        );
    }

    #[test]
    fn draws_selected_labels_as_one_centered_line() {
        let player = PlayerData {
            name: "Za_yed155".to_string(),
            staff_signal: false,
            equipped_ability: Some("Continuity Zero".to_string()),
            equipped_tool: None,
            distance: 10.0,
            parts: HashMap::new(),
            part_addresses: HashMap::new(),
            root_velocity: None,
            ..Default::default()
        };
        let mut commands = Vec::new();
        let settings = EspSettings {
            names: true,
            names_color: "#4E8CFF".to_string(),
            ability_esp: true,
            ability_esp_color: "#FF6B6B".to_string(),
            distance: true,
            distance_color: "#2FD4B1".to_string(),
            ..Default::default()
        };

        draw_labels(&mut commands, &player, Vec2 { x: 20.0, y: 30.0 }, &settings);

        assert_eq!(commands.len(), 1);
        let DrawCommand::TextLine {
            position,
            segments,
            size,
            font,
            centered,
        } = commands.last().unwrap()
        else {
            panic!("expected text line");
        };
        assert_eq!(*position, Vec2 { x: 20.0, y: 30.0 });
        assert_eq!(
            segments
                .iter()
                .map(|segment| segment.text.as_str())
                .collect::<Vec<_>>(),
            ["Za_yed155", " - ", "Continuity Zero", " - ", "10m"]
        );
        assert_eq!(segments[0].color, [78, 140, 255, 255]);
        assert_eq!(segments[2].color, [255, 107, 107, 255]);
        assert_eq!(segments[4].color, [47, 212, 177, 255]);
        assert_eq!(*size, __LABEL_FONT_SIZE);
        assert_eq!(*font, TextFont::InterMedium);
        assert!(*centered);
    }

    #[test]
    fn ability_toggle_does_not_add_player_name() {
        let player = PlayerData {
            name: "Za_yed155".to_string(),
            staff_signal: false,
            equipped_ability: Some("Continuity Zero".to_string()),
            equipped_tool: None,
            distance: 10.0,
            parts: HashMap::new(),
            part_addresses: HashMap::new(),
            root_velocity: None,
            ..Default::default()
        };
        let mut commands = Vec::new();
        let settings = EspSettings {
            ability_esp: true,
            ..Default::default()
        };

        draw_labels(&mut commands, &player, Vec2 { x: 20.0, y: 30.0 }, &settings);

        let DrawCommand::TextLine { segments, .. } = commands.last().unwrap() else {
            panic!("expected text line");
        };
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "Continuity Zero");
    }

    #[test]
    fn external2_layout_uses_tool_fallback_and_outlined_stack() {
        let player = PlayerData {
            name: "Za_yed155".to_string(),
            staff_signal: false,
            equipped_ability: None,
            equipped_tool: Some("Rapture".to_string()),
            distance: 10.0,
            parts: HashMap::new(),
            part_addresses: HashMap::new(),
            root_velocity: None,
            ..Default::default()
        };
        let mut commands = Vec::new();
        let settings = EspSettings {
            ability_esp: true,
            ability_esp_color: "#FF6B6B".to_string(),
            layout: EspLayout::External2,
            ..Default::default()
        };

        draw_labels(&mut commands, &player, Vec2 { x: 20.0, y: 30.0 }, &settings);

        assert_eq!(commands.len(), 5);
        let DrawCommand::TextLine {
            position,
            segments,
            size,
            centered,
            ..
        } = commands.last().unwrap()
        else {
            panic!("expected text line");
        };
        assert_eq!(*position, Vec2 { x: 20.0, y: 10.0 });
        assert_eq!(segments[0].text, "Rapture");
        assert_eq!(segments[0].color, [255, 107, 107, 255]);
        assert_eq!(*size, 15.0);
        assert!(*centered);
        let DrawCommand::TextLine { segments, .. } = &commands[0] else {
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
            distance: 10.0,
            parts: HashMap::new(),
            part_addresses: HashMap::new(),
            root_velocity: None,
            ..Default::default()
        };
        let mut commands = Vec::new();
        let settings = EspSettings {
            ability_esp: true,
            layout: EspLayout::External2,
            ..Default::default()
        };

        draw_labels(&mut commands, &player, Vec2 { x: 20.0, y: 30.0 }, &settings);

        let DrawCommand::TextLine { segments, .. } = commands.last().unwrap() else {
            panic!("expected text line");
        };
        assert_eq!(segments[0].text, "[DEAD]");
    }
}
