#![allow(non_upper_case_globals)]

use std::collections::HashMap;

use crate::sdk::Instance;
use crate::settings::{EspLayout, EspSettings};
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::math::Vec2;

use super::icon_cache;
use crate::services::players::PlayerSnapshot as PlayerData;

const equipped_ability_attribute: &str = "EquippedAbility";
const current_ability_attribute: &str = "CurrentlyEquippedAbility";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct AbilityReadiness {
    pub ability: bool,
    pub parry: bool,
}

pub(crate) fn read_target_ability(player: Instance<'_>, local_player_address: usize) -> Option<String> {

    if player.address == 0 || player.address == local_player_address {
        return None;
    }

    read_equipped_ability(player)

}

pub(crate) fn read_equipped_ability(player: Instance<'_>) -> Option<String> {

    if player.address == 0 {
        return None;
    }

    for name in [current_ability_attribute, equipped_ability_attribute] {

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

            let name = ability.attribute_string("Name").ok().flatten().or_else(|| ability.name().ok())?;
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
    player_attribute_names: Option<&[String]>,
) -> AbilityReadiness {

    if player.address == 0 || character.address == 0 || player.address == local_player_address {
        return AbilityReadiness::default();
    }

    let mut readiness = AbilityReadiness { ability: has_ability && alive, parry: alive };
    if !alive {
        return readiness;
    }

    let player_read = apply_cooldown_flags(player, player_attribute_names, &mut readiness);
    let character_names = character.attribute_names().ok();
    let character_read = apply_cooldown_flags(character, character_names.as_deref(), &mut readiness);
    if !player_read && !character_read {
        return AbilityReadiness::default();
    }
    readiness

}

pub(crate) fn draw_labels(frame: &mut RenderFrame, player: &PlayerData, min: Vec2, max: Vec2, settings: &EspSettings) {

    if settings.layout == EspLayout::External2 {

        draw_external2_labels(&mut frame.commands, player, Vec2 { x: (min.x + max.x) * 0.5, y: min.y - 4.0 }, settings);
        return;

    }

    draw_text_labels(frame, player, min, max, settings);

}

fn apply_cooldown_flags(instance: Instance<'_>, names: Option<&[String]>, readiness: &mut AbilityReadiness) -> bool {

    let Some(names) = names else {
        return false;
    };
    let mut normalized = String::new();
    for name in names {

        normalized.clear();
        normalized.extend(name.chars().filter(char::is_ascii_alphanumeric).flat_map(char::to_lowercase));
        let ability_blocker = matches!(
            normalized.as_str(),
            "abilitycooldown"
                | "abilityoncooldown"
                | "inabilitycooldown"
                | "abilitydisabled"
                | "disableability"
                | "abilityblocked"
                | "noability"
        ) || (normalized.contains("ability") && normalized.ends_with("cooldown"));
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
        let value = instance.attribute_bool(name).ok().flatten().unwrap_or(false);
        if (ability_blocker && value) || (ability_ready && !value) {
            readiness.ability = false;
        }
        if (parry_blocker && value) || (parry_ready && !value) {
            readiness.parry = false;
        }

    }
    true

}

mod render;
use render::{draw_external2_labels, draw_text_labels};

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/ability_esp/tests.rs"]
mod reader_tests;
