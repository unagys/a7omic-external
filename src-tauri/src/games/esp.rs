use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CoreProjection {
    pub(crate) top: Vec2,
    pub(crate) bottom: Vec2,
    pub(crate) center: Vec2,
    pub(crate) min: Vec2,
    pub(crate) max: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ProjectedPlayer<'a> {
    pub(crate) player: &'a PlayerSnapshot,
    pub(crate) projection: CoreProjection,
}

pub(crate) fn point_on_screen(point: Vec2, bounds: WindowBounds) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.x >= 0.0
        && point.y >= 0.0
        && point.x <= bounds.width as f32
        && point.y <= bounds.height as f32
}

pub(crate) fn hitbox_points(position: Vec3, size: Option<Vec3>) -> Vec<Vec3> {
    let Some(size) = size else {
        return vec![position];
    };
    let half = Vec3 {
        x: size.x.abs() * 0.5,
        y: size.y.abs() * 0.5,
        z: size.z.abs() * 0.5,
    };
    let mut points = Vec::with_capacity(8);
    for x in [-half.x, half.x] {
        for y in [-half.y, half.y] {
            for z in [-half.z, half.z] {
                points.push(Vec3 {
                    x: position.x + x,
                    y: position.y + y,
                    z: position.z + z,
                });
            }
        }
    }
    points
}

pub(crate) fn project_player_core(
    player: &PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<CoreProjection> {
    let head = player.parts.get("Head")?;
    let root = player.parts.get("HumanoidRootPart")?;
    let top = world_to_screen(
        Vec3 {
            y: head.y + 0.65,
            ..*head
        },
        matrix,
        bounds.width as f32,
        bounds.height as f32,
    )?;
    let bottom = world_to_screen(
        Vec3 {
            y: root.y - 2.7,
            ..*root
        },
        matrix,
        bounds.width as f32,
        bounds.height as f32,
    )?;
    let height = bottom.y - top.y;
    if height <= 2.0 {
        return None;
    }
    let width = height * 0.42;

    Some(CoreProjection {
        top,
        bottom,
        center: Vec2 {
            x: (top.x + bottom.x) * 0.5,
            y: (top.y + bottom.y) * 0.5,
        },
        min: Vec2 {
            x: (top.x - width * 0.5).round(),
            y: top.y.round(),
        },
        max: Vec2 {
            x: (top.x + width * 0.5).round(),
            y: bottom.y.round(),
        },
    })
}

pub(crate) fn project_players(
    players: &[PlayerSnapshot],
    matrix: Mat4,
    bounds: WindowBounds,
) -> Vec<ProjectedPlayer<'_>> {
    players
        .iter()
        .filter_map(|player| {
            project_player_core(player, matrix, bounds).map(|projection| ProjectedPlayer {
                player,
                projection,
            })
        })
        .collect()
}

pub(crate) fn projected_avatar_bounds(
    player: &PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
) -> Option<(Vec2, Vec2)> {
    let points = player
        .parts
        .iter()
        .flat_map(|(name, position)| hitbox_points(*position, player.part_sizes.get(name).copied()))
        .filter_map(|position| {
            world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
        })
        .collect::<Vec<_>>();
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
    if !minimum.x.is_finite()
        || !minimum.y.is_finite()
        || !maximum.x.is_finite()
        || !maximum.y.is_finite()
        || maximum.x - minimum.x <= 2.0
        || maximum.y - minimum.y <= 2.0
    {
        return None;
    }
    Some((
        Vec2 {
            x: minimum.x.floor(),
            y: minimum.y.floor(),
        },
        Vec2 {
            x: maximum.x.ceil(),
            y: maximum.y.ceil(),
        },
    ))
}
