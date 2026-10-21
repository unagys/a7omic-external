use super::*;

#[cfg(test)]
pub(in super::super::super) fn build_frame(
    players: &[PlayerData],
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalSettings,
    state: &UniversalStateDto,
    cursor: Option<Vec2>,
) -> RenderFrame {

    let target = validated_target(players, state.combat_v2_telemetry.as_ref());
    let projections = if settings.esp.enabled {
        project_players(players, matrix, bounds, settings.esp.indicator)
    } else {
        Vec::new()
    };
    build_frame_with_exact(&projections, matrix, bounds, settings, state, cursor, &HashSet::new(), target, None)

}
