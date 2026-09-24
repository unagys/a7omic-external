use super::*;

pub(super) fn scan_players(
    process: &TargetProcess,
    addresses: &ResolvedAddresses,
    settings: &AppSettings,
) -> Result<RosterScan, String> {
    let player_service = Instance::new(process, addresses.players);
    let local = Instance::new(process, addresses.local_player);
    let Some(local_character) = local.model().map_err(string_error)? else {
        return Ok(RosterScan {
            local_position: Default::default(),
            local_root_address: 0,
            local_team: 0,
            players: Vec::new(),
        });
    };
    let Some(local_root) = local_character
        .find_child("HumanoidRootPart")
        .map_err(string_error)?
    else {
        return Ok(RosterScan {
            local_position: Default::default(),
            local_root_address: 0,
            local_team: 0,
            players: Vec::new(),
        });
    };
    let local_position = local_root
        .position()
        .map_err(string_error)?
        .unwrap_or_default();
    let local_team = process
        .read(addresses.local_player + offsets::player::team())
        .map_err(string_error)?;
    if settings.esp.ability_esp {
        refresh_ability_icons(Instance::new(process, addresses.data_model));
    }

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
            .read(player.address + offsets::player::team())
            .map_err(string_error)?;
        let root_position = root.position().map_err(string_error)?.unwrap_or_default();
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
        let (health, max_health) = read_health(process, character);
        let equipped_ability = settings
            .esp
            .ability_esp
            .then(|| read_target_ability(player, addresses.local_player))
            .flatten();
        let readiness = settings
            .esp
            .ability_esp
            .then(|| {
                read_target_readiness(
                    player,
                    character,
                    addresses.local_player,
                    equipped_ability.is_some(),
                    health > 0.0,
                )
            })
            .unwrap_or_default();
        updated.push(PlayerData {
            key: PlayerKey {
                player_address: player.address,
                generation: 0,
            },
            user_id: process
                .read::<u64>(player.address + offsets::player::user_id())
                .ok()
                .filter(|value| *value != 0),
            address: character.address,
            character_address: character.address,
            display_name: read_string(process, player.address + offsets::player::display_name())
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| name.clone()),
            name,
            teammate: team != 0 && team == local_team,
            bot: false,
            health,
            max_health,
            forcefield: character.find_class("ForceField").ok().flatten().is_some(),
            grounded: None,
            visible: None,
            part_visibility: HashMap::new(),
            staff_signal: settings.application.preferences.behavior.staff_detection
                && has_staff_signal(player),
            equipped_ability,
            ability_ready: readiness.ability,
            parry_ready: readiness.parry,
            equipped_tool: (settings.esp.ability_esp || settings.universal.esp.weapons)
                .then(|| read_equipped_tool(character))
                .flatten(),
            distance: root_position.distance(local_position),
            parts,
            part_addresses,
            part_rotations,
            part_sizes,
            root_velocity: root.velocity().ok().flatten(),
            position: Some(root_position),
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
            let root_position = root.position().map_err(string_error)?.unwrap_or_default();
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
            let (health, max_health) = read_health(process, character);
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
                teammate: false,
                bot: true,
                health,
                max_health,
                forcefield: character.find_class("ForceField").ok().flatten().is_some(),
                grounded: None,
                visible: None,
                part_visibility: HashMap::new(),
                staff_signal: false,
                equipped_ability: None,
                ability_ready: false,
                parry_ready: false,
                equipped_tool: (settings.esp.ability_esp || settings.universal.esp.weapons)
                    .then(|| read_equipped_tool(character))
                    .flatten(),
                distance: root_position.distance(local_position),
                parts,
                part_addresses,
                part_rotations,
                part_sizes,
                root_velocity: root.velocity().ok().flatten(),
                position: Some(root_position),
                updated_at_ms: 0,
                sequence: 0,
            });
        }
    }
    Ok(RosterScan {
        local_position,
        local_root_address: local_root.address,
        local_team,
        players: updated,
    })
}

fn read_avatar_parts(
    character: Instance<'_>,
    parts: &mut HashMap<String, crate::shared::math::Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, crate::shared::math::Mat3>,
    sizes: &mut HashMap<String, crate::shared::math::Vec3>,
) -> Result<(), String> {
    for name in __part_names {
        if let Some(part) = character.find_child(name).map_err(string_error)? {
            add_avatar_part(
                part,
                (*name).to_string(),
                parts,
                addresses,
                rotations,
                sizes,
            )?;
        }
    }
    let body_parts = addresses.values().copied().collect::<HashSet<_>>();
    let mut seen = body_parts.clone();
    for (part, _) in character
        .descendants(usize::MAX, u16::MAX)
        .map_err(string_error)?
    {
        if !seen.insert(part.address) {
            continue;
        }
        let class = part.class().map_err(string_error)?;
        let rendered = class == "MeshPart"
            || (class == "Part"
                && part
                    .find_class("SpecialMesh")
                    .map_err(string_error)?
                    .is_some());
        if !rendered {
            continue;
        }
        if !is_avatar_mesh(character, part, &body_parts)? {
            continue;
        }
        let name = part.name().map_err(string_error)?;
        if name == "HumanoidRootPart" {
            continue;
        }
        add_avatar_part(
            part,
            format!("@mesh_{:x}_{name}", part.address),
            parts,
            addresses,
            rotations,
            sizes,
        )?;
    }
    Ok(())
}

fn is_avatar_mesh(
    character: Instance<'_>,
    part: Instance<'_>,
    body_parts: &HashSet<usize>,
) -> Result<bool, String> {
    let mut current = part.parent().map_err(string_error)?;
    let mut accessory = false;
    let mut nested_model = false;
    let mut seen = HashSet::new();
    while let Some(parent) = current {
        if !seen.insert(parent.address) {
            return Ok(false);
        }
        if parent.address == character.address {
            return Ok(accessory || !nested_model);
        }
        if body_parts.contains(&parent.address) {
            return Ok(true);
        }
        match parent.class().map_err(string_error)?.as_str() {
            "Tool" => return Ok(false),
            "Accessory" | "Accoutrement" => accessory = true,
            "Model" => nested_model = true,
            _ => {}
        }
        current = parent.parent().map_err(string_error)?;
    }
    Ok(false)
}

fn add_avatar_part(
    part: Instance<'_>,
    name: String,
    parts: &mut HashMap<String, crate::shared::math::Vec3>,
    addresses: &mut HashMap<String, usize>,
    rotations: &mut HashMap<String, crate::shared::math::Mat3>,
    sizes: &mut HashMap<String, crate::shared::math::Vec3>,
) -> Result<(), String> {
    addresses.insert(name.clone(), part.address);
    if let Some(size) = part.size().map_err(string_error)? {
        sizes.insert(name.clone(), size);
    }
    if let Some(rotation) = part.rotation().map_err(string_error)? {
        rotations.insert(name.clone(), rotation);
    }
    if let Some(position) = part.position().map_err(string_error)? {
        parts.insert(name, position);
    }
    Ok(())
}

pub(super) fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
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

fn read_health(process: &TargetProcess, character: Instance<'_>) -> (f32, f32) {
    let Some(humanoid) = character.find_class("Humanoid").ok().flatten() else {
        return (100.0, 100.0);
    };
    let health = process
        .read::<f32>(humanoid.address + offsets::humanoid::health())
        .ok()
        .filter(|value| value.is_finite())
        .unwrap_or(100.0);
    let max_health = process
        .read::<f32>(humanoid.address + offsets::humanoid::max_health())
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(100.0);
    (health, max_health)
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
