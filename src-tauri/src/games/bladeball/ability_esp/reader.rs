#![allow(non_upper_case_globals)]

use crate::process::{ProcessIo, read_value};
use crate::sdk::read_string;
use crate::settings::{EspLayout, EspSettings};
use crate::shared::frame::{DrawCommand, TextFont, TextSegment};
use crate::shared::math::Vec2;

use crate::services::players::PlayerSnapshot as PlayerData;
const __LABEL_FONT_SIZE: f32 = 14.0;
const __component_map: usize = 0x38;
const __attribute_key: usize = 0x0;
const __attribute_key_name: usize = 0x8;
const __attribute_value: usize = 0x18;
const __attribute_size: usize = 0x58;
const __component_stride: usize = 0x10;
const __max_component_span: usize = 0x100000;
const __max_attributes: usize = 256;
const __equipped_ability: &str = "EquippedAbility";
const __current_ability: &str = "CurrentlyEquippedAbility";

pub(crate) fn read_equipped_ability(process: &dyn ProcessIo, player: usize) -> Option<String> {
    let mut current_ability = None;
    let component = read_pointer(process, player + __component_map)?;
    let start = read_pointer(process, component)?;
    let end = read_pointer(process, component + 0x8)?;
    let span = end.checked_sub(start)?;
    if span == 0 || span > __max_component_span {
        return None;
    }

    for component_offset in (0..span).step_by(__component_stride) {
        let Some(entry) = read_pointer(process, start + component_offset) else {
            continue;
        };
        let Some(listing) = read_pointer(process, entry + 0x10) else {
            continue;
        };
        let count = read_value::<u32>(process, entry)
            .ok()
            .map(|count| count as usize)
            .filter(|count| *count > 0 && *count <= __max_attributes)
            .unwrap_or(__max_attributes);

        for index in 0..count {
            let attribute = listing + index * __attribute_size;
            let Some(name_address) = read_pointer(process, attribute + __attribute_key) else {
                break;
            };
            let Some(name_string) = name_address.checked_add(__attribute_key_name) else {
                break;
            };
            let Ok(name) = read_string(process, name_string) else {
                break;
            };
            if name != __equipped_ability && name != __current_ability {
                continue;
            }

            let Ok(value) = read_string(process, attribute + __attribute_value) else {
                continue;
            };
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            if name == __equipped_ability {
                return Some(value.to_string());
            }
            current_ability.get_or_insert_with(|| value.to_string());
        }
    }

    current_ability
}

pub(crate) fn draw_labels(
    commands: &mut Vec<DrawCommand>,
    player: &PlayerData,
    position: Vec2,
    settings: &EspSettings,
) {
    if settings.layout == EspLayout::External2 {
        draw_external2_labels(commands, player, position, settings);
        return;
    }

    let mut values = Vec::new();
    if settings.names {
        values.push(TextSegment {
            text: player.name.clone(),
            color: parse_color(&settings.names_color),
        });
    }
    if settings.ability_esp
        && let Some(ability) = player.equipped_ability.as_deref()
    {
        values.push(TextSegment {
            text: ability.to_string(),
            color: parse_color(&settings.ability_esp_color),
        });
    }
    if settings.distance {
        values.push(TextSegment {
            text: format!("{}m", player.distance as i32),
            color: parse_color(&settings.distance_color),
        });
    }
    if values.is_empty() {
        return;
    }

    let mut segments = Vec::with_capacity(values.len() * 2 - 1);
    for (index, value) in values.into_iter().enumerate() {
        if index > 0 {
            segments.push(TextSegment {
                text: " - ".to_string(),
                color: [205, 205, 207, 255],
            });
        }
        segments.push(value);
    }

    commands.push(DrawCommand::TextLine {
        position,
        segments,
        size: __LABEL_FONT_SIZE,
        font: TextFont::InterMedium,
        centered: true,
    });
}

fn draw_external2_labels(
    commands: &mut Vec<DrawCommand>,
    player: &PlayerData,
    position: Vec2,
    settings: &EspSettings,
) {
    let mut lines = Vec::new();
    if settings.names {
        lines.push((player.name.clone(), parse_color(&settings.names_color)));
    }
    if settings.ability_esp {
        let ability = player
            .equipped_ability
            .as_deref()
            .or(player.equipped_tool.as_deref())
            .unwrap_or("[DEAD]");
        lines.push((
            ability.to_string(),
            parse_color(&settings.ability_esp_color),
        ));
    }
    if settings.distance {
        lines.push((
            format!("{}m", player.distance as i32),
            parse_color(&settings.distance_color),
        ));
    }
    let mut y = position.y - lines.len() as f32 * 15.0 - 5.0;
    for (text, color) in lines {
        push_outlined_line(commands, Vec2 { x: position.x, y }, text, color);
        y += 15.0;
    }
}

fn push_outlined_line(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: String,
    color: [u8; 4],
) {
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        commands.push(DrawCommand::TextLine {
            position: Vec2 {
                x: position.x + x,
                y: position.y + y,
            },
            segments: vec![TextSegment {
                text: text.clone(),
                color: [0, 0, 0, 255],
            }],
            size: 15.0,
            font: TextFont::InterMedium,
            centered: true,
        });
    }
    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment { text, color }],
        size: 15.0,
        font: TextFont::InterMedium,
        centered: true,
    });
}

pub(crate) fn parse_color(value: &str) -> [u8; 4] {
    if value.len() != 7 || !value.starts_with('#') {
        return [255, 255, 255, 255];
    }

    let red = u8::from_str_radix(&value[1..3], 16);
    let green = u8::from_str_radix(&value[3..5], 16);
    let blue = u8::from_str_radix(&value[5..7], 16);
    match (red, green, blue) {
        (Ok(red), Ok(green), Ok(blue)) => [red, green, blue, 255],
        _ => [255, 255, 255, 255],
    }
}

fn read_pointer(process: &dyn ProcessIo, address: usize) -> Option<usize> {
    read_value(process, address)
        .ok()
        .filter(|value| *value != 0)
}

#[cfg(test)]
#[path = "tests.rs"]
mod reader_tests;
