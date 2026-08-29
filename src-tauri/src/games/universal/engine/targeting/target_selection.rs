use super::*;

pub(in crate::games::universal::engine) struct ProjectedTarget<'a> {
    pub(in crate::games::universal::engine) player: &'a PlayerData,
    pub(in crate::games::universal::engine) bone: UniversalAimPart,
    pub(in crate::games::universal::engine) predicted_world: Vec3,
    pub(in crate::games::universal::engine) predicted_screen: Vec2,
    pub(in crate::games::universal::engine) screen_distance: f32,
    pub(in crate::games::universal::engine) world_distance: f32,
}

#[allow(clippy::too_many_arguments)]
#[cfg(test)]
pub(in crate::games::universal::engine) fn project_target<'a>(
    player: &'a PlayerData,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalAimbotSettings,
    center: Vec2,
    require_fov: bool,
    part_seed: u64,
) -> Option<ProjectedTarget<'a>> {
    let airborne = settings.airpart_enabled
        && player
            .root_velocity
            .is_some_and(|velocity| velocity.y.abs() > 6.0);
    let requested = if airborne {
        settings.air_target_bone
    } else {
        settings.target_bone
    };
    let bone = select_part_kind(player, requested, matrix, bounds, center, part_seed)?;
    project_target_bone(
        player,
        local_position,
        matrix,
        bounds,
        settings,
        center,
        require_fov,
        bone,
        player.updated_at_ms,
    )
}

#[allow(clippy::too_many_arguments)]
pub(in crate::games::universal::engine) fn project_target_bone<'a>(
    player: &'a PlayerData,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalAimbotSettings,
    center: Vec2,
    require_fov: bool,
    bone: UniversalAimPart,
    observed_at_ms: u64,
) -> Option<ProjectedTarget<'a>> {
    if !allowed(
        player,
        local_position,
        settings.team_check,
        settings.render_bots,
        settings.range,
        settings.health_check,
        false,
    ) {
        return None;
    }
    let base = fixed_part(player, bone)?;
    if settings.wallcheck && !part_is_visible(player, bone) {
        return None;
    }
    let base_screen = world_to_screen(base, matrix, bounds.width as f32, bounds.height as f32)?;
    let base_distance = screen_distance(center, base_screen);
    let predicted = if settings.prediction_enabled
        && (!settings.prediction_only_fov || base_distance <= settings.fov)
    {
        predict_aim_position(
            base,
            player.root_velocity,
            settings,
            prediction_age_ms(player.updated_at_ms, observed_at_ms),
        )
    } else {
        base
    };
    let predicted_screen =
        world_to_screen(predicted, matrix, bounds.width as f32, bounds.height as f32)?;
    let distance = screen_distance(center, predicted_screen);
    if require_fov && distance > settings.fov {
        return None;
    }
    Some(ProjectedTarget {
        player,
        bone,
        predicted_world: predicted,
        predicted_screen,
        screen_distance: distance,
        world_distance: base.distance(local_position),
    })
}

#[allow(clippy::too_many_arguments)]
pub(in crate::games::universal::engine) fn project_trigger_target<'a>(
    player: &'a PlayerData,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalTriggerbotSettings,
    center: Vec2,
    part_seed: u64,
    observed_at_ms: u64,
) -> Option<ProjectedTarget<'a>> {
    if !allowed(
        player,
        local_position,
        settings.team_check,
        settings.render_bots,
        f32::MAX,
        true,
        settings.forcefield_check,
    ) {
        return None;
    }
    let base = select_part(
        player,
        settings.target_bone,
        matrix,
        bounds,
        center,
        part_seed,
    )?;
    if settings.wallcheck && !part_is_visible(player, settings.target_bone) {
        return None;
    }
    let base_screen = world_to_screen(base, matrix, bounds.width as f32, bounds.height as f32)?;
    let base_distance = screen_distance(center, base_screen);
    if settings.fov_check && base_distance > settings.fov {
        return None;
    }
    let predicted = if settings.prediction_enabled
        && (!settings.prediction_only_fov || base_distance <= settings.fov)
    {
        predict_trigger_position(
            base,
            player.root_velocity,
            settings,
            prediction_age_ms(player.updated_at_ms, observed_at_ms),
        )
    } else {
        base
    };
    let predicted_screen =
        world_to_screen(predicted, matrix, bounds.width as f32, bounds.height as f32)?;
    let distance = screen_distance(center, predicted_screen);
    if settings.fov_check && distance > settings.fov {
        return None;
    }
    Some(ProjectedTarget {
        player,
        bone: settings.target_bone,
        predicted_world: predicted,
        predicted_screen,
        screen_distance: distance,
        world_distance: base.distance(local_position),
    })
}

pub(in crate::games::universal::engine) fn aim_metric(
    target: &ProjectedTarget<'_>,
    logic: UniversalAimLogic,
) -> f32 {
    match logic {
        UniversalAimLogic::ClosestPlayer => target.world_distance,
        UniversalAimLogic::ClosestToFov => target.screen_distance,
    }
}

