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

    read_equipped_ability(player)
}

pub(crate) fn read_equipped_ability(player: Instance<'_>) -> Option<String> {
    if player.address == 0 {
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

mod render;
pub(crate) use render::parse_color;
use render::{
    ability_width, draw_ability_pill, draw_external2_labels, draw_identity_pill, identity_text,
    identity_width, pill_style,
};

#[cfg(test)]
#[path = "tests.rs"]
mod reader_tests;
