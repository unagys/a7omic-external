#![allow(non_upper_case_globals)]

use std::collections::HashMap;

use crate::sdk::Instance;
use crate::settings::{EspLayout, EspSettings};
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::math::Vec2;

use super::icon_cache;
use crate::services::players::PlayerSnapshot as PlayerData;

const __PILL_BACKGROUND: [u8; 4] = [17, 17, 17, 246];
const __PILL_WHITE: [u8; 4] = [255, 255, 255, 255];
const __equipped_ability: &str = "EquippedAbility";
const __current_ability: &str = "CurrentlyEquippedAbility";

#[derive(Clone, Copy)]
struct PillStyle {
    height: f32,
    gap: f32,
    font_size: f32,
    padding: f32,
    avatar_size: f32,
    ability_size: f32,
    icon_gap: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AbilityReadiness {
    pub ability: bool,
    pub parry: bool,
}

pub(crate) fn read_target_ability(
    player: Instance<'_>,
    local_player_address: usize,
) -> Option<String> {
    if player.address == 0 || player.address == local_player_address {
        return None;
    }

    for name in [__equipped_ability, __current_ability] {
        let Some(value) = player.attribute_string(name).ok().flatten() else {
            continue;
        };
        let value = value.trim();
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }

    None
}

pub(crate) fn refresh_ability_icons(data_model: Instance<'_>) {
    if !icon_cache::needs_ability_sources() {
        return;
    }

    icon_cache::replace_ability_sources(read_ability_icon_catalog(data_model));
}

fn read_ability_icon_catalog(data_model: Instance<'_>) -> HashMap<String, String> {
    let Some(replicated_storage) = data_model.find_class("ReplicatedStorage").ok().flatten() else {
        return HashMap::new();
    };
    let Some(misc) = replicated_storage.find_child("Misc").ok().flatten() else {
        return HashMap::new();
    };
    let Some(data_abilities) = misc.find_child("DataAbilities").ok().flatten() else {
        return HashMap::new();
    };

    data_abilities
        .children()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|ability| {
            let name = ability
                .attribute_string("Name")
                .ok()
                .flatten()
                .or_else(|| ability.name().ok())?;
            let icon = ability.attribute_string("Icon").ok().flatten()?;
            let name = name.trim();
            let icon = icon.trim();
            (!name.is_empty() && !icon.is_empty()).then(|| (name.to_string(), icon.to_string()))
        })
        .collect()
}

pub(crate) fn read_target_readiness(
    player: Instance<'_>,
    character: Instance<'_>,
    local_player_address: usize,
    has_ability: bool,
    alive: bool,
) -> AbilityReadiness {
    if player.address == 0 || character.address == 0 || player.address == local_player_address {
        return AbilityReadiness::default();
    }

    let mut readiness = AbilityReadiness {
        ability: has_ability && alive,
        parry: alive,
    };
    if !alive {
        return readiness;
    }

    let player_read = apply_cooldown_flags(player, &mut readiness);
    let character_read = apply_cooldown_flags(character, &mut readiness);
    if !player_read && !character_read {
        return AbilityReadiness::default();
    }
    readiness
}

pub(crate) fn draw_labels(
    frame: &mut RenderFrame,
    player: &PlayerData,
    min: Vec2,
    max: Vec2,
    settings: &EspSettings,
) {
    if settings.layout == EspLayout::External2 {
        draw_external2_labels(
            &mut frame.commands,
            player,
            Vec2 {
                x: (min.x + max.x) * 0.5,
                y: min.y - 4.0,
            },
            settings,
        );
        return;
    }

    let avatar_height = max.y - min.y;
    let style = pill_style(avatar_height);
    let mut widths = Vec::with_capacity(2);
    let identity = identity_text(player, settings);
    if let Some(text) = identity.as_deref() {
        widths.push(identity_width(text, style));
    }
    let ability = settings
        .ability_esp
        .then_some(player.equipped_ability.as_deref())
        .flatten()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(ability) = ability {
        widths.push(ability_width(ability, style));
    }
    if widths.is_empty() {
        return;
    }

    let total_width =
        widths.iter().sum::<f32>() + style.gap * widths.len().saturating_sub(1) as f32;
    let viewport_padding = 4.0;
    let maximum_left = (frame.width as f32 - total_width - viewport_padding).max(viewport_padding);
    let mut left = ((min.x + max.x - total_width) * 0.5).clamp(viewport_padding, maximum_left);
    let avatar_gap = (avatar_height * 0.12).clamp(8.0, 80.0);
    let top = (min.y - avatar_gap - style.height).max(viewport_padding);
    let mut width_index = 0;

    if let Some(text) = identity.as_deref() {
        let width = widths[width_index];
        draw_identity_pill(frame, player, text, settings, style, left, top, width);
        left += width + style.gap;
        width_index += 1;
    }
    if let Some(ability) = ability {
        let width = widths[width_index];
        draw_ability_pill(frame, ability, settings, style, left, top, width);
    }
}

