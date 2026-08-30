use std::collections::HashMap;
use std::sync::Arc;

use super::scene_worker::preview_forward;
use super::*;
use crate::shared::esp_preview_scene::EspPreviewAvatarCapture;
use crate::shared::frame::{MeshVertex, SkinnedMesh};

pub(super) fn capture(
    cache: &ExactSceneCache,
    player: Option<&PlayerData>,
    settings: &UniversalEspSettings,
) {
    if crate::shared::esp_preview_scene::ready() {
        return;
    }
    let Some(player) = player else {
        return;
    };
    if player.part_addresses.is_empty() {
        return;
    }
    let live_pose = player
        .parts
        .iter()
        .filter_map(|(name, position)| {
            let rotation = player.part_rotations.get(name).copied()?;
            Some((name.clone(), (*position, rotation)))
        })
        .collect::<HashMap<_, _>>();
    let expected_body_parts = player
        .part_addresses
        .keys()
        .filter(|name| body_part(name))
        .count();
    let mut rendered_body_parts = 0;
    let mut meshes = Vec::new();

    for (name, address) in &player.part_addresses {
        let pose = player
            .parts
            .get(name)
            .copied()
            .zip(player.part_rotations.get(name).copied())
            .map(|(position, rotation)| PartPose { position, rotation })
            .or_else(|| cache.poses.get(address).copied());
        let Some(pose) = pose else {
            if body_part(name) {
                return;
            }
            continue;
        };
        let Some(size) = player.part_sizes.get(name).copied() else {
            if body_part(name) {
                return;
            }
            continue;
        };
        let exact = cache
            .part_assets
            .get(address)
            .and_then(|entry| entry.0)
            .and_then(|part_asset| match part_asset {
                PartAsset::Mesh { id, fit } => cache.assets.get(&id).and_then(|asset| {
                    skinned_part(
                        asset,
                        pose.position,
                        pose.rotation,
                        size,
                        fit,
                        &live_pose,
                        settings,
                    )
                }),
            });
        let mesh = exact.or_else(|| {
            body_part(name).then(|| live_part(pose.position, pose.rotation, size, settings))
        });
        let Some(mesh) = mesh else { continue };

        if body_part(name) {
            rendered_body_parts += 1;
        }
        meshes.push(mesh);
    }
    if expected_body_parts == 0 || rendered_body_parts != expected_body_parts || meshes.is_empty() {
        return;
    }
    crate::shared::esp_preview_scene::capture(vec![EspPreviewAvatarCapture {
        user_id: player.user_id,
        username: player.name.clone(),
        display_name: player.display_name.clone(),
        health: player.health,
        max_health: player.max_health,
        distance: player.distance,
        weapon: player.equipped_tool.clone(),
        forward: preview_forward(&live_pose),
        meshes: Arc::from(meshes),
    }]);
}

fn live_part(
    position: Vec3,
    rotation: Mat3,
    size: Vec3,
    settings: &UniversalEspSettings,
) -> SkinnedMesh {
    let vertices = __CUBE_VERTICES.map(|(position, normal)| MeshVertex {
        position,
        normal,
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    });

    SkinnedMesh {
        vertices: Arc::from(vertices),
        indices: Arc::from(__CUBE_INDICES),
        bones: Arc::from([identity()]),
        model: part_model(position, rotation, size),
        occluded_color: crate::shared::render::with_alpha(
            crate::shared::render::parse_color(&settings.not_visible_color),
            210,
        ),
    }
}

fn part_model(position: Vec3, rotation: Mat3, size: Vec3) -> Mat4 {
    let rotation = usable_rotation(rotation).unwrap_or(Mat3 {
        data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    });

    Mat4 {
        data: [
            rotation.data[0] * size.x,
            rotation.data[1] * size.y,
            rotation.data[2] * size.z,
            position.x,
            rotation.data[3] * size.x,
            rotation.data[4] * size.y,
            rotation.data[5] * size.z,
            position.y,
            rotation.data[6] * size.x,
            rotation.data[7] * size.y,
            rotation.data[8] * size.z,
            position.z,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
    }
}

fn usable_rotation(rotation: Mat3) -> Option<Mat3> {
    let axes = [
        [rotation.data[0], rotation.data[3], rotation.data[6]],
        [rotation.data[1], rotation.data[4], rotation.data[7]],
        [rotation.data[2], rotation.data[5], rotation.data[8]],
    ];
    let length =
        |axis: [f32; 3]| (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();

    (rotation.data.iter().all(|value| value.is_finite())
        && axes
            .iter()
            .all(|axis| (0.85..=1.15).contains(&length(*axis))))
    .then_some(rotation)
}

fn identity() -> Mat4 {
    Mat4 {
        data: [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    }
}

const __CUBE_VERTICES: [([f32; 3], [f32; 3]); 24] = [
    ([-0.5, -0.5, 0.5], [0.0, 0.0, 1.0]),
    ([0.5, -0.5, 0.5], [0.0, 0.0, 1.0]),
    ([0.5, 0.5, 0.5], [0.0, 0.0, 1.0]),
    ([-0.5, 0.5, 0.5], [0.0, 0.0, 1.0]),
    ([0.5, -0.5, -0.5], [0.0, 0.0, -1.0]),
    ([-0.5, -0.5, -0.5], [0.0, 0.0, -1.0]),
    ([-0.5, 0.5, -0.5], [0.0, 0.0, -1.0]),
    ([0.5, 0.5, -0.5], [0.0, 0.0, -1.0]),
    ([-0.5, -0.5, -0.5], [-1.0, 0.0, 0.0]),
    ([-0.5, -0.5, 0.5], [-1.0, 0.0, 0.0]),
    ([-0.5, 0.5, 0.5], [-1.0, 0.0, 0.0]),
    ([-0.5, 0.5, -0.5], [-1.0, 0.0, 0.0]),
    ([0.5, -0.5, 0.5], [1.0, 0.0, 0.0]),
    ([0.5, -0.5, -0.5], [1.0, 0.0, 0.0]),
    ([0.5, 0.5, -0.5], [1.0, 0.0, 0.0]),
    ([0.5, 0.5, 0.5], [1.0, 0.0, 0.0]),
    ([-0.5, 0.5, 0.5], [0.0, 1.0, 0.0]),
    ([0.5, 0.5, 0.5], [0.0, 1.0, 0.0]),
    ([0.5, 0.5, -0.5], [0.0, 1.0, 0.0]),
    ([-0.5, 0.5, -0.5], [0.0, 1.0, 0.0]),
    ([-0.5, -0.5, -0.5], [0.0, -1.0, 0.0]),
    ([0.5, -0.5, -0.5], [0.0, -1.0, 0.0]),
    ([0.5, -0.5, 0.5], [0.0, -1.0, 0.0]),
    ([-0.5, -0.5, 0.5], [0.0, -1.0, 0.0]),
];

const __CUBE_INDICES: [u32; 36] = [
    0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15, 16, 17, 18,
    16, 18, 19, 20, 21, 22, 20, 22, 23,
];

#[cfg(test)]
#[path = "preview_tests.rs"]
mod preview_tests;
