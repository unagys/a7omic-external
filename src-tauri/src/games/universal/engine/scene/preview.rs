use std::collections::HashMap;
use std::sync::Arc;

use super::scene_worker::preview_forward;
use super::*;
use crate::shared::esp_preview_scene::EspPreviewAvatarCapture;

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
    if player.part_addresses.is_empty()
        || player
            .part_addresses
            .values()
            .any(|address| !cache.part_assets.contains_key(address))
    {
        return;
    }
    let live_pose = player
        .part_addresses
        .iter()
        .filter_map(|(name, address)| {
            let pose = cache.poses.get(address).copied()?;
            Some((name.clone(), (pose.position, pose.rotation)))
        })
        .collect::<HashMap<_, _>>();
    let expected_body_parts = player
        .part_addresses
        .keys()
        .filter(|name| body_part(name))
        .count();
    let expected_parts = player
        .part_addresses
        .keys()
        .filter(|name| avatar_part(name))
        .count();
    let mut rendered_body_parts = 0;
    let mut rendered_parts = 0;
    let mut meshes = Vec::new();

    for (name, address) in &player.part_addresses {
        if !avatar_part(name) {
            continue;
        }
        let Some(part_asset) = cache.part_assets.get(address).and_then(|entry| entry.0) else {
            return;
        };
        let Some(pose) = cache.poses.get(address).copied() else {
            return;
        };
        let Some(size) = player.part_sizes.get(name).copied() else {
            return;
        };
        let mesh = match part_asset {
            PartAsset::Mesh { id, fit } => {
                let Some(asset) = cache.assets.get(&id) else {
                    return;
                };

                skinned_part(
                    asset,
                    pose.position,
                    pose.rotation,
                    size,
                    fit,
                    &live_pose,
                    settings,
                )
            }
            PartAsset::Native(shape) => {
                native_part(shape, pose.position, pose.rotation, size, settings)
            }
        };
        let Some(mesh) = mesh else {
            return;
        };
        if body_part(name) {
            rendered_body_parts += 1;
        }
        rendered_parts += 1;
        meshes.push(mesh);
    }
    if expected_body_parts == 0
        || rendered_body_parts != expected_body_parts
        || rendered_parts != expected_parts
        || meshes.is_empty()
    {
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