fn apply_cooldown_flags(instance: Instance<'_>, readiness: &mut AbilityReadiness) -> bool {
    let Ok(names) = instance.attribute_names() else {
        return false;
    };
    for name in names {
        let normalized = normalize_attribute(&name);
        let ability_blocker = matches!(
            normalized.as_str(),
            "abilitycooldown"
                | "abilityoncooldown"
                | "inabilitycooldown"
                | "abilitydisabled"
                | "disableability"
                | "abilityblocked"
                | "noability"
        ) || (normalized.contains("ability")
            && normalized.ends_with("cooldown"));
        let parry_blocker = matches!(
            normalized.as_str(),
            "stunned"
                | "donotparry"
                | "chargingadrenaline"
                | "inlobbyparrycooldown"
                | "parrycooldown"
                | "blockcooldown"
                | "parrydisabled"
                | "blockdisabled"
                | "noparry"
        ) || ((normalized.contains("parry") || normalized.contains("block"))
            && normalized.ends_with("cooldown"));
        let ability_ready = matches!(
            normalized.as_str(),
            "abilityready" | "abilityavailable" | "canuseability"
        );
        let parry_ready = matches!(
            normalized.as_str(),
            "parryready" | "parryavailable" | "canparry" | "canblock"
        );
        if !ability_blocker && !parry_blocker && !ability_ready && !parry_ready {
            continue;
        }
        let value = instance
            .attribute_bool(&name)
            .ok()
            .flatten()
            .unwrap_or(false);
        if (ability_blocker && value) || (ability_ready && !value) {
            readiness.ability = false;
        }
        if (parry_blocker && value) || (parry_ready && !value) {
            readiness.parry = false;
        }
    }
    true
}

