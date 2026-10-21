use super::*;
use crate::process::{ProcessIo, read_value};

pub(super) fn scan_motion(process: &dyn ProcessIo, request: MotionScanRequest) -> Result<MotionScan, String> {

    let sample_time = SampleTime::capture()?;
    let local_position = read_local_position(process, &request);

    let mut samples = Vec::with_capacity(request.players.players.len());
    for player in request.players.players.iter() {

        let full = request.selection.full
            || request.selection.full_target == Some((player.key, player.character_address))
            || request.selection.full_marked.contains(&(player.key, player.character_address));
        let locked_names = request.selection.locked.and_then(|(key, names)| (key == player.key).then_some(names));
        let part_capacity = if full {
            player.part_addresses.len()
        } else {

            let locked_count = locked_names.map_or(0, |names| names.len());
            (2 + locked_count).min(player.part_addresses.len())

        };
        let owns_character = || {
            player.bot
                || player
                    .key
                    .player_address
                    .checked_add(offsets::player::model_instance())
                    .and_then(|address| read_value::<usize>(process, address).ok())
                    == Some(player.character_address)
        };
        let character_is_current = owns_character();
        let mut parts = HashMap::with_capacity(part_capacity);
        let mut root_velocity = None;
        for (name, address) in motion_parts(&player.part_addresses, full, locked_names) {

            let core = name == "Head" || name == "HumanoidRootPart";
            let part = parts.entry(name.clone()).or_insert_with(PlayerPartMotion::default);
            if !character_is_current {
                continue;
            }
            let owns_part = || {
                !core
                    || address
                        .checked_add(offsets::instance::parent())
                        .and_then(|address| read_value::<usize>(process, address).ok())
                        == Some(player.character_address)
            };
            if !owns_part() {
                continue;
            }
            let Some(primitive) = read_primitive_address(process, *address) else {
                continue;
            };
            let motion = if name == "HumanoidRootPart" {
                read_primitive_motion(process, primitive).map(|motion| (motion.position, Some(motion.velocity)))
            } else {
                read_primitive_position(process, primitive).map(|position| (position, None))
            };
            let Some((position, velocity)) = motion else {
                continue;
            };
            let rotation = if full {
                primitive
                    .checked_add(offsets::primitive::rotation())
                    .and_then(|address| read_value(process, address).ok())
            } else {
                None
            };
            // the binding or owner may change while reading; discard obsolete samples.
            if read_primitive_address(process, *address) != Some(primitive) || !owns_part() {
                continue;
            }
            part.position = Some(position);
            part.rotation = rotation;
            if name == "HumanoidRootPart" {
                root_velocity = velocity;
            }

        }
        // a respawn can leave the old character and every primitive readable.
        if character_is_current && !owns_character() {

            for part in parts.values_mut() {
                *part = PlayerPartMotion::default();
            }
            root_velocity = None;

        }
        let position = parts.get("HumanoidRootPart").and_then(|part| part.position);
        let distance = position
            .zip(local_position)
            .map(|(root, local)| root.distance(local))
            .filter(|distance| distance.is_finite());
        samples.push(PlayerMotionSample {
            key: player.key,
            character_address: player.character_address,
            parts_generation: player.parts_generation,

            position,
            root_velocity,
            distance,

            parts,
            rotations_requested: full,
        });

    }

    Ok(MotionScan {
        sample_time,
        local_root_address: request.local_root_address,
        local_generation: request.local_generation,
        local_position,
        samples,
    })

}

fn motion_parts<'a>(
    addresses: &'a HashMap<String, usize>,
    full: bool,
    locked_names: Option<&'a [&'a str]>,
) -> impl Iterator<Item = (&'a String, &'a usize)> {

    let locked_names = locked_names.unwrap_or_default();
    let core = (!full).then_some(["Head", "HumanoidRootPart"]).into_iter().flatten();
    let locked = (!full)
        .then(|| locked_names.iter().copied())
        .into_iter()
        .flatten()
        .enumerate()
        .filter(move |(index, name)| {
            !matches!(*name, "Head" | "HumanoidRootPart") && !locked_names[..*index].contains(name)
        })
        .map(|(_, name)| name);
    let selected = core.chain(locked).filter_map(move |name| addresses.get_key_value(name));

    full.then(|| addresses.iter()).into_iter().flatten().chain(selected)

}

fn read_local_position(process: &dyn ProcessIo, request: &MotionScanRequest) -> Option<crate::shared::math::Vec3> {

    let player = request.local_player_address;
    let character = request.local_character_address;
    let part = request.local_root_address;
    if player == 0 || character == 0 || part == 0 {
        return None;
    }
    let current_character = player.checked_add(offsets::player::model_instance())?;
    let current_parent = part.checked_add(offsets::instance::parent())?;
    let owns_root = || {
        read_value::<usize>(process, current_character).ok() == Some(character)
            && read_value::<usize>(process, current_parent).ok() == Some(character)
    };
    if !owns_root() {
        return None;
    }

    let primitive = read_primitive_address(process, part)?;
    let position = read_primitive_position(process, primitive)?;

    (read_primitive_address(process, part) == Some(primitive) && owns_root()).then_some(position)

}

fn read_primitive_address(process: &dyn ProcessIo, part: usize) -> Option<usize> {

    if part == 0 {
        return None;
    }
    let address = part.checked_add(offsets::base_part::primitive())?;
    read_value(process, address).ok().filter(|primitive| *primitive != 0)

}

fn read_primitive_position(process: &dyn ProcessIo, primitive: usize) -> Option<crate::shared::math::Vec3> {

    let address = primitive.checked_add(offsets::primitive::position())?;
    read_value(process, address).ok()

}

fn read_primitive_motion(process: &dyn ProcessIo, primitive: usize) -> Option<PrimitiveMotion> {

    let position = primitive.checked_add(offsets::primitive::position())?;
    if offsets::primitive::assembly_linear_velocity()
        == offsets::primitive::position() + std::mem::size_of::<crate::shared::math::Vec3>()
    {
        return read_value(process, position).ok();
    }
    let velocity = primitive.checked_add(offsets::primitive::assembly_linear_velocity())?;
    Some(PrimitiveMotion {
        position: read_value(process, position).ok()?,
        velocity: read_value(process, velocity).ok()?,
    })

}

#[cfg(test)]
#[path = "../../../../../tests/unit/runtime/session/player_cache/motion.rs"]
mod tests;
