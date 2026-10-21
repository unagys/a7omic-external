use super::*;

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

    let airborne = settings.airpart_enabled && player.root_velocity.is_some_and(|velocity| velocity.y.abs() > 6.0);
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
