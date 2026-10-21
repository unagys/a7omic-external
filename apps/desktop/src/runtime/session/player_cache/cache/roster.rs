use super::*;

mod avatar;
pub(super) use avatar::AvatarCache;
use avatar::read_avatar_parts;
#[cfg(test)]
use avatar::add_avatar_part;

pub(super) fn scan_players(
    process: &TargetProcess,
    addresses: &ResolvedAddresses,
    options: RosterScanOptions,
    avatar_cache: &mut AvatarCache,
) -> Result<RosterScan, String> {

    avatar_cache.set_scope(addresses.data_model, addresses.workspace, addresses.players);
    let sample_time = SampleTime::capture()?;
    let player_service = Instance::new(process, addresses.players);
    let local = Instance::new(process, addresses.local_player);
    let local_character = local.model().map_err(string_error)?;
    let local_root = match local_character {

        Some(character) => character.find_child("HumanoidRootPart").map_err(string_error)?,
        None => None,

    };
    let local_position = match local_root {

        Some(root) => root.position().map_err(string_error)?,
        None => None,

    };
    let local_character_address = local_character.map_or(0, |character| character.address);
    let local_root_address = local_root.map_or(0, |root| root.address);
    let local_team = process.read(addresses.local_player + offsets::player::team()).map_err(string_error)?;
    if options.ability_esp {
        refresh_ability_icons(Instance::new(process, addresses.data_model));
    }

    let mut updated = Vec::new();
    let mut player_names = Some(Vec::new());
    let mut seen_models = HashSet::new();
    let now = std::time::Instant::now();
    for player in player_service.children().map_err(string_error)? {

        let player_name = player.name();
        match &player_name {

            Ok(name) if !name.is_empty() => {
                if let Some(names) = &mut player_names {
                    names.push(name.clone());
                }
            }
            Err(_) => player_names = None,
            _ => {}

        }
        if player.address == addresses.local_player {
            continue;
        }
        let Some(character) = player.model().map_err(string_error)? else {
            continue;
        };
        seen_models.insert(character.address);
        let character_children = avatar_cache.direct_children(process, character, now)?;
        let mut child_names = vec![None; character_children.len()];
        let Some(root) = find_child(&character_children, &mut child_names, "HumanoidRootPart")? else {
            continue;
        };
        let team: usize = process.read(player.address + offsets::player::team()).map_err(string_error)?;
        let root_position = root.position().map_err(string_error)?;
        let mut parts = HashMap::new();
        let mut part_addresses = HashMap::new();
        let mut part_rotations = HashMap::new();
        let mut part_sizes = HashMap::new();
        read_avatar_parts(
            process,
            character,
            &character_children,
            &mut child_names,
            root_position,
            &mut parts,
            &mut part_addresses,
            &mut part_rotations,
            &mut part_sizes,
            avatar_cache,
            now,
        )?;
        let name = player_name.map_err(string_error)?;
        let mut child_classes = vec![None; character_children.len()];
        let (health, max_health) = read_health(process, &character_children, &mut child_classes);
        let equipped_ability =
            options.ability_esp.then(|| read_target_ability(player, addresses.local_player)).flatten();
        let player_attribute_names = ((options.ability_esp && health > 0.0) || options.staff_detection)
            .then(|| player.attribute_names().ok())
            .flatten();
        let readiness = options
            .ability_esp
            .then(|| {
                read_target_readiness(
                    player,
                    character,
                    addresses.local_player,
                    equipped_ability.is_some(),
                    health > 0.0,
                    player_attribute_names.as_deref(),
                )
            })
            .unwrap_or_default();
        updated.push(PlayerData {
            key: PlayerKey { player_address: player.address, generation: 0 },
            user_id: process.read::<u64>(player.address + offsets::player::user_id()).ok().filter(|value| *value != 0),
            address: character.address,
            character_address: character.address,
            parts_generation: 0,

            display_name: read_string(process, player.address + offsets::player::display_name())
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| name.clone()),
            name,

            teammate: team != 0 && team == local_team,
            bot: false,

            health,
            max_health,
            forcefield: find_class(&character_children, &mut child_classes, "ForceField").is_some(),
            grounded: None,
            visible: None,
            part_visibility: HashMap::new(),
            staff_signal: options.staff_detection && has_staff_signal(player, player_attribute_names.as_deref()),

            equipped_ability,
            ability_ready: readiness.ability,
            parry_ready: readiness.parry,
            equipped_tool: (options.ability_esp || options.weapons)
                .then(|| read_equipped_tool(&character_children, &mut child_classes))
                .flatten(),

            distance: root_position
                .zip(local_position)
                .map(|(root, local)| root.distance(local))
                .filter(|distance| distance.is_finite()),
            parts,
            part_addresses,
            part_rotations,
            part_sizes,
            root_velocity: root.velocity().ok().flatten(),
            position: root_position,

            updated_at_ms: 0,
            sample_time: None,
            sequence: 0,
        });

    }

    // an unknown local character cannot be excluded from Alive by address.
    let alive = if local_character.is_some() {
        Instance::new(process, addresses.workspace).find_child("Alive").map_err(string_error)?
    } else {
        None
    };
    if let Some(alive) = alive {
        for character in alive.children().map_err(string_error)? {

            if character.address == local_character_address || seen_models.contains(&character.address) {
                continue;
            }
            seen_models.insert(character.address);
            let character_children = avatar_cache.direct_children(process, character, now)?;
            let mut child_names = vec![None; character_children.len()];
            let Some(root) = find_child(&character_children, &mut child_names, "HumanoidRootPart")? else {
                continue;
            };
            let root_position = root.position().map_err(string_error)?;
            let mut parts = HashMap::new();
            let mut part_addresses = HashMap::new();
            let mut part_rotations = HashMap::new();
            let mut part_sizes = HashMap::new();
            read_avatar_parts(
                process,
                character,
                &character_children,
                &mut child_names,
                root_position,
                &mut parts,
                &mut part_addresses,
                &mut part_rotations,
                &mut part_sizes,
                avatar_cache,
                now,
            )?;
            let name = character.name().map_err(string_error)?;
            let mut child_classes = vec![None; character_children.len()];
            let (health, max_health) = read_health(process, &character_children, &mut child_classes);
            updated.push(PlayerData {
                key: PlayerKey { player_address: character.address, generation: 0 },
                user_id: None,
                address: character.address,
                character_address: character.address,
                parts_generation: 0,

                display_name: name.clone(),
                name,

                teammate: false,
                bot: true,

                health,
                max_health,
                forcefield: find_class(&character_children, &mut child_classes, "ForceField").is_some(),
                grounded: None,
                visible: None,
                part_visibility: HashMap::new(),
                staff_signal: false,

                equipped_ability: None,
                ability_ready: false,
                parry_ready: false,
                equipped_tool: (options.ability_esp || options.weapons)
                    .then(|| read_equipped_tool(&character_children, &mut child_classes))
                    .flatten(),

                distance: root_position
                    .zip(local_position)
                    .map(|(root, local)| root.distance(local))
                    .filter(|distance| distance.is_finite()),
                parts,
                part_addresses,
                part_rotations,
                part_sizes,
                root_velocity: root.velocity().ok().flatten(),
                position: root_position,

                updated_at_ms: 0,
                sample_time: None,
                sequence: 0,
            });

        }
    }
    avatar_cache.retain(&seen_models);
    Ok(RosterScan {
        sample_time,
        player_names,
        local_head: None,
        head_error: None,
        local_position,
        local_root_address,
        local_character_address,
        local_team,
        players: updated,
    })

}