pub(in crate::games::universal::engine) fn select_part(
    player: &PlayerData,
    part: UniversalAimPart,
    matrix: Mat4,
    bounds: WindowBounds,
    center: Vec2,
    seed: u64,
) -> Option<Vec3> {
    match part {
        UniversalAimPart::Random => {
            let available = __AIM_PARTS
                .iter()
                .filter_map(|part| fixed_part(player, *part))
                .collect::<Vec<_>>();
            let index = random_part_index(seed, player.address, available.len())?;
            available.get(index).copied()
        }
        UniversalAimPart::ClosestPart => __AIM_PARTS
            .iter()
            .filter_map(|part| fixed_part(player, *part))
            .filter_map(|position| {
                world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
                    .map(|screen| (position, screen_distance(center, screen)))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|entry| entry.0),
        fixed => fixed_part(player, fixed),
    }
}

pub(in crate::games::universal::engine) fn select_part_kind(
    player: &PlayerData,
    part: UniversalAimPart,
    matrix: Mat4,
    bounds: WindowBounds,
    center: Vec2,
    seed: u64,
) -> Option<UniversalAimPart> {
    match part {
        UniversalAimPart::Random => {
            let available = __AIM_PARTS
                .iter()
                .copied()
                .filter(|part| fixed_part(player, *part).is_some())
                .collect::<Vec<_>>();
            let index = random_part_index(seed, player.address, available.len())?;
            available.get(index).copied()
        }
        UniversalAimPart::ClosestPart => __AIM_PARTS
            .iter()
            .copied()
            .filter_map(|part| {
                let position = fixed_part(player, part)?;
                let screen =
                    world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)?;
                Some((part, screen_distance(center, screen)))
            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|entry| entry.0),
        fixed => fixed_part(player, fixed).map(|_| fixed),
    }
}

pub(in crate::games::universal::engine) fn fixed_part(
    player: &PlayerData,
    part: UniversalAimPart,
) -> Option<Vec3> {
    part_names(part)?
        .iter()
        .find_map(|name| player.parts.get(*name).copied())
}

pub(in crate::games::universal::engine) fn fixed_part_entry(
    player: &PlayerData,
    part: UniversalAimPart,
) -> Option<(String, Vec3, usize)> {
    part_names(part)?.iter().find_map(|name| {
        let position = player.parts.get(*name).copied()?;
        let address = player.part_addresses.get(*name).copied()?;
        Some(((*name).to_string(), position, address))
    })
}

pub(in crate::games::universal::engine) fn part_names(
    part: UniversalAimPart,
) -> Option<&'static [&'static str]> {
    Some(match part {
        UniversalAimPart::Head => &["Head"],
        UniversalAimPart::HumanoidRootPart => &["HumanoidRootPart"],
        UniversalAimPart::UpperTorso => &["UpperTorso", "Torso"],
        UniversalAimPart::LowerTorso => &["LowerTorso", "Torso"],
        UniversalAimPart::LeftUpperArm => &["LeftUpperArm", "Left Arm"],
        UniversalAimPart::LeftLowerArm => &["LeftLowerArm", "Left Arm"],
        UniversalAimPart::LeftHand => &["LeftHand", "Left Arm"],
        UniversalAimPart::RightUpperArm => &["RightUpperArm", "Right Arm"],
        UniversalAimPart::RightLowerArm => &["RightLowerArm", "Right Arm"],
        UniversalAimPart::RightHand => &["RightHand", "Right Arm"],
        UniversalAimPart::LeftUpperLeg => &["LeftUpperLeg", "Left Leg"],
        UniversalAimPart::LeftLowerLeg => &["LeftLowerLeg", "Left Leg"],
        UniversalAimPart::LeftFoot => &["LeftFoot", "Left Leg"],
        UniversalAimPart::RightUpperLeg => &["RightUpperLeg", "Right Leg"],
        UniversalAimPart::RightLowerLeg => &["RightLowerLeg", "Right Leg"],
        UniversalAimPart::RightFoot => &["RightFoot", "Right Leg"],
        UniversalAimPart::Random | UniversalAimPart::ClosestPart => return None,
    })
}

pub(in crate::games::universal::engine) fn random_part_index(
    seed: u64,
    target: usize,
    count: usize,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let mut mixed = seed ^ (target as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed ^= mixed >> 30;
    mixed = mixed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed ^= mixed >> 27;
    Some((mixed as usize) % count)
}

pub(in crate::games::universal::engine) fn allowed(
    player: &PlayerData,
    local_position: Vec3,
    team_check: bool,
    render_bots: bool,
    range: f32,
    health_check: bool,
    forcefield_check: bool,
) -> bool {
    player.address != 0
        && (!health_check || player.health > 0.0)
        && (!team_check || !player.teammate)
        && (render_bots || !player.bot)
        && (!forcefield_check || !player.forcefield)
        && player
            .parts
            .get("HumanoidRootPart")
            .is_some_and(|position| position.distance(local_position) <= range)
}

pub(in crate::games::universal::engine) fn part_is_visible(
    player: &PlayerData,
    part: UniversalAimPart,
) -> bool {
    let Some(names) = part_names(part) else {
        return player.visible == Some(true);
    };
    names
        .iter()
        .find_map(|name| player.part_visibility.get(*name).copied())
        .unwrap_or(false)
}
