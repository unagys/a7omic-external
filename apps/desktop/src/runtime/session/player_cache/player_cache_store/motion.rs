use super::*;
use crate::process::{ProcessIo, read_value};
use crate::shared::shared_math::{Mat3, Vec3};

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct PrimitivePose {
    rotation: Mat3,
    position: Vec3,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct RootPose {
    pose: PrimitivePose,
    velocity: Vec3,
}

pub(super) fn scan_motion(
    process: &TargetProcess,
    request: MotionScanRequest,
    primitive_cache: &mut MotionPrimitiveCache,
) -> MotionScan {

    let live_players = request
        .players
        .players
        .iter()
        .chain(request.local_player.as_deref())
        .map(|player| player.key)
        .collect::<HashSet<_>>();
    primitive_cache.parts.retain(|(player, _), _| live_players.contains(player));

    let local_key = request.local_player.as_deref().map(|player| player.key);
    let Some(local_position) = read_local_position(process, primitive_cache, request.local_root_address) else {
        return MotionScan {
            local_position: None,
            local_key,
            updated_at_ms: unix_ms(),
            samples: Vec::new(),
        };
    };
    let mut samples = Vec::with_capacity(request.players.players.len() + usize::from(request.local_player.is_some()));
    for player in request.players.players.iter().chain(request.local_player.as_deref()) {

        let mut parts = HashMap::with_capacity(player.part_addresses.len());
        let mut part_rotations = HashMap::with_capacity(player.part_addresses.len());
        let mut root_velocity = None;
        for (name, address) in &player.part_addresses {

            let core = name == "Head" || name == "HumanoidRootPart";
            let locked_part = request
                .selection
                .locked
                .is_some_and(|(key, names)| key == player.key && names.contains(&name.as_str()));
            if !request.selection.full && !core && !locked_part {
                continue;
            }
            let key = (player.key, *address);
            let Some(primitive) = read_part_primitive(process, primitive_cache, key) else {
                continue;
            };
            if request.selection.full || name == "HumanoidRootPart" {

                let Some((pose, velocity)) = read_pose(process, primitive, name == "HumanoidRootPart") else {

                    primitive_cache.parts.remove(&key);
                    continue;

                };
                parts.insert(name.clone(), pose.position);
                part_rotations.insert(name.clone(), pose.rotation);
                if name == "HumanoidRootPart" {
                    root_velocity = velocity;
                }
                continue;

            }
            if let Some(position) = read_primitive_position(process, primitive) {
                parts.insert(name.clone(), position);
            } else {

                primitive_cache.parts.remove(&key);
                continue;

            }

        }
        let Some(position) = parts.get("HumanoidRootPart").copied() else {
            continue;
        };
        let distance = position.distance(local_position);
        if !distance.is_finite() {
            continue;
        }
        samples.push(PlayerMotionSample {
            player_address: player.key.player_address,
            character_address: player.character_address,
            position: Some(position),
            root_velocity,
            distance,
            full_pose: request.selection.full,
            parts,
            part_rotations,
        });

    }
    MotionScan {
        local_position: Some(local_position),
        local_key,
        updated_at_ms: unix_ms(),
        samples,
    }

}

fn read_pose(process: &dyn ProcessIo, primitive: usize, root: bool) -> Option<(PrimitivePose, Option<Vec3>)> {

    let rotation = primitive.checked_add(offsets::primitive::__rotation)?;
    let contiguous = offsets::primitive::__position == offsets::primitive::__rotation + std::mem::size_of::<Mat3>();
    let velocity_contiguous =
        offsets::primitive::__assembly_linear_velocity == offsets::primitive::__position + std::mem::size_of::<Vec3>();
    let (pose, velocity) = if contiguous && root && velocity_contiguous {

        let sample = read_value::<RootPose>(process, rotation).ok()?;
        (sample.pose, Some(sample.velocity))

    } else {

        let pose = if contiguous {
            read_value::<PrimitivePose>(process, rotation).ok()?
        } else {
            PrimitivePose {
                rotation: read_value(process, rotation).ok()?,
                position: read_value(process, primitive.checked_add(offsets::primitive::__position)?).ok()?,
            }
        };
        let velocity = if root {
            Some(read_value(process, primitive.checked_add(offsets::primitive::__assembly_linear_velocity)?).ok()?)
        } else {
            None
        };
        (pose, velocity)

    };
    (pose.rotation.data.iter().all(|value| value.is_finite())
        && [pose.position.x, pose.position.y, pose.position.z].into_iter().all(f32::is_finite)
        && velocity.is_none_or(|value: Vec3| [value.x, value.y, value.z].into_iter().all(f32::is_finite)))
    .then_some((pose, velocity))

}

fn read_local_position(
    process: &TargetProcess,
    primitive_cache: &mut MotionPrimitiveCache,
    part: usize,
) -> Option<crate::shared::shared_math::Vec3> {

    if part == 0 {

        primitive_cache.local = None;
        return None;

    }
    let primitive = match primitive_cache.local {

        Some((cached_part, primitive)) if cached_part == part => primitive,
        _ => {

            let Some(primitive) = read_primitive_address(process, part) else {

                primitive_cache.local = None;
                return None;

            };
            primitive_cache.local = Some((part, primitive));
            primitive

        }

    };
    let Some(position) = read_primitive_position(process, primitive) else {

        primitive_cache.local = None;
        return None;

    };
    Some(position)

}

fn read_part_primitive(
    process: &TargetProcess,
    primitive_cache: &mut MotionPrimitiveCache,
    key: (PlayerKey, usize),
) -> Option<usize> {

    if let Some(primitive) = primitive_cache.parts.get(&key).copied() {
        return Some(primitive);
    }
    let primitive = read_primitive_address(process, key.1)?;
    primitive_cache.parts.insert(key, primitive);
    Some(primitive)

}

fn read_primitive_address(process: &TargetProcess, part: usize) -> Option<usize> {

    let address = part.checked_add(offsets::base_part::__primitive)?;
    process.read::<usize>(address).ok().filter(|primitive| *primitive != 0)

}

fn read_primitive_position(process: &TargetProcess, primitive: usize) -> Option<crate::shared::shared_math::Vec3> {

    let address = primitive.checked_add(offsets::primitive::__position)?;
    process.read(address).ok().filter(|position: &crate::shared::shared_math::Vec3| {
        [position.x, position.y, position.z].into_iter().all(f32::is_finite)
    })

}

#[cfg(test)]
#[path = "../../../../../tests/unit/runtime/session/player_cache/player_cache_store/motion/inline_tests.rs"]
mod tests;
