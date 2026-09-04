use crate::process::WindowBounds;
use crate::services::players::PlayerSnapshot;
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::shared_math::{Mat4, Vec3, world_to_screen};

const __FACING_LENGTH: f32 = 8.0;
const __FACING_HALF_WIDTH: f32 = 3.5;
const __FACING_DASH: f32 = 0.65;
const __FACING_GAP: f32 = 0.45;
const __FACING_THICKNESS: f32 = 1.0;

#[cfg(test)]
#[path = "__facing_direction_tests.rs"]
mod __facing_direction_tests;

pub(super) fn draw(
    frame: &mut RenderFrame,
    player: &PlayerSnapshot,
    matrix: Mat4,
    bounds: WindowBounds,
) {
    if bounds.width == 0 || bounds.height == 0 || !matrix.data.into_iter().all(f32::is_finite) {
        return;
    }
    let root_names = ["HumanoidRootPart", "LowerTorso", "Torso", "UpperTorso"];
    let Some((root_name, root)) = root_names
        .iter()
        .find_map(|name| {
            player
                .parts
                .get(*name)
                .copied()
                .map(|position| (*name, position))
        })
        .or_else(|| {
            player
                .position
                .map(|position| ("HumanoidRootPart", position))
        })
    else {
        return;
    };
    let Some(rotation) = player.part_rotations.get(root_name) else {
        return;
    };
    if ![root.x, root.y, root.z]
        .into_iter()
        .chain(rotation.data)
        .all(f32::is_finite)
    {
        return;
    }
    let forward_length =
        (rotation.data[2] * rotation.data[2] + rotation.data[8] * rotation.data[8]).sqrt();
    if !forward_length.is_finite() || forward_length <= 0.00001 {
        return;
    }
    let forward_x = -rotation.data[2] / forward_length;
    let forward_z = -rotation.data[8] / forward_length;
    let right_x = -forward_z;
    let right_z = forward_x;
    let root_half_height = player
        .part_sizes
        .get(root_name)
        .filter(|size| size.y.is_finite())
        .map(|size| (size.y.abs() * 0.5).clamp(0.0, 4.0))
        .unwrap_or(1.0);
    let ground_y = feet_y(player).unwrap_or(root.y - root_half_height) + 0.06;
    let apex = Vec3 {
        x: root.x,
        y: ground_y,
        z: root.z,
    };
    let base_center = Vec3 {
        x: root.x + forward_x * __FACING_LENGTH,
        y: ground_y,
        z: root.z + forward_z * __FACING_LENGTH,
    };
    let left = Vec3 {
        x: base_center.x - right_x * __FACING_HALF_WIDTH,
        y: ground_y,
        z: base_center.z - right_z * __FACING_HALF_WIDTH,
    };
    let right = Vec3 {
        x: base_center.x + right_x * __FACING_HALF_WIDTH,
        y: ground_y,
        z: base_center.z + right_z * __FACING_HALF_WIDTH,
    };
    for (start, end) in [(apex, left), (apex, right), (left, right)] {
        draw_dashed_world_line(
            &mut frame.commands,
            start,
            end,
            matrix,
            bounds,
            [225, 230, 233, 155],
        );
    }
}

fn feet_y(player: &PlayerSnapshot) -> Option<f32> {
    [
        "LeftFoot",
        "RightFoot",
        "Left Leg",
        "Right Leg",
        "LeftLowerLeg",
        "RightLowerLeg",
    ]
    .into_iter()
    .filter_map(|name| {
        let position = player.parts.get(name)?;
        let size = player.part_sizes.get(name)?;
        if ![position.y, size.x, size.y, size.z]
            .into_iter()
            .all(f32::is_finite)
            || size.x <= 0.0
            || size.y <= 0.0
            || size.z <= 0.0
        {
            return None;
        }
        let half_height = if let Some(rotation) = player.part_rotations.get(name) {
            (rotation.data[3].abs() * size.x
                + rotation.data[4].abs() * size.y
                + rotation.data[5].abs() * size.z)
                * 0.5
        } else {
            size.y * 0.5
        };
        let bottom = position.y - half_height;
        bottom.is_finite().then_some(bottom)
    })
    .reduce(f32::min)
}

fn draw_dashed_world_line(
    commands: &mut Vec<DrawCommand>,
    start: Vec3,
    end: Vec3,
    matrix: Mat4,
    bounds: WindowBounds,
    color: [u8; 4],
) {
    let delta = Vec3 {
        x: end.x - start.x,
        y: end.y - start.y,
        z: end.z - start.z,
    };
    let length = (delta.x * delta.x + delta.y * delta.y + delta.z * delta.z).sqrt();
    if !length.is_finite() || length <= 0.00001 {
        return;
    }
    let mut offset = 0.0;

    while offset < length {
        let dash_end = (offset + __FACING_DASH).min(length);
        let from = Vec3 {
            x: start.x + delta.x * (offset / length),
            y: start.y + delta.y * (offset / length),
            z: start.z + delta.z * (offset / length),
        };
        let to = Vec3 {
            x: start.x + delta.x * (dash_end / length),
            y: start.y + delta.y * (dash_end / length),
            z: start.z + delta.z * (dash_end / length),
        };

        if let (Some(from), Some(to)) = (
            world_to_screen(from, matrix, bounds.width as f32, bounds.height as f32),
            world_to_screen(to, matrix, bounds.width as f32, bounds.height as f32),
        ) {
            commands.push(DrawCommand::Line {
                start: from,
                end: to,
                color,
                thickness: __FACING_THICKNESS,
            });
        }
        offset += __FACING_DASH + __FACING_GAP;
    }
}
