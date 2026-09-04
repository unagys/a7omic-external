#![allow(non_upper_case_globals)]

use std::collections::HashMap;

use crate::games::bladeball::auto_parry::blade_ball_loaded;
use crate::sdk::Instance;
use crate::settings::{AppSettings, BladeBallEspSettings};
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::render::parse_color;
use crate::shared::shared_math::Vec2;
use crate::{
    games::esp::{ProjectedPlayer, point_on_screen},
    platform::process_session::ResolvedAddresses,
    process::TargetProcess,
    process::WindowBounds,
};

use super::icon_cache;
use crate::services::players::PlayerSnapshot as PlayerData;

const __PILL_BACKGROUND: [u8; 4] = [17, 17, 17, 246];
const __PILL_WHITE: [u8; 4] = [255, 255, 255, 255];
const __equipped_ability: &str = "EquippedAbility";
const __current_ability: &str = "CurrentlyEquippedAbility";

#[derive(Clone, Copy)]
struct PillStyle {
    height: f32,
    font_size: f32,
    padding: f32,
    ability_size: f32,
    icon_gap: f32,
}

pub(crate) fn read_target_ability(
    player: Instance<'_>,
    local_player_address: usize,
) -> Option<String> {
    if player.address == 0 || player.address == local_player_address {
        return None;
    }

    for name in [__current_ability, __equipped_ability] {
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

pub(crate) fn enrich_players(
    process: &TargetProcess,
    addresses: &ResolvedAddresses,
    settings: &AppSettings,
    players: &mut [PlayerData],
) -> Result<(), String> {

    if !settings.blade_ball.esp.enabled || !settings.blade_ball.esp.ability_esp {
        return Ok(());
    }
    if !blade_ball_loaded(process, addresses.data_model) {
        clear_player_abilities(players);
        return Ok(());
    }
    refresh_ability_icons(Instance::new(process, addresses.data_model));
    for player in players {
        if player.bot {
            player.equipped_ability = None;
            continue;
        }
        player.equipped_ability = read_target_ability(
            Instance::new(process, player.key.player_address),
            addresses.local_player,
        );
    }
    Ok(())

}

fn clear_player_abilities(players: &mut [PlayerData]) {

    for player in players {
        player.equipped_ability = None;
    }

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

pub(crate) fn draw_frame(
    frame: &mut RenderFrame,
    players: &[ProjectedPlayer<'_>],
    bounds: WindowBounds,
    settings: &BladeBallEspSettings,
) {
    if !settings.enabled || !settings.ability_esp {
        return;
    }
    for player in players {
        if point_on_screen(player.projection.center, bounds) {
            draw_label(
                frame,
                player.player,
                player.projection.min,
                player.projection.max,
                settings,
            );
        }
    }
}

fn draw_label(
    frame: &mut RenderFrame,
    player: &PlayerData,
    min: Vec2,
    max: Vec2,
    settings: &BladeBallEspSettings,
) {
    let Some(ability) = player
        .equipped_ability
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return;
    };

    let avatar_height = max.y - min.y;
    let style = pill_style(avatar_height);
    let width = ability_width(ability, style);
    let viewport_padding = 4.0;
    let maximum_left = (frame.width as f32 - width - viewport_padding).max(viewport_padding);
    let left = ((min.x + max.x - width) * 0.5).clamp(viewport_padding, maximum_left);
    let avatar_gap = (avatar_height * 0.12).clamp(8.0, 80.0);
    let top = (min.y - avatar_gap - style.height).max(viewport_padding);
    draw_ability_pill(frame, ability, settings, style, left, top, width);
}

fn pill_style(avatar_height: f32) -> PillStyle {
    let height = (avatar_height * 0.13).clamp(24.0, 96.0);
    PillStyle {
        height,
        font_size: (height * 0.38).clamp(10.0, 36.0),
        padding: height * 0.22,
        ability_size: height * 0.62,
        icon_gap: height * 0.13,
    }
}

fn ability_width(text: &str, style: PillStyle) -> f32 {
    let content = style.ability_size
        + style.icon_gap
        + estimated_text_width(text, style.font_size)
        + style.padding * 2.0;
    content.max(style.height * 2.63)
}

fn draw_ability_pill(
    frame: &mut RenderFrame,
    ability: &str,
    settings: &BladeBallEspSettings,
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
            alpha: 255,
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
        outline: true,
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

#[cfg(test)]
#[path = "ability_esp_reader_tests.rs"]
mod reader_tests;
