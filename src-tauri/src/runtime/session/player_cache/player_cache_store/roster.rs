use super::*;
use crate::games::game_runtime::PlayerEnrichment;
use crate::sdk::AttributeValue;
use crate::services::players::{CharacterHealth, PlayerLifeState, read_character_health};
use crate::settings::{
    UniversalNpcMatchMode, UniversalNpcSettings, UniversalNpcSource, UniversalSettings,
};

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
    let local_name = local.name().map_err(string_error)?;
    let local_team_address = process
        .read(addresses.local_player + offsets::player::__team)
        .map_err(string_error)?;
    let local_team = read_team(process, local, local_team_address);
    let local_character = local.model().map_err(string_error)?;
    let local_character = match characters.as_ref() {
        Some(characters) => characters.resolve(local, local_character),
        None => local_character,
    };
    let local_root = match local_character {
        Some(character) => character
            .find_child("HumanoidRootPart")
            .map_err(string_error)?,
        None => None,
    };
    let local_position = match local_root {
        Some(root) => root
            .position()
            .map_err(string_error)?
            .filter(|position| position_is_finite(*position)),
        None => None,
    };
    let mut claimed_names = HashSet::from([local_name.clone()]);
    let mut local_preview = match (local_character, local_root, local_position) {
        (Some(local_character), Some(local_root), Some(local_position)) => {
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
        }
        _ => None,
    };
    let mut updated = Vec::new();
    let mut seen_models = local_character
        .map(|character| HashSet::from([character.address]))
        .unwrap_or_default();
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
        if let Some(character) = character {
            seen_models.insert(character.address);
        }
        let in_lobby = characters.as_ref().map(|_| {
            character.is_some_and(|character| {
                crate::games::universal::__hypershot::flag(character, "LobbyCharacter")
            })
        });
        updated.push(build_player_entry(
            process,
            player,
            name,
            character,
            settings,
            local_position,
            &local_team,
            in_lobby,
        )?);
    }
    if let (Some(local_character), Some(local_position)) = (local_character, local_position) {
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
        scan_custom_npcs(
            process,
            workspace,
            &settings.universal,
            local_character.address,
            settings,
            local_position,
            &local_team,
            &mut seen_models,
            &mut updated,
        );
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
        local_position,
        local_root_address: local_root.map_or(0, |root| root.address),
        local_team: local_team_address,
        players: updated,
    })
}

#[allow(clippy::too_many_arguments)]
fn build_player_entry(
    process: &TargetProcess,
    player: Instance<'_>,
    name: String,
    character: Option<Instance<'_>>,
    settings: &AppSettings,
    local_position: Option<crate::shared::shared_math::Vec3>,
    local_team: &TeamIdentity,
    in_lobby: Option<bool>,
) -> Result<PlayerData, String> {
    let team_address: usize = process
        .read(player.address + offsets::player::__team)
        .map_err(string_error)?;
    let team = read_team(process, player, team_address);
    let user_id = process
        .read::<u64>(player.address + offsets::player::__user_id)
        .ok()
        .filter(|value| *value != 0);
    let display_name = read_string(process, player.address + offsets::player::__display_name)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| name.clone());
    let mut parts = HashMap::new();
    let mut part_addresses = HashMap::new();
    let mut part_rotations = HashMap::new();
    let mut part_sizes = HashMap::new();
    let mut root_velocity = None;
    let mut position = None;
    let mut health = CharacterHealth::default();
    let mut forcefield = false;
    let mut equipped_tool = None;
    let character_address = character.map_or(0, |character| character.address);
    if let Some(character) = character {
        health = read_character_health(process, character);
        forcefield = character.find_class("ForceField").ok().flatten().is_some();
        equipped_tool = settings
            .universal
            .esp
            .weapons
            .then(|| read_equipped_tool(character))
            .flatten();
        if let Some(root) = character
            .find_child("HumanoidRootPart")
            .map_err(string_error)?
            && let Some(root_position) = root.position().map_err(string_error)?
            && position_is_finite(root_position)
        {
            read_avatar_parts(
                character,
                &mut parts,
                &mut part_addresses,
                &mut part_rotations,
                &mut part_sizes,
            )?;
            root_velocity = root.velocity().ok().flatten();
            position = Some(root_position);
        }
    }
    let distance = local_position
        .zip(position)
        .map(|(local, remote)| remote.distance(local))
        .filter(|distance| distance.is_finite())
        .unwrap_or(f32::NAN);

    Ok(PlayerData {
        key: PlayerKey {
            player_address: player.address,
            generation: 0,
        },
        user_id,
        address: character_address,
        character_address,
        display_name,
        name,
        team_name: team.name,
        teammate: team.key.is_some() && team.key == local_team.key,
        bot: false,
        health: health.current.unwrap_or(f32::NAN),
        max_health: health.maximum.unwrap_or(f32::NAN),
        life_state: PlayerLifeState::Unknown,
        control: crate::services::players::PlayerControlState {
            in_lobby,
            ..Default::default()
        },
        forcefield,
        grounded: None,
        visible: None,
        part_visibility: HashMap::new(),
        staff_signal: settings.application.preferences.behavior.staff_detection
            && has_staff_signal(player),
        equipped_ability: None,
        equipped_tool,
        distance,
        parts,
        part_addresses,
        part_rotations,
        part_sizes,
        root_velocity,
        position,
        state_updated_at_ms: 0,
        updated_at_ms: 0,
        sequence: 0,
    })
}