fn normalize_attribute(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn pill_style(avatar_height: f32) -> PillStyle {
    let height = (avatar_height * 0.13).clamp(24.0, 96.0);
    PillStyle {
        height,
        gap: height * 0.19,
        font_size: (height * 0.38).clamp(10.0, 36.0),
        padding: height * 0.22,
        avatar_size: height * 0.5,
        ability_size: height * 0.62,
        icon_gap: height * 0.13,
    }
}

fn identity_text(player: &PlayerData, settings: &EspSettings) -> Option<String> {
    settings.names.then(|| player.name.clone())
}

fn identity_width(text: &str, style: PillStyle) -> f32 {
    let content = style.avatar_size
        + style.icon_gap
        + estimated_text_width(text, style.font_size)
        + style.padding * 2.0;
    content.max(style.height * 4.0)
}

fn ability_width(text: &str, style: PillStyle) -> f32 {
    let content = style.ability_size
        + style.icon_gap
        + estimated_text_width(text, style.font_size)
        + style.padding * 2.0;
    content.max(style.height * 2.63)
}

fn draw_identity_pill(
    frame: &mut RenderFrame,
    player: &PlayerData,
    text: &str,
    settings: &EspSettings,
    style: PillStyle,
    left: f32,
    top: f32,
    width: f32,
) {
    draw_pill_background(&mut frame.commands, left, top, width, style.height);
    let text_width = estimated_text_width(text, style.font_size);
    let content_width = style.avatar_size + style.icon_gap + text_width;
    let content_left = left + (width - content_width) * 0.5;
    frame.commands.push(DrawCommand::AvatarCircle {
        center: Vec2 {
            x: content_left + style.avatar_size * 0.5,
            y: top + style.height * 0.5,
        },
        radius: style.avatar_size * 0.5,
        image: icon_cache::avatar_image(player.user_id),
        fallback_color: [232, 232, 234, 230],
    });
    push_pill_text(
        &mut frame.commands,
        Vec2 {
            x: content_left + style.avatar_size + style.icon_gap,
            y: top + (style.height + style.font_size) * 0.5,
        },
        text,
        parse_color(&settings.names_color),
        style.font_size,
    );
}

fn draw_ability_pill(
    frame: &mut RenderFrame,
    ability: &str,
    settings: &EspSettings,
    style: PillStyle,
    left: f32,
    top: f32,
    width: f32,
) {
    draw_pill_background(&mut frame.commands, left, top, width, style.height);
    let text_width = estimated_text_width(ability, style.font_size);
    let content_width = style.ability_size + style.icon_gap + text_width;
    let content_left = left + (width - content_width) * 0.5;
    let icon_center = Vec2 {
        x: content_left + style.ability_size * 0.5,
        y: top + style.height * 0.5,
    };
    if let Some(image) = icon_cache::ability_image(ability) {
        frame.commands.push(DrawCommand::TextureRect {
            min: Vec2 {
                x: icon_center.x - style.ability_size * 0.5,
                y: icon_center.y - style.ability_size * 0.5,
            },
            max: Vec2 {
                x: icon_center.x + style.ability_size * 0.5,
                y: icon_center.y + style.ability_size * 0.5,
            },
            image,
        });
    } else {
        draw_sword_icon(
            &mut frame.commands,
            icon_center,
            style.ability_size,
            __PILL_WHITE,
        );
    }
    push_pill_text(
        &mut frame.commands,
        Vec2 {
            x: content_left + style.ability_size + style.icon_gap,
            y: top + (style.height + style.font_size) * 0.5,
        },
        ability,
        parse_color(&settings.ability_esp_color),
        style.font_size,
    );
}

fn draw_pill_background(
    commands: &mut Vec<DrawCommand>,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
) {
    commands.push(DrawCommand::FilledRoundedRect {
        min: Vec2 { x: left, y: top },
        max: Vec2 {
            x: left + width,
            y: top + height,
        },
        radius: height * 0.5,
        color: __PILL_BACKGROUND,
    });
}

fn push_pill_text(
    commands: &mut Vec<DrawCommand>,
    position: Vec2,
    text: &str,
    color: [u8; 4],
    size: f32,
) {
    commands.push(DrawCommand::TextLine {
        position,
        segments: vec![TextSegment {
            text: text.to_string(),
            color,
        }],
        size,
        font: TextFont::InterMedium,
        centered: false,
    });
}

fn draw_sword_icon(commands: &mut Vec<DrawCommand>, center: Vec2, size: f32, color: [u8; 4]) {
    let offset = size * 0.34;
    let thickness = (size * 0.1).max(1.5);
    commands.push(DrawCommand::Line {
        start: Vec2 {
            x: center.x - offset,
            y: center.y + offset,
        },
        end: Vec2 {
            x: center.x + offset,
            y: center.y - offset,
        },
        color,
        thickness,
    });
    commands.push(DrawCommand::Line {
        start: Vec2 {
            x: center.x - size * 0.2,
            y: center.y + size * 0.08,
        },
        end: Vec2 {
            x: center.x + size * 0.08,
            y: center.y + size * 0.36,
        },
        color,
        thickness,
    });
}

fn estimated_text_width(text: &str, font_size: f32) -> f32 {
    text.chars()
        .map(|character| match character {
            'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' => 0.28,
            'f' | 'r' | 't' => 0.4,
            'm' | 'w' | 'M' | 'W' | '@' => 0.86,
            ' ' => 0.32,
            character if character.is_ascii_uppercase() => 0.66,
            _ => 0.56,
        })
        .sum::<f32>()
        * font_size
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

#[cfg(test)]
#[path = "tests.rs"]
mod reader_tests;
