use super::*;
use crate::games::game_runtime::PlayerEnrichment;
use crate::sdk::AttributeValue;
use crate::services::players::{CharacterHealth, PlayerLifeState, read_character_health};

#[derive(Clone, Debug, Eq, PartialEq)]
enum TeamKey {
    Native(usize),
    Bool(bool),
    Number(u64),
    Text(String),
}

#[derive(Clone, Debug, Default)]
struct TeamIdentity {
    key: Option<TeamKey>,
    name: Option<String>,
}

pub(super) fn scan_players(
    process: &TargetProcess,
    addresses: &ResolvedAddresses,
    settings: &AppSettings,
    profile: Option<crate::state::GameProfile>,
    enrichment: Option<PlayerEnrichment>,
) -> Result<RosterScan, String> {
    let sampled_at_ms = unix_ms();
    let characters = if profile.is_some_and(|profile| profile.uses_hypershot_adapter()) {
        crate::games::universal::__hypershot::Characters::read(
            process,
            addresses.data_model,
            addresses.workspace,
        )?
    } else {
        None
    };
    let player_service = Instance::new(process, addresses.players);
    let local = Instance::new(process, addresses.local_player);
    let local_user_id = process
        .read::<u64>(local.address + offsets::player::__user_id)
        .ok()
        .filter(|value| *value != 0);
    let local_character = local.model().map_err(string_error)?;
    let local_character = match characters.as_ref() {
        Some(characters) => characters.resolve(local, local_character),
        None => local_character,
    };
    let Some(local_character) = local_character else {
        return Ok(empty_roster_scan(local_user_id));
    };
    let Some(local_root) = local_character
        .find_child("HumanoidRootPart")
        .map_err(string_error)?
    else {
        return Ok(empty_roster_scan(local_user_id));
    };
    let Some(local_position) = local_root.position().map_err(string_error)? else {
        return Ok(empty_roster_scan(local_user_id));
    };
    if !position_is_finite(local_position) {
        return Ok(empty_roster_scan(local_user_id));
    }
    let local_name = local.name().map_err(string_error)?;
    let mut claimed_names = HashSet::from([local_name.clone()]);
    let local_team_address = process
        .read(addresses.local_player + offsets::player::__team)
        .map_err(string_error)?;
    let local_team = read_team(process, local, local_team_address);
    let mut local_preview = {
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
            user_id: local_user_id,
            address: local_character.address,
            character_address: local_character.address,
            display_name: read_string(process, local.address + offsets::player::__display_name)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| local_name.clone()),
            name: local_name,
            team_name: local_team.name.clone(),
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
    };
    let mut updated = Vec::new();
    let mut seen_models = HashSet::from([local_character.address]);
    for player in player_service.children().map_err(string_error)? {
        if player.address == addresses.local_player {
            continue;
        }
        let name = player.name().map_err(string_error)?;
        claimed_names.insert(name.clone());
        let character = player.model().map_err(string_error)?;
        let character = match characters.as_ref() {
            Some(characters) => characters.resolve(player, character),
            None => character,
        };
        let Some(character) = character else {
            continue;
        };
        seen_models.insert(character.address);
        let Some(root) = character
            .find_child("HumanoidRootPart")
            .map_err(string_error)?
        else {
            continue;
        };
        let team_address: usize = process
            .read(player.address + offsets::player::__team)
            .map_err(string_error)?;
        let team = read_team(process, player, team_address);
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
            team_name: team.name,
            teammate: team.key.is_some() && team.key == local_team.key,
            bot: false,
            health: health.current.unwrap_or(100.0),
            max_health: health.maximum.unwrap_or(100.0),
            life_state: PlayerLifeState::Unknown,
            control: crate::services::players::PlayerControlState {
                in_lobby: characters.as_ref().map(|_| {
                    crate::games::universal::__hypershot::flag(character, "LobbyCharacter")
                }),
                ..Default::default()
            },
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
    if let Some(characters) = characters.as_ref() {
        for character in characters.unclaimed(&seen_models, &claimed_names) {
            if let Some(bot) = build_bot(
                process,
                character,
                settings,
                local_position,
                &local_team,
                true,
            )? {
                seen_models.insert(character.address);
                updated.push(bot);
            }
        }
    }
    let workspace = Instance::new(process, addresses.workspace);
    if let Some(alive) = workspace.find_child("Alive").map_err(string_error)? {
        for character in alive.children().map_err(string_error)? {
            if character.address == local_character.address
                || seen_models.contains(&character.address)
            {
                continue;
            }
            if let Some(bot) = build_bot(
                process,
                character,
                settings,
                local_position,
                &local_team,
                characters.is_some(),
            )? {
                seen_models.insert(character.address);
                updated.push(bot);
            }
        }
    }
    if let Some(enrichment) = enrichment {
        enrichment(process, addresses, settings, &mut updated)?;
        if let Some(local) = local_preview.as_mut() {
            enrichment(process, addresses, settings, std::slice::from_mut(local))?;
        }
    }
    if let Some(local) = local_preview.as_mut() {
        apply_custom_team(local, &settings.universal);
    }
    for player in &mut updated {
        apply_custom_team(player, &settings.universal);
    }
    Ok(RosterScan {
        sampled_at_ms,
        local_user_id,
        local_preview,
        local_position: Some(local_position),
        local_root_address: local_root.address,
        local_team: local_team_address,
        players: updated,
    })
}

fn apply_custom_team(player: &mut PlayerData, settings: &crate::settings::UniversalSettings) {
    let Some(team) = settings.custom_team_for(player.user_id, &player.name, player.bot) else {
        player.control.custom_team_id = None;
        player.control.custom_team_name = None;
        player.control.custom_ally = false;
        return;
    };
    player.control.custom_team_id = Some(team.id.clone());
    player.control.custom_team_name = Some(team.name.clone());
    player.control.custom_ally = team.allied;
}

