use super::*;

impl ExactSceneCache {
    #[allow(clippy::too_many_arguments)]
    pub(in super::super) fn build(
        &mut self,
        players: &[PlayerData],
        view_projection: Mat4,
        geometry: &[VisibilityObb],
        geometry_generation: u64,
        settings: &UniversalEspSettings,
    ) -> ExactSceneBuild {

        if !settings.enabled || !settings.wallcheck {
            return ExactSceneBuild {
                scene: None,
                players: HashSet::new(),

                parts: 0,
                mesh_parts: 0,
                block_parts: 0,

                pending: self.requested.len(),
                assets: self.assets.len(),
                failed: self.retry_at.len(),
                mapped: self.part_assets.values().filter(|entry| entry.0.is_some()).count(),

                scan_status: self.last_scan,
                asset_error: self.last_error.clone(),
            };
        }

        self.refresh_depth(geometry, geometry_generation);

        let mut exact_players = HashSet::new();
        let mut avatars = Vec::new();
        let mut eligible_players = 0;
        let mut mapped_parts = 0;
        let mut ready_parts = 0;
        let mut transformed_parts = 0;
        let mut mesh_parts = 0;
        let block_parts = 0;

        let mut preview_avatars = Vec::new();
        let capture_preview = crate::shared::esp_preview_scene::needs_capture();

        for player in players.iter().filter(|player| eligible(player, settings)) {

            let Some(distance) = player.distance else {
                continue;
            };

            eligible_players += 1;
            let live_pose = player
                .part_addresses
                .iter()
                .filter_map(|(name, address)| {

                    let pose = self.poses.get(address).copied()?;
                    Some((name.clone(), (pose.position, pose.rotation)))

                })
                .collect::<HashMap<_, _>>();

            let expected_body_parts = player.part_addresses.keys().filter(|name| body_part(name)).count();
            let mut rendered_body_parts = 0;
            let mut player_meshes = Vec::new();

            for (name, address) in &player.part_addresses {

                let Some(part_asset) = self.mapped_part(player, name, *address) else {
                    continue;
                };
                let Some(pose) = self.poses.get(address).copied() else {
                    continue;
                };
                let Some(size) = player.part_sizes.get(name).copied() else {
                    continue;
                };

                mapped_parts += 1;
                transformed_parts += 1;
                let mesh = match part_asset {
                    PartAsset::Mesh { id, fit } => {
                        if let Some(asset) = self.assets.get(&id) {

                            ready_parts += 1;
                            skinned_part(asset, pose.position, pose.rotation, size, fit, &live_pose, settings)

                        } else {
                            continue;
                        }
                    }
                };
                let Some(mesh) = mesh else {
                    continue;
                };

                if body_part(name) {
                    rendered_body_parts += 1;
                }
                mesh_parts += 1;
                player_meshes.push(mesh);

            }
            if expected_body_parts > 0 && rendered_body_parts == expected_body_parts {

                if capture_preview {
                    preview_avatars.push(EspPreviewAvatarCapture {
                        user_id: player.user_id,
                        username: player.name.clone(),
                        health: player.health,
                        max_health: player.max_health,
                        distance,
                        weapon: player.equipped_tool.clone(),
                        forward: preview_forward(&live_pose),
                        meshes: Arc::from(player_meshes.clone()),
                    });
                }
                avatars.extend(player_meshes);
                exact_players.insert(player.key);

            }

        }
        if capture_preview {
            crate::shared::esp_preview_scene::capture(preview_avatars);
        }

        let parts = avatars.len();
        self.last_scan = match () {

            _ if eligible_players == 0 => "build_no_eligible_players",
            _ if mapped_parts == 0 => "build_no_mapped_parts",
            _ if ready_parts == 0 => "build_assets_not_ready",
            _ if transformed_parts == 0 => "build_transform_missing",
            _ if avatars.is_empty() => "build_avatar_empty",
            _ => "build_exact_ready",

        };

        let scene = (!avatars.is_empty()).then(|| ExactScene {
            view_projection,
            depth_meshes: self.depth.clone(),
            avatars: Arc::from(avatars),
        });
        ExactSceneBuild {
            scene,
            players: exact_players,

            parts,
            mesh_parts,
            block_parts,

            pending: self.requested.len(),
            assets: self.assets.len(),
            failed: self.retry_at.len(),
            mapped: self.part_assets.values().filter(|entry| entry.0.is_some()).count(),

            scan_status: self.last_scan,
            asset_error: self.last_error.clone(),
        }

    }
}
