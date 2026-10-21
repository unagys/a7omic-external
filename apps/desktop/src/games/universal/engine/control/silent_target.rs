use super::*;

#[derive(Clone)]
pub(super) struct SilentTarget {
    pub(super) key: PlayerKey,
    pub(super) character_address: usize,
    pub(super) player_address: usize,
    pub(super) name: String,
    pub(super) part_address: usize,
    pub(super) predicted_world: Vec3,
    pub(super) screen_distance: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn project_silent_target(
    player: &PlayerData,
    local_position: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    center: Vec2,
    settings: &UniversalSilentAimSettings,
    require_fov: bool,
    seed: u64,
    observed_at_ms: u64,
) -> Option<SilentTarget> {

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
    let part = match settings.target_bone {

        UniversalAimPart::Random => {

            let available = aim_parts.iter().filter_map(|part| fixed_part_entry(player, *part)).collect::<Vec<_>>();
            available.get(random_part_index(seed, player.address, available.len())?).cloned()

        }
        UniversalAimPart::ClosestPart => aim_parts
            .iter()
            .filter_map(|part| fixed_part_entry(player, *part))
            .filter_map(|entry| {

                let screen = world_to_screen(entry.1, matrix, bounds.width as f32, bounds.height as f32)?;
                Some((entry, screen_distance(center, screen)))

            })
            .min_by(|left, right| left.1.total_cmp(&right.1))
            .map(|entry| entry.0),
        part => fixed_part_entry(player, part),

    }?;
    if settings.wallcheck && !player.part_visibility.get(&part.0).copied().unwrap_or(false) {
        return None;
    }
    let predicted = predict_silent_position(
        part.1,
        player.root_velocity,
        settings,
        prediction_age_ms(player.updated_at_ms, observed_at_ms),
    );
    let screen = world_to_screen(predicted, matrix, bounds.width as f32, bounds.height as f32)?;
    let distance = screen_distance(center, screen);
    if require_fov && distance > settings.fov {
        return None;
    }
    Some(SilentTarget {
        key: player.key,
        character_address: player.character_address,
        player_address: player.address,
        name: player.name.clone(),
        part_address: part.2,
        predicted_world: predicted,
        screen_distance: distance,
    })

}
