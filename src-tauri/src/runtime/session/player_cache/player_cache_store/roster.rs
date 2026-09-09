use super::*;
use crate::games::game_runtime::PlayerEnrichment;
use crate::services::players::{CharacterHealth, PlayerLifeState, read_character_health};

pub(super) fn scan_players(
    process: &TargetProcess,
    addresses: &ResolvedAddresses,
    settings: &AppSettings,
    enrichment: Option<PlayerEnrichment>,
) -> Result<RosterScan, String> {
    let sampled_at_ms = unix_ms();
    let player_service = Instance::new(process, addresses.players);
    let local = Instance::new(process, addresses.local_player);
    let Some(local_character) = local.model().map_err(string_error)? else {
        return Ok(empty_roster_scan());
    };
    let Some(local_root) = local_character
        .find_child("HumanoidRootPart")
        .map_err(string_error)?
    else {
        return Ok(empty_roster_scan());
    };
    let Some(local_position) = local_root.position().map_err(string_error)? else {
        return Ok(empty_roster_scan());
    };
    if !position_is_finite(local_position) {
        return Ok(empty_roster_scan());
    }
    let local_team = process
        .read(addresses.local_player + offsets::player::__team)
        .map_err(string_error)?;
    let mut local_preview = if crate::shared::esp_preview_scene::requested()
        || enrichment.is_some()
        || settings.violence_district.combat.auto_parry
        || settings.violence_district.world.auto_generator
    {
        let local_name = local.name().map_err(string_error)?;
        let mut local_parts = HashMap::new();
        let mut local_part_addresses = HashMap::new();
        let mut local_part_rotations = HashMap::new();
        let mut local_part_sizes = HashMap::new();
        read_avatar_parts(
            local_character,
            &mut local_parts,
            &mut local_part_addresses,
            &mut local_part_rotations,
            &mut local_part_sizes,
        )?;
        let local_health: CharacterHealth = read_character_health(process, local_character);

        Some(PlayerData {
            key: PlayerKey {
                player_address: local.address,
                generation: 0,
            },
            user_id: process
                .read::<u64>(local.address + offsets::player::__user_id)
                .ok()
                .filter(|value| *value != 0),
            address: local_character.address,
            character_address: local_character.address,
            display_name: read_string(process, local.address + offsets::player::__display_name)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| local_name.clone()),
            name: local_name,
            team_name: read_team_name(process, local_team),
            teammate: false,
            bot: false,
            health: local_health.current.unwrap_or(f32::NAN),
            max_health: local_health.maximum.unwrap_or(f32::NAN),
            life_state: PlayerLifeState::Unknown,
            control: Default::default(),
            forcefield: local_character
                .find_class("ForceField")
                .ok()
                .flatten()
                .is_some(),
            grounded: None,
            visible: None,
            part_visibility: HashMap::new(),
            staff_signal: false,
            equipped_ability: None,
            equipped_tool: read_equipped_tool(local_character),
            distance: 0.0,
            parts: local_parts,
            part_addresses: local_part_addresses,
            part_rotations: local_part_rotations,
            part_sizes: local_part_sizes,
            root_velocity: local_root.velocity().ok().flatten(),
            position: Some(local_position),
            state_updated_at_ms: 0,
            updated_at_ms: 0,
            sequence: 0,
        })
    } else {
        None
    };
    let mut updated = Vec::new();
    let mut seen_models = HashSet::new();
    for player in player_service.children().map_err(string_error)? {
        if player.address == addresses.local_player {
            continue;
        }
        let Some(character) = player.model().map_err(string_error)? else {
            continue;
        };
        seen_models.insert(character.address);
        let Some(root) = character
            .find_child("HumanoidRootPart")
            .map_err(string_error)?
        else {
            continue;
        };
        let team: usize = process
            .read(player.address + offsets::player::__team)
            .map_err(string_error)?;
        let Some(root_position) = root.position().map_err(string_error)? else {
            continue;
        };
        if !position_is_finite(root_position) {
            continue;
        }
        let mut parts = HashMap::new();
        let mut part_addresses = HashMap::new();
        let mut part_rotations = HashMap::new();
        let mut part_sizes = HashMap::new();
        read_avatar_parts(
            character,
            &mut parts,
            &mut part_addresses,
            &mut part_rotations,
            &mut part_sizes,
        )?;
        let name = player.name().map_err(string_error)?;
        let health: CharacterHealth = read_character_health(process, character);
        updated.push(PlayerData {
            key: PlayerKey {
                player_address: player.address,
                generation: 0,
            },
            user_id: process
                .read::<u64>(player.address + offsets::player::__user_id)
                .ok()
                .filter(|value| *value != 0),
            address: character.address,
            character_address: character.address,
            display_name: read_string(process, player.address + offsets::player::__display_name)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| name.clone()),
            name,
            team_name: read_team_name(process, team),
            teammate: team != 0 && team == local_team,
            bot: false,
            health: health.current.unwrap_or(100.0),
            max_health: health.maximum.unwrap_or(100.0),
            life_state: PlayerLifeState::Unknown,
            control: Default::default(),
            forcefield: character.find_class("ForceField").ok().flatten().is_some(),
            grounded: None,
            visible: None,
            part_visibility: HashMap::new(),
            staff_signal: settings.application.preferences.behavior.staff_detection
                && has_staff_signal(player),
            equipped_ability: None,
            equipped_tool: settings
                .universal
                .esp
                .weapons
                .then(|| read_equipped_tool(character))
                .flatten(),
            distance: root_position.distance(local_position),
            parts,
            part_addresses,
            part_rotations,
            part_sizes,
            root_velocity: root.velocity().ok().flatten(),
            position: Some(root_position),
            state_updated_at_ms: 0,
            updated_at_ms: 0,
            sequence: 0,
        });
    }
    let workspace = Instance::new(process, addresses.workspace);
    if let Some(alive) = workspace.find_child("Alive").map_err(string_error)? {
        for character in alive.children().map_err(string_error)? {
            if character.address == local_character.address
                || seen_models.contains(&character.address)
            {
                continue;
            }
            let Some(root) = character
                .find_child("HumanoidRootPart")
                .map_err(string_error)?
            else {
                continue;
            };
            let Some(root_position) = root.position().map_err(string_error)? else {
                continue;
            };
            if !position_is_finite(root_position) {
                continue;
            }
            let mut parts = HashMap::new();
            let mut part_addresses = HashMap::new();
            let mut part_rotations = HashMap::new();
            let mut part_sizes = HashMap::new();
            read_avatar_parts(
                character,
                &mut parts,
                &mut part_addresses,
                &mut part_rotations,
                &mut part_sizes,
            )?;
            let name = character.name().map_err(string_error)?;
            let health: CharacterHealth = read_character_health(process, character);
            updated.push(PlayerData {
                key: PlayerKey {
                    player_address: character.address,
                    generation: 0,
                },
                user_id: None,
                address: character.address,
                character_address: character.address,
                display_name: name.clone(),
                name,
                team_name: None,
                teammate: false,
                bot: true,
                health: health.current.unwrap_or(100.0),
                max_health: health.maximum.unwrap_or(100.0),
                life_state: PlayerLifeState::Unknown,
                control: Default::default(),
                forcefield: character.find_class("ForceField").ok().flatten().is_some(),
                grounded: None,
                visible: None,
                part_visibility: HashMap::new(),
                staff_signal: false,
                equipped_ability: None,
                equipped_tool: settings
                    .universal
                    .esp
                    .weapons
                    .then(|| read_equipped_tool(character))
                    .flatten(),
                distance: root_position.distance(local_position),
                parts,
                part_addresses,
                part_rotations,
                part_sizes,
                root_velocity: root.velocity().ok().flatten(),
                position: Some(root_position),
                state_updated_at_ms: 0,
                updated_at_ms: 0,
                sequence: 0,
            });
        }
    }
    if let Some(enrichment) = enrichment {
        enrichment(process, addresses, settings, &mut updated)?;
        if let Some(local) = local_preview.as_mut() {
            enrichment(process, addresses, settings, std::slice::from_mut(local))?;
        }
    }
    Ok(RosterScan {
        sampled_at_ms,
        local_preview,
        local_position: Some(local_position),
        local_root_address: local_root.address,
        local_team,
        players: updated,
    })
}

