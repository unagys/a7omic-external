use super::*;

impl ExactSceneCache {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_with_outline_colors(
        &mut self,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        view_projection: Mat4,
        geometry: &[VisibilityObb],
        geometry_generation: u64,
        settings: &UniversalEspSettings,
        outline_colors: Option<&[(crate::services::players::PlayerKey, [u8; 4], ExactMeshStyle)]>,
    ) -> ExactSceneBuild {
        preview::capture(self, local_preview, settings);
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
                mapped: self
                    .part_assets
                    .values()
                    .filter(|entry| entry.0.is_some())
                    .count(),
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
        let mut block_parts = 0;
        for player in players.iter().filter(|player| eligible(player, settings)) {
            eligible_players += 1;
            let live_pose = player
                .part_addresses
                .iter()
                .filter_map(|(name, address)| {
                    let pose = self.poses.get(address).copied()?;
                    Some((name.clone(), (pose.position, pose.rotation)))
                })
                .collect::<HashMap<_, _>>();
            let expected_body_parts = player
                .part_addresses
                .keys()
                .filter(|name| body_part(name))
                .count();
            let mut rendered_body_parts = 0;
            let mut rendered_parts = 0;
            let mut player_meshes = Vec::new();
            for (name, address) in &player.part_addresses {
                let Some(part_asset) = self.part_assets.get(address).and_then(|entry| entry.0)
                else {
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
                if !avatar_part(name) {
                    continue;
                }
                let mesh = match ready_part(part_asset, &self.assets) {
                    Some(ReadyPart::Mesh(asset, fit)) => {
                        ready_parts += 1;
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
                    Some(ReadyPart::Native(shape)) => {
                        ready_parts += 1;
                        block_parts += 1;
                        native_part(shape, pose.position, pose.rotation, size, settings)
                    }
                    None => continue,
                };
                let Some(mesh) = mesh else {
                    continue;
                };
                if body_part(name) {
                    rendered_body_parts += 1;
                }
                rendered_parts += 1;
                mesh_parts += 1;
                player_meshes.push(mesh);
            }
            if avatar_ready(expected_body_parts, rendered_body_parts, rendered_parts) {
                if let Some((color, style)) = outline_colors.and_then(|colors| {
                    colors
                        .iter()
                        .find_map(|(key, color, style)| (*key == player.key).then_some((*color, *style)))
                }) {
                    for mesh in &mut player_meshes {
                        mesh.occluded_color = color;
                        mesh.style = style;
                    }
                }
                avatars.extend(player_meshes);
                exact_players.insert(player.key);
            }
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
            mapped: self
                .part_assets
                .values()
                .filter(|entry| entry.0.is_some())
                .count(),
            scan_status: self.last_scan,
            asset_error: self.last_error.clone(),
        }
    }

    pub(super) fn poll_assets(&mut self) {
        while let Ok(result) = self.result.try_recv() {
            self.requested.remove(&result.id);
            match result.mesh {
                Ok(mesh) => {
                    self.retry_at.remove(&result.id);
                    self.depth_vertices.insert(
                        result.id,
                        Arc::from(
                            mesh.vertices
                                .iter()
                                .map(|vertex| Vec3 {
                                    x: vertex.position[0],
                                    y: vertex.position[1],
                                    z: vertex.position[2],
                                })
                                .collect::<Vec<_>>(),
                        ),
                    );
                    self.assets.insert(result.id, mesh);
                    self.asset_generation = self.asset_generation.wrapping_add(1).max(1);
                }
                Err(error) => {
                    self.last_error = error;
                    self.retry_at
                        .insert(result.id, Instant::now() + __RETRY_DELAY);
                }
            }
        }
    }

    pub(super) fn poll_pose(&mut self) {
        while let Ok(result) = self.pose_result.try_recv() {
            self.pose_pending = false;
            self.poses = result.poses;
        }
    }

    pub(super) fn request_pose(
        &mut self,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        settings: &UniversalEspSettings,
    ) {
        if !self.pose_bound || self.pose_pending {
            return;
        }
        let addresses = tracked_players(players, local_preview, settings)
            .flat_map(|player| player.part_addresses.values().copied())
            .collect::<HashSet<_>>();
        if addresses.is_empty() {
            self.poses.clear();
            return;
        }
        if self
            .pose_request
            .try_send(PoseRequest::Scan(Arc::from(
                addresses.into_iter().collect::<Vec<_>>(),
            )))
            .is_ok()
        {
            self.pose_pending = true;
        }
    }

    pub(super) fn refresh_one_part(
        &mut self,
        process: &TargetProcess,
        players: &[PlayerData],
        local_preview: Option<&PlayerData>,
        settings: &UniversalEspSettings,
    ) {
        let now = Instant::now();
        let active = tracked_players(players, local_preview, settings)
            .flat_map(|player| player.part_addresses.values().copied())
            .collect::<HashSet<_>>();
        self.part_assets
            .retain(|address, _| active.contains(address));
        let due = tracked_players(players, local_preview, settings).find_map(|player| {
            player.part_addresses.iter().find_map(|(name, address)| {
                self.part_assets
                    .get(address)
                    .is_none_or(|(_, checked)| now.duration_since(*checked) >= __RESCAN_DELAY)
                    .then(|| (player.character_address, name.clone(), *address))
            })
        });
        let Some((character, name, address)) = due else {
            return;
        };
        let (asset, status) = part_asset_id(process, character, &name, address);
        self.last_scan = status;
        self.part_assets.insert(address, (asset, now));
        let Some(asset) = asset else {
            return;
        };
        let Some(id) = asset.id() else {
            return;
        };
        if self.assets.contains_key(&id)
            || self.requested.contains(&id)
            || self.retry_at.get(&id).is_some_and(|retry| now < *retry)
        {
            return;
        }
        if self
            .request
            .send(AssetRequest::Load { id, character })
            .is_ok()
        {
            self.requested.insert(id);
        }
    }

    pub(super) fn refresh_depth(&mut self, geometry: &[VisibilityObb], generation: u64) {
        if self.depth_generation == generation {
            return;
        }
        self.depth_generation = generation;
        self.depth = depth_mesh(geometry)
            .map(|mesh| Arc::from([mesh]))
            .unwrap_or_else(|| Arc::from([]));
    }
}

fn avatar_ready(
    expected_body_parts: usize,
    rendered_body_parts: usize,
    rendered_parts: usize,
) -> bool {
    expected_body_parts > 0
        && rendered_body_parts == expected_body_parts
        && rendered_parts >= rendered_body_parts
}

#[cfg(test)]
mod tests {
    use super::avatar_ready;

    #[test]
    fn complete_body_renders_while_optional_accessories_are_still_loading() {
        assert!(avatar_ready(15, 15, 15));
        assert!(avatar_ready(15, 15, 17));
    }

    #[test]
    fn incomplete_body_never_becomes_a_boxy_partial_avatar() {
        assert!(!avatar_ready(15, 14, 20));
        assert!(!avatar_ready(0, 0, 2));
    }
}