#[cfg(test)]
#[path = "../../../../../tests/unit/runtime/session/player_cache/roster.rs"]
mod roster_tests;

fn find_child<'a>(
    children: &[Instance<'a>],
    names: &mut [Option<String>],
    name: &str,
) -> Result<Option<Instance<'a>>, String> {

    for (index, child) in children.iter().enumerate() {

        if names[index].is_none() {
            names[index] = Some(child.name().map_err(string_error)?);
        }
        if names[index].as_deref() == Some(name) {
            return Ok(Some(*child));
        }

    }
    Ok(None)

}

fn find_class<'a>(children: &[Instance<'a>], classes: &mut [Option<String>], class: &str) -> Option<Instance<'a>> {

    for (index, child) in children.iter().enumerate() {

        if classes[index].is_none() {
            classes[index] = match child.class() {

                Ok(found) if !found.is_empty() => Some(found),
                Ok(_) => None,
                Err(_) => return None,

            };
        }
        if classes[index].as_deref() == Some(class) {
            return Some(*child);
        }

    }
    None

}

fn read_equipped_tool(children: &[Instance<'_>], classes: &mut [Option<String>]) -> Option<String> {

    for (index, child) in children.iter().enumerate() {

        if classes[index].is_none() {
            classes[index] = child.class().ok().filter(|class| !class.is_empty());
        }
        if classes[index].as_deref() == Some("Tool") {
            return child.name().ok().filter(|name| !name.trim().is_empty());
        }

    }
    None

}

fn read_health(process: &TargetProcess, children: &[Instance<'_>], classes: &mut [Option<String>]) -> (f32, f32) {

    let Some(humanoid) = find_class(children, classes, "Humanoid") else {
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

fn has_staff_signal(player: Instance<'_>, names: Option<&[String]>) -> bool {

    let Some(names) = names else {
        return false;
    };
    names.iter().any(|name| {

        let mut normalized = [0_u8; 11];
        let mut length = 0;
        for byte in name.bytes() {

            if !byte.is_ascii_alphanumeric() {
                continue;
            }
            if length == normalized.len() {
                return false;
            }
            normalized[length] = byte.to_ascii_lowercase();
            length += 1;

        }
        let normalized = &normalized[..length];
        let staff = [
            "staff",
            "isstaff",
            "admin",
            "isadmin",
            "moderator",
            "ismoderator",
            "developer",
            "isdeveloper",
        ]
        .iter()
        .any(|signal| normalized == signal.as_bytes());

        staff && player.attribute_bool(name).ok().flatten().unwrap_or(false)

    })

}
