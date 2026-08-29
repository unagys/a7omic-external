use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct TriggerShapeTest {
    pub(super) contains: bool,
    pub(super) approximate: bool,
    pub(super) signature: u64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ProjectedPartBounds {
    pub(super) minimum: Vec2,
    pub(super) maximum: Vec2,
    pub(super) hull: [Vec2; 8],
    pub(super) hull_len: u8,
    pub(super) approximate: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn predicted_shape_test(
    player: &PlayerData,
    selected_part: UniversalAimPart,
    predicted_world: Vec3,
    frame: &CombatFrame,
    hit_test: UniversalTriggerHitTest,
    precision: UniversalTriggerPrecision,
    anchor: Vec2,
    world_scale: f32,
    screen_padding_px: f32,
) -> Option<TriggerShapeTest> {
    let translation = logical_part_entry(player, selected_part)
        .map(|(_, current)| sub_vec3(predicted_world, current))
        .unwrap_or_default();
    let mut parts = match hit_test {
        UniversalTriggerHitTest::SelectedPart | UniversalTriggerHitTest::ClosestPart => {
            logical_part_entry(player, selected_part)
                .into_iter()
                .collect::<Vec<_>>()
        }
        UniversalTriggerHitTest::WholeAvatar => player
            .parts
            .iter()
            .filter(|(name, position)| {
                finite_vec3(**position) && player.part_sizes.contains_key(*name)
            })
            .map(|(name, position)| (name.clone(), *position))
            .collect::<Vec<_>>(),
    };
    parts.sort_by(|left, right| left.0.cmp(&right.0));
    let mut tested = false;
    let mut contains = false;
    let mut approximate = false;
    let mut signature = 0xCBF2_9CE4_8422_2325;
    for (name, current) in parts {
        let center = add_vec3(current, translation);
        let bounds = projected_part_bounds(player, &name, center, frame, world_scale, precision)?;
        tested = true;
        approximate |= bounds.approximate;
        for byte in name.bytes() {
            signature = shape_hash(signature, u64::from(byte));
        }
        signature = shape_hash(signature, u64::from(bounds.hull_len));
        for point in bounds.hull.iter().take(bounds.hull_len as usize) {
            signature = shape_hash(signature, u64::from(point.x.to_bits()));
            signature = shape_hash(signature, u64::from(point.y.to_bits()));
        }
        signature = shape_hash(signature, u64::from(bounds.approximate));
        let closest = closest_point_on_projected_shape(anchor, &bounds)?;
        contains |= screen_distance(anchor, closest) <= screen_padding_px.max(0.0);
    }
    tested.then_some(TriggerShapeTest {
        contains,
        approximate,
        signature,
    })
}

pub(super) fn shape_hash(hash: u64, value: u64) -> u64 {
    (hash ^ value).wrapping_mul(0x0000_0100_0000_01B3)
}

pub(super) fn projected_part_bounds(
    player: &PlayerData,
    name: &str,
    center: Vec3,
    frame: &CombatFrame,
    world_scale: f32,
    precision: UniversalTriggerPrecision,
) -> Option<ProjectedPartBounds> {
    let size = player.part_sizes.get(name).copied()?;
    if !finite_vec3(size) || size.x <= 0.0 || size.y <= 0.0 || size.z <= 0.0 {
        return None;
    }
    let rotation = player
        .part_rotations
        .get(name)
        .copied()
        .filter(|value| valid_rotation(*value));
    let approximate = rotation.is_none();
    if approximate && precision == UniversalTriggerPrecision::PreciseOnly {
        return None;
    }
    let half = Vec3 {
        x: size.x * world_scale * 0.5,
        y: size.y * world_scale * 0.5,
        z: size.z * world_scale * 0.5,
    };
    let mut minimum = Vec2 {
        x: f32::INFINITY,
        y: f32::INFINITY,
    };
    let mut maximum = Vec2 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
    };
    let mut projected = [Vec2::default(); 8];
    let mut projected_len = 0usize;
    for x in [-half.x, half.x] {
        for y in [-half.y, half.y] {
            for z in [-half.z, half.z] {
                let offset = rotate_offset(rotation, Vec3 { x, y, z });
                let point = world_to_screen(
                    Vec3 {
                        x: center.x + offset.x,
                        y: center.y + offset.y,
                        z: center.z + offset.z,
                    },
                    frame.matrix,
                    frame.bounds.width as f32,
                    frame.bounds.height as f32,
                )?;
                minimum.x = minimum.x.min(point.x);
                minimum.y = minimum.y.min(point.y);
                maximum.x = maximum.x.max(point.x);
                maximum.y = maximum.y.max(point.y);
                projected[projected_len] = point;
                projected_len += 1;
            }
        }
    }
    let (hull, hull_len) = convex_hull(projected);
    if hull_len < 3 {
        return None;
    }
    Some(ProjectedPartBounds {
        minimum,
        maximum,
        hull,
        hull_len: hull_len as u8,
        approximate,
    })
}

pub(super) fn convex_hull(mut points: [Vec2; 8]) -> ([Vec2; 8], usize) {
    points.sort_by(|left, right| {
        left.x
            .total_cmp(&right.x)
            .then_with(|| left.y.total_cmp(&right.y))
    });
    let mut unique = [Vec2::default(); 8];
    let mut unique_len = 0usize;
    for point in points {
        if unique_len == 0 || screen_distance(unique[unique_len - 1], point) > 0.0001 {
            unique[unique_len] = point;
            unique_len += 1;
        }
    }
    if unique_len < 3 {
        return ([Vec2::default(); 8], 0);
    }
    let mut work = [Vec2::default(); 16];
    let mut len = 0usize;
    for point in unique.iter().take(unique_len).copied() {
        while len >= 2 && cross_2d(work[len - 2], work[len - 1], point) <= 0.0001 {
            len -= 1;
        }
        work[len] = point;
        len += 1;
    }
    let lower_len = len;
    for point in unique.iter().take(unique_len - 1).skip(1).rev().copied() {
        while len > lower_len && cross_2d(work[len - 2], work[len - 1], point) <= 0.0001 {
            len -= 1;
        }
        work[len] = point;
        len += 1;
    }
    let mut hull = [Vec2::default(); 8];
    let hull_len = len.min(8);
    hull[..hull_len].copy_from_slice(&work[..hull_len]);
    (hull, hull_len)
}

pub(super) fn cross_2d(origin: Vec2, left: Vec2, right: Vec2) -> f32 {
    (left.x - origin.x) * (right.y - origin.y) - (left.y - origin.y) * (right.x - origin.x)
}

pub(super) fn closest_point_on_projected_shape(
    point: Vec2,
    shape: &ProjectedPartBounds,
) -> Option<Vec2> {
    let hull = &shape.hull[..shape.hull_len as usize];
    if hull.len() < 3 {
        return None;
    }
    if hull
        .iter()
        .copied()
        .zip(hull.iter().copied().cycle().skip(1))
        .take(hull.len())
        .all(|(left, right)| cross_2d(left, right, point) >= -0.0001)
    {
        return Some(point);
    }
    hull.iter()
        .copied()
        .zip(hull.iter().copied().cycle().skip(1))
        .take(hull.len())
        .map(|(left, right)| closest_point_on_segment(point, left, right))
        .min_by(|left, right| {
            screen_distance(point, *left).total_cmp(&screen_distance(point, *right))
        })
}

pub(super) fn closest_point_on_segment(point: Vec2, start: Vec2, end: Vec2) -> Vec2 {
    let x = end.x - start.x;
    let y = end.y - start.y;
    let length_squared = x * x + y * y;
    if length_squared <= f32::EPSILON {
        return start;
    }
    let amount =
        (((point.x - start.x) * x + (point.y - start.y) * y) / length_squared).clamp(0.0, 1.0);
    Vec2 {
        x: start.x + x * amount,
        y: start.y + y * amount,
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct PartSelection {
    pub(super) part: UniversalAimPart,
    pub(super) world: Vec3,
    pub(super) screen: Vec2,
    pub(super) visible: Option<bool>,
}

pub(super) fn select_current_part(
    player: &PlayerData,
    frame: &CombatFrame,
    settings: &UniversalTargetingSettings,
    activation_epoch: u64,
    mut locked_part: Option<UniversalAimPart>,
    airborne: bool,
    anchor: Vec2,
) -> Option<PartSelection> {
    if settings.air_part_enabled && airborne {
        return select_fixed_part(player, frame, settings.air_part, false, anchor);
    }
    if settings.air_part_enabled && locked_part == Some(settings.air_part) {
        locked_part = None;
    }
    if let Some(part) = locked_part {
        return select_fixed_part(player, frame, part, false, anchor);
    }
    match settings.hit_part_mode {
        UniversalHitPartMode::Fixed => {
            select_fixed_part(player, frame, settings.fixed_part, false, anchor)
        }
        UniversalHitPartMode::ClosestPart => closest_part(player, frame, false, anchor),
        UniversalHitPartMode::ClosestVisiblePart => closest_part(player, frame, true, anchor),
        UniversalHitPartMode::RandomLocked => {
            let available = __AIM_PARTS
                .iter()
                .copied()
                .filter(|part| logical_part_entry(player, *part).is_some())
                .collect::<Vec<_>>();
            let seed = activation_epoch
                ^ player.key.generation.rotate_left(17)
                ^ player.key.player_address as u64;
            let index = random_part_index(seed, player.character_address, available.len())?;
            select_fixed_part(player, frame, available[index], false, anchor)
        }
    }
}

pub(super) fn closest_part(
    player: &PlayerData,
    frame: &CombatFrame,
    visible_only: bool,
    anchor: Vec2,
) -> Option<PartSelection> {
    __AIM_PARTS
        .iter()
        .copied()
        .filter_map(|part| select_fixed_part(player, frame, part, true, anchor))
        .filter(|selected| !visible_only || selected.visible == Some(true))
        .min_by(|left, right| {
            screen_distance(anchor, left.screen)
                .total_cmp(&screen_distance(anchor, right.screen))
                .then_with(|| aim_part_rank(left.part).cmp(&aim_part_rank(right.part)))
        })
}

pub(super) fn select_fixed_part(
    player: &PlayerData,
    frame: &CombatFrame,
    part: UniversalAimPart,
    closest_shape_point: bool,
    anchor: Vec2,
) -> Option<PartSelection> {
    let (name, world) = logical_part_entry(player, part)?;
    let center = world_to_screen(
        world,
        frame.matrix,
        frame.bounds.width as f32,
        frame.bounds.height as f32,
    )?;
    let screen = if closest_shape_point {
        projected_shape_point(player, &name, world, frame, anchor).unwrap_or(center)
    } else {
        center
    };
    let visible = player
        .part_visibility
        .get(&name)
        .copied()
        .or(player.visible);
    Some(PartSelection {
        part,
        world,
        screen,
        visible,
    })
}

pub(super) fn logical_part_entry(
    player: &PlayerData,
    part: UniversalAimPart,
) -> Option<(String, Vec3)> {
    part_names(part)?.iter().find_map(|name| {
        player
            .parts
            .get(*name)
            .copied()
            .filter(|value| finite_vec3(*value))
            .map(|position| ((*name).to_string(), position))
    })
}

pub(super) fn projected_shape_point(
    player: &PlayerData,
    name: &str,
    center: Vec3,
    frame: &CombatFrame,
    anchor: Vec2,
) -> Option<Vec2> {
    let bounds = projected_part_bounds(
        player,
        name,
        center,
        frame,
        1.0,
        UniversalTriggerPrecision::AllowApproximate,
    )?;
    closest_point_on_projected_shape(anchor, &bounds)
}

pub(super) fn fov_metric(
    frame: &CombatFrame,
    world: Vec3,
    screen: Vec2,
    unit: UniversalFovUnit,
    anchor: Vec2,
) -> Option<f32> {
    match unit {
        UniversalFovUnit::Pixels => Some(screen_distance(anchor, screen)),
        UniversalFovUnit::Degrees => {
            let forward = normalize_vec3(frame.camera_forward)?;
            let direction = normalize_vec3(sub_vec3(world, frame.camera_position))?;
            Some(
                dot_vec3(forward, direction)
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees(),
            )
        }
    }
    .filter(|value| value.is_finite())
}