#[allow(clippy::too_many_arguments)]
fn scan_custom_npcs(
    process: &TargetProcess,
    workspace: Instance<'_>,
    settings: &UniversalSettings,
    local_character: usize,
    app_settings: &AppSettings,
    local_position: crate::shared::shared_math::Vec3,
    local_team: &TeamIdentity,
    seen_models: &mut HashSet<usize>,
    players: &mut Vec<PlayerData>,
) {
    for npc in settings.npcs.iter().filter(|npc| npc.enabled) {
        let candidates = npc_candidates(workspace, npc);
        let mut matched = 0usize;
        for character in candidates {
            if character.address == local_character {
                continue;
            }
            if let Some(player) = players
                .iter_mut()
                .find(|player| player.character_address == character.address)
            {
                if npc.ignore_players || player.control.custom_npc_id.is_some() {
                    continue;
                }
                mark_custom_npc(player, npc);
                matched += 1;
            } else {
                if seen_models.contains(&character.address) {
                    continue;
                }
                let Ok(Some(mut player)) = build_bot(
                    process,
                    character,
                    app_settings,
                    local_position,
                    local_team,
                    false,
                ) else {
                    continue;
                };
                mark_custom_npc(&mut player, npc);
                seen_models.insert(character.address);
                players.push(player);
                matched += 1;
            }
            if matched != 0 && !npc.allow_multiple {
                break;
            }
        }
    }
}

fn mark_custom_npc(player: &mut PlayerData, npc: &UniversalNpcSettings) {
    player.teammate = !npc.hostile;
    player.control.custom_npc_id = Some(npc.id.clone());
    player.control.custom_npc_name = Some(npc.name.clone());
    player.control.custom_npc_hostile = npc.hostile;
}

fn npc_candidates<'a>(workspace: Instance<'a>, npc: &UniversalNpcSettings) -> Vec<Instance<'a>> {
    let roots = match npc.match_mode {
        UniversalNpcMatchMode::ExactPath => resolve_npc_path(workspace, &npc.path)
            .into_iter()
            .collect::<Vec<_>>(),
        UniversalNpcMatchMode::Name => find_named_instances(workspace, &npc.path),
    };
    let mut candidates = match npc.source {
        UniversalNpcSource::Model => roots,
        UniversalNpcSource::Directory => roots
            .into_iter()
            .flat_map(|root| root.children().unwrap_or_default())
            .collect(),
    };
    candidates.truncate(512);
    candidates
}

fn resolve_npc_path<'a>(workspace: Instance<'a>, path: &str) -> Option<Instance<'a>> {
    let parts = npc_path_parts(path);
    let mut current = workspace;
    for part in parts {
        current = current.find_child(part).ok()??;
    }

    Some(current)
}

fn npc_path_parts(path: &str) -> Vec<&str> {
    let mut parts = path
        .split(['/', '.'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    while parts.first().is_some_and(|part| {
        part.eq_ignore_ascii_case("game") || part.eq_ignore_ascii_case("datamodel")
    }) {
        parts.remove(0);
    }
    if parts
        .first()
        .is_some_and(|part| part.eq_ignore_ascii_case("workspace"))
    {
        parts.remove(0);
    }
    parts
}

fn find_named_instances<'a>(workspace: Instance<'a>, name: &str) -> Vec<Instance<'a>> {
    let name = name.trim();
    let mut queue = std::collections::VecDeque::from([(workspace, 0usize)]);
    let mut found = Vec::new();
    let mut visited = 0usize;
    while let Some((parent, depth)) = queue.pop_front() {
        if visited >= 4_096 || depth >= 12 {
            continue;
        }
        let Ok(children) = parent.children() else {
            continue;
        };
        for child in children {
            if visited >= 4_096 {
                break;
            }
            visited += 1;
            if child
                .name()
                .is_ok_and(|child_name| child_name.eq_ignore_ascii_case(name))
            {
                found.push(child);
                if found.len() >= 512 {
                    return found;
                }
            }
            queue.push_back((child, depth + 1));
        }
    }

    found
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

    #[test]
    fn npc_paths_accept_game_workspace_dot_and_slash_forms() {
        assert_eq!(
            npc_path_parts("game.Workspace.Enemies/Boss"),
            vec!["Enemies", "Boss"]
        );
        assert_eq!(
            npc_path_parts("DataModel/Workspace/Enemies"),
            vec!["Enemies"]
        );
        assert!(npc_path_parts("Workspace").is_empty());
    }

    #[test]
    fn custom_npc_marks_hostility_and_profile_identity() {
        let npc = UniversalNpcSettings {
            id: "abcdef12-3456-4789-abcd-ef1234567890".to_string(),
            name: "Guards".to_string(),
            hostile: false,
            ..Default::default()
        };
        let mut player = PlayerData::default();

        mark_custom_npc(&mut player, &npc);

        assert!(player.teammate);
        assert!(!player.control.custom_npc_hostile);
        assert_eq!(player.control.custom_npc_name.as_deref(), Some("Guards"));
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
