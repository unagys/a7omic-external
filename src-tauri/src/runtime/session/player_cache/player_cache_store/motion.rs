use super::*;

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
    primitive_cache
        .parts
        .retain(|(player, _), _| live_players.contains(player));
    let local_key = request.local_player.as_deref().map(|player| player.key);
    let Some(local_position) =
        read_local_position(process, primitive_cache, request.local_root_address)
    else {
        return MotionScan {
            local_position: None,
            local_key,
            updated_at_ms: unix_ms(),
            samples: Vec::new(),
        };
    };
    let mut samples = Vec::with_capacity(
        request.players.players.len() + usize::from(request.local_player.is_some()),
    );
    for player in request
        .players
        .players
        .iter()
        .chain(request.local_player.as_deref())
    {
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
            if name == "HumanoidRootPart" {
                let Some(motion) = read_primitive_motion(process, primitive) else {
                    primitive_cache.parts.remove(&key);
                    continue;
                };
                parts.insert(name.clone(), motion.position);
                root_velocity = Some(motion.velocity);
            } else if let Some(position) = read_primitive_position(process, primitive) {
                parts.insert(name.clone(), position);
            } else {
                primitive_cache.parts.remove(&key);
                continue;
            }
            if request.selection.full || name == "HumanoidRootPart" {
                let Some(address) = primitive.checked_add(offsets::primitive::ROTATION) else {
                    continue;
                };
                if let Ok(rotation) = process.read(address) {
                    part_rotations.insert(name.clone(), rotation);
                }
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
            health: player.health,
            max_health: player.max_health,
            forcefield: player.forcefield,
            grounded: player.grounded,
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
    let address = part.checked_add(offsets::base_part::PRIMITIVE)?;
    process
        .read::<usize>(address)
        .ok()
        .filter(|primitive| *primitive != 0)
}

fn read_primitive_position(
    process: &TargetProcess,
    primitive: usize,
) -> Option<crate::shared::shared_math::Vec3> {
    let address = primitive.checked_add(offsets::primitive::POSITION)?;
    process
        .read(address)
        .ok()
        .filter(|position: &crate::shared::shared_math::Vec3| {
        [position.x, position.y, position.z]
            .into_iter()
            .all(f32::is_finite)
        })
}

fn read_primitive_motion(process: &TargetProcess, primitive: usize) -> Option<PrimitiveMotion> {
    let position = primitive.checked_add(offsets::primitive::POSITION)?;
    if offsets::primitive::ASSEMBLY_LINEAR_VELOCITY
        == offsets::primitive::POSITION + std::mem::size_of::<crate::shared::shared_math::Vec3>()
    {
        return process
            .read(position)
            .ok()
            .filter(primitive_motion_is_finite);
    }
    let velocity = primitive.checked_add(offsets::primitive::ASSEMBLY_LINEAR_VELOCITY)?;
    let motion = PrimitiveMotion {
        position: process.read(position).ok()?,
        velocity: process.read(velocity).ok()?,
    };
    primitive_motion_is_finite(&motion).then_some(motion)
}

fn primitive_motion_is_finite(motion: &PrimitiveMotion) -> bool {
    [
        motion.position.x,
        motion.position.y,
        motion.position.z,
        motion.velocity.x,
        motion.velocity.y,
        motion.velocity.z,
    ]
    .into_iter()
    .all(f32::is_finite)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_nonfinite_motion_samples() {
        let valid = PrimitiveMotion {
            position: crate::shared::shared_math::Vec3 {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            },
            velocity: crate::shared::shared_math::Vec3 {
                x: 4.0,
                y: 5.0,
                z: 6.0,
            },
        };
        assert!(primitive_motion_is_finite(&valid));

        let mut invalid = valid;
        invalid.velocity.z = f32::NAN;
        assert!(!primitive_motion_is_finite(&invalid));
    }
}
