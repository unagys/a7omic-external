use super::*;

pub(in crate::games::universal::engine) fn trigger_hitbox_contains(
    player: &PlayerData,
    matrix: Mat4,
    bounds: WindowBounds,
    crosshair: Vec2,
    multiplier: f32,
    padding: f32,
) -> bool {
    let points = player
        .parts
        .iter()
        .flat_map(|(name, position)| hitbox_points(*position, player.part_sizes.get(name).copied()))
        .filter_map(|position| {
            world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
        })
        .collect::<Vec<_>>();
    if points.is_empty() {
        return false;
    }
    let minimum = points.iter().fold(
        Vec2 {
            x: f32::INFINITY,
            y: f32::INFINITY,
        },
        |current, point| Vec2 {
            x: current.x.min(point.x),
            y: current.y.min(point.y),
        },
    );
    let maximum = points.iter().fold(
        Vec2 {
            x: f32::NEG_INFINITY,
            y: f32::NEG_INFINITY,
        },
        |current, point| Vec2 {
            x: current.x.max(point.x),
            y: current.y.max(point.y),
        },
    );
    let center = Vec2 {
        x: (minimum.x + maximum.x) * 0.5,
        y: (minimum.y + maximum.y) * 0.5,
    };
    let half = Vec2 {
        x: ((maximum.x - minimum.x) * 0.5 * multiplier).max(1.0) + padding,
        y: ((maximum.y - minimum.y) * 0.5 * multiplier).max(1.0) + padding,
    };
    crosshair.x >= center.x - half.x
        && crosshair.x <= center.x + half.x
        && crosshair.y >= center.y - half.y
        && crosshair.y <= center.y + half.y
}
