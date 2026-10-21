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

    build_frame_with_exact(players, matrix, bounds, settings, state, cursor, &HashSet::new(), false)

}