fn empty_roster_scan(local_user_id: Option<u64>) -> RosterScan {
    RosterScan {
        sampled_at_ms: unix_ms(),
        local_user_id,
        local_preview: None,
        local_position: None,
        local_root_address: 0,
        local_team: 0,
        players: Vec::new(),
    }
}

fn build_bot(
    process: &TargetProcess,
    character: Instance<'_>,
    settings: &AppSettings,
    local_position: crate::shared::shared_math::Vec3,
    local_team: &TeamIdentity,
    profile_actor: bool,
) -> Result<Option<PlayerData>, String> {
    let Some(root) = character
        .find_child("HumanoidRootPart")
        .map_err(string_error)?
    else {
        return Ok(None);
    };
    let Some(root_position) = root.position().map_err(string_error)? else {
        return Ok(None);
    };
    if !position_is_finite(root_position) {
        return Ok(None);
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
    let team = read_team(process, character, 0);
    let teammate = !profile_actor && bot_is_teammate(local_team, &team);
    Ok(Some(PlayerData {
        key: PlayerKey {
            player_address: character.address,
            generation: 0,
        },
        user_id: None,
        address: character.address,
        character_address: character.address,
        display_name: name.clone(),
        name,
        team_name: team.name,
        teammate,
        bot: true,
        health: health.current.unwrap_or(100.0),
        max_health: health.maximum.unwrap_or(100.0),
        life_state: PlayerLifeState::Unknown,
        control: crate::services::players::PlayerControlState {
            profile_actor,
            ..Default::default()
        },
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
    }))
}

fn bot_is_teammate(local: &TeamIdentity, bot: &TeamIdentity) -> bool {
    match (&local.key, &bot.key) {
        (Some(local), Some(bot)) => local == bot,
        (Some(_), None) => true,
        (None, _) => false,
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

    #[test]
    fn custom_team_keys_match_only_the_same_live_value() {
        let lobby = TeamKey::Number((-1.0_f64).to_bits());
        let red = TeamKey::Number(0.0_f64.to_bits());
        let blue = TeamKey::Number(1.0_f64.to_bits());

        assert_eq!(lobby, TeamKey::Number((-1.0_f64).to_bits()));
        assert_ne!(red, blue);
        assert_ne!(TeamKey::Text("1".to_string()), blue);
        assert_eq!(team_number_name(-1.0), "-1");
        assert!(!valid_team_number(-1.0));
        assert!(!valid_team_number(f64::NAN));
        assert!(!valid_team_number(0.25));
    }

    #[test]
    fn bots_with_unknown_teams_fail_closed_only_in_team_modes() {
        let free_for_all = TeamIdentity::default();
        let red = TeamIdentity {
            key: Some(TeamKey::Number(0.0_f64.to_bits())),
            name: Some("0".to_string()),
        };
        let blue = TeamIdentity {
            key: Some(TeamKey::Number(1.0_f64.to_bits())),
            name: Some("1".to_string()),
        };

        assert!(!bot_is_teammate(&free_for_all, &TeamIdentity::default()));
        assert!(bot_is_teammate(&red, &TeamIdentity::default()));
        assert!(bot_is_teammate(&red, &red));
        assert!(!bot_is_teammate(&red, &blue));
    }

    #[test]
    fn custom_team_members_set_runtime_alliance_without_replacing_native_team_data() {
        let mut settings = crate::settings::UniversalSettings::default();
        settings
            .custom_teams
            .push(crate::settings::UniversalCustomTeamSettings {
                id: "abcdef12-3456-4789-abcd-ef1234567890".to_string(),
                name: "allies".to_string(),
                allied: true,
                members: vec![crate::settings::UniversalCustomTeamMemberSettings {
                    user_id: Some(245),
                    name: "Nova".to_string(),
                    bot: false,
                }],
            });
        let mut player = PlayerData {
            user_id: Some(245),
            name: "renamed".to_string(),
            team_name: Some("Red".to_string()),
            teammate: false,
            ..Default::default()
        };

        apply_custom_team(&mut player, &settings);

        assert_eq!(player.team_name.as_deref(), Some("Red"));
        assert_eq!(
            player.control.custom_team_id.as_deref(),
            Some("abcdef12-3456-4789-abcd-ef1234567890")
        );
        assert_eq!(player.control.custom_team_name.as_deref(), Some("allies"));
        assert!(player.control.custom_ally);
        assert!(player.filtered_teammate());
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

fn read_team(process: &TargetProcess, player: Instance<'_>, team_address: usize) -> TeamIdentity {
    if team_address != 0 {
        return TeamIdentity {
            key: Some(TeamKey::Native(team_address)),
            name: read_team_name(process, team_address),
        };
    }
    for _ in 0..3 {
        let Ok(Some(value)) = player.typed_attribute("Team") else {
            continue;
        };
        match value {
            AttributeValue::Number(value) if valid_team_number(value) => {
                return TeamIdentity {
                    key: Some(TeamKey::Number(value.to_bits())),
                    name: Some(team_number_name(value)),
                };
            }
            AttributeValue::String(value) if !value.trim().is_empty() => {
                let value = value.trim().to_string();
                return TeamIdentity {
                    key: Some(TeamKey::Text(value.clone())),
                    name: Some(value),
                };
            }
            AttributeValue::Bool(value) => {
                return TeamIdentity {
                    key: Some(TeamKey::Bool(value)),
                    name: Some(value.to_string()),
                };
            }
            _ => return TeamIdentity::default(),
        }
    }
    TeamIdentity::default()
}

fn team_number_name(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

fn valid_team_number(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.0 && (0.0..=1_000_000.0).contains(&value)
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
