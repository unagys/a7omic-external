use super::*;

pub(super) struct ProjectedTarget<'a> {
    pub(super) player: &'a PlayerData,
    pub(super) predicted_world: Vec3,
    pub(super) predicted_screen: Vec2,
    pub(super) screen_distance: f32,
    pub(super) world_distance: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn project_target<'a>(
    player: &'a PlayerData,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalAimbotSettings,
    center: Vec2,
    require_fov: bool,
    part_seed: u64,
) -> Option<ProjectedTarget<'a>> {
    if !allowed(
        player,
        local_position,
        settings.team_check,
        settings.render_bots,
        settings.range,
        false,
    ) {
        return None;
    }
    let airborne = settings.airpart_enabled
        && player
            .root_velocity
            .is_some_and(|velocity| velocity.y.abs() > 5.0);
    let selected_part = if airborne {
        settings.air_target_bone
    } else {
        settings.target_bone
    };
    let base = select_part(player, selected_part, matrix, bounds, center, part_seed)?;
    let base_screen = world_to_screen(base, matrix, bounds.width as f32, bounds.height as f32)?;
    let base_distance = screen_distance(center, base_screen);
    let predicted = if settings.prediction_enabled
        && (!settings.prediction_only_fov || base_distance <= settings.fov)
    {
        predict_aim_position(base, player.root_velocity, settings)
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
        predicted_world: predicted,
        predicted_screen,
        screen_distance: distance,
        world_distance: base.distance(local_position),
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn project_trigger_target<'a>(
    player: &'a PlayerData,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalTriggerbotSettings,
    center: Vec2,
    part_seed: u64,
) -> Option<ProjectedTarget<'a>> {
    if !allowed(
        player,
        local_position,
        settings.team_check,
        settings.render_bots,
        f32::MAX,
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
    let base_screen = world_to_screen(base, matrix, bounds.width as f32, bounds.height as f32)?;
    let base_distance = screen_distance(center, base_screen);
    if settings.fov_check && base_distance > settings.fov {
        return None;
    }
    let predicted = if settings.prediction_enabled
        && (!settings.prediction_only_fov || base_distance <= settings.fov)
    {
        predict_trigger_position(base, player.root_velocity, settings)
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
        predicted_world: predicted,
        predicted_screen,
        screen_distance: distance,
        world_distance: base.distance(local_position),
    })
}

pub(super) fn aim_metric(target: &ProjectedTarget<'_>, logic: UniversalAimLogic) -> f32 {
    match logic {
        UniversalAimLogic::ClosestPlayer => target.world_distance,
        UniversalAimLogic::ClosestToFov => target.screen_distance,
    }
}

pub(super) fn select_part(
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

pub(super) fn fixed_part(player: &PlayerData, part: UniversalAimPart) -> Option<Vec3> {
    let names: &[&str] = match part {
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
    };
    names
        .iter()
        .find_map(|name| player.parts.get(*name).copied())
}

pub(super) fn random_part_index(seed: u64, target: usize, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let mut mixed = seed ^ (target as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed ^= mixed >> 30;
    mixed = mixed.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed ^= mixed >> 27;
    Some((mixed as usize) % count)
}

pub(super) fn allowed(
    player: &PlayerData,
    local_position: Vec3,
    team_check: bool,
    render_bots: bool,
    range: f32,
    forcefield_check: bool,
) -> bool {
    player.address != 0
        && player.health > 0.0
        && (!team_check || !player.teammate)
        && (render_bots || !player.bot)
        && (!forcefield_check || !player.forcefield)
        && player
            .parts
            .get("HumanoidRootPart")
            .is_some_and(|position| position.distance(local_position) <= range)
}

pub(super) fn predict_aim_position(
    position: Vec3,
    velocity: Option<Vec3>,
    settings: &UniversalAimbotSettings,
) -> Vec3 {
    if !settings.prediction_enabled {
        return position;
    }
    let velocity = velocity.unwrap_or_default();
    let (horizontal, vertical) = prediction_factors(
        settings.prediction_time_x,
        settings.prediction_time_y,
        settings.prediction_type,
        settings.prediction_math_mode,
    );
    let mut predicted = Vec3 {
        x: position.x + velocity.x * horizontal,
        y: position.y + velocity.y * vertical,
        z: position.z + velocity.z * horizontal,
    };
    if velocity.y < -5.0 {
        if settings.fall_multiplier_enabled {
            predicted.y += settings.fall_multiplier_value * velocity.y * 0.1;
        }
        if settings.invert_fall {
            predicted.y += -velocity.y * settings.invert_fall_multiplier * 0.1;
        }
        if settings.dampen_fall && settings.dampen_fall_multiplier.abs() > f32::EPSILON {
            predicted.y += (velocity.y / settings.dampen_fall_multiplier) * 0.1;
        }
    }
    predicted
}

pub(super) fn predict_trigger_position(
    position: Vec3,
    velocity: Option<Vec3>,
    settings: &UniversalTriggerbotSettings,
) -> Vec3 {
    if !settings.prediction_enabled {
        return position;
    }
    let velocity = velocity.unwrap_or_default();
    let (horizontal, vertical) = prediction_factors(
        settings.prediction_time_x,
        settings.prediction_time_y,
        settings.prediction_type,
        settings.prediction_math_mode,
    );
    Vec3 {
        x: position.x + velocity.x * horizontal,
        y: position.y + velocity.y * vertical,
        z: position.z + velocity.z * horizontal,
    }
}

pub(super) fn prediction_factors(
    horizontal: f32,
    vertical: f32,
    prediction_type: UniversalPredictionType,
    mode: UniversalPredictionMathMode,
) -> (f32, f32) {
    let mut horizontal = horizontal / 100.0;
    let mut vertical = vertical / 100.0;
    if mode == UniversalPredictionMathMode::Divide {
        horizontal = if horizontal > 0.0 {
            horizontal.recip()
        } else {
            0.0
        };
        vertical = if vertical > 0.0 {
            vertical.recip()
        } else {
            0.0
        };
    }
    if prediction_type == UniversalPredictionType::Exponential {
        horizontal = horizontal.powi(2);
        vertical = vertical.powi(2);
    }
    (horizontal, vertical)
}