fn empty_roster_scan() -> RosterScan {
    RosterScan {
        sampled_at_ms: unix_ms(),
        local_preview: None,
        local_position: None,
        local_root_address: 0,
        local_team: 0,
        players: Vec::new(),
    }
}

fn position_is_finite(position: crate::shared::shared_math::Vec3) -> bool {
    [position.x, position.y, position.z]
        .into_iter()
        .all(f32::is_finite)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_nonfinite_roster_positions() {
        assert!(position_is_finite(crate::shared::shared_math::Vec3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        }));
        assert!(!position_is_finite(crate::shared::shared_math::Vec3 {
            x: f32::NAN,
            y: 2.0,
            z: 3.0,
        }));
        assert!(!position_is_finite(crate::shared::shared_math::Vec3 {
            x: 1.0,
            y: f32::INFINITY,
            z: 3.0,
        }));
    }
}

fn read_equipped_tool(character: Instance<'_>) -> Option<String> {
    character
        .children()
        .ok()?
        .into_iter()
        .find(|child| child.class().ok().as_deref() == Some("Tool"))
        .and_then(|tool| tool.name().ok())
        .filter(|name| !name.trim().is_empty())
}

fn read_team_name(process: &TargetProcess, team_address: usize) -> Option<String> {
    if team_address == 0 {
        return None;
    }

    Instance::new(process, team_address)
        .name()
        .ok()
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

fn has_staff_signal(player: Instance<'_>) -> bool {
    let Ok(names) = player.attribute_names() else {
        return false;
    };
    names.into_iter().any(|name| {
        let normalized = name
            .chars()
            .filter(|character| character.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>();
        matches!(
            normalized.as_str(),
            "staff"
                | "isstaff"
                | "admin"
                | "isadmin"
                | "moderator"
                | "ismoderator"
                | "developer"
                | "isdeveloper"
        ) && player.attribute_bool(&name).ok().flatten().unwrap_or(false)
    })
}
