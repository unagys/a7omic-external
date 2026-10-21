use super::*;

impl ReadCache {
    pub(crate) fn read_player(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        now: Instant,
    ) -> Result<Option<PlayerState>, String> {

        if workspace == 0 || local_player == 0 {

            self.player = None;
            return Ok(None);

        }
        if self.workspace != workspace {

            self.reset();
            self.workspace = workspace;

        }
        let player = Instance::new(process, local_player);
        let name = match self.player.as_ref().filter(|cached| cached.local_player == local_player) {

            Some(cached) => cached.name.clone(),
            None => player.name().map_err(|error| error.to_string())?,

        };
        let direct_model = player.model().ok().flatten();
        let cached_model = self
            .player
            .as_ref()
            .filter(|cached| cached.local_player == local_player)
            .map(|cached| Instance::new(process, cached.model));
        let live_model = direct_model
            .and_then(|model| model_alive_parent(model).map(|parent| (model, parent)))
            .or_else(|| {
                cached_model
                    .and_then(|model| model_alive_parent(model).map(|parent| (model, parent)))
            })
            .or_else(|| self.find_alive_model(process, workspace, &name, now));

        if let Some((model, alive_parent)) = live_model {

            let rebuild = self.player.as_ref().is_none_or(|cached| {
                cached.local_player != local_player
                    || cached.model != model.address
                    || cached.alive_parent != Some(alive_parent)
                    || (cached.root_primitive.is_none() && cached.parry_primitive.is_none())
                    || now
                        .checked_duration_since(cached.validated_at)
                        .is_some_and(|elapsed| elapsed >= cache_validation)
            });
            if rebuild {

                let humanoid = self
                    .player
                    .as_ref()
                    .filter(|cached| {
                        cached.local_player == local_player && cached.model == model.address
                    })
                    .and_then(|cached| cached.humanoid);
                let mut cached = build_player_cache(process, player, model, now)?;
                cached.humanoid = humanoid;
                self.player = Some(cached);

            }

        };

        let Some(cached) = self.player.as_mut() else {
            return Ok(Some(PlayerState {
                name,
                model: 0,
                alive: false,
                position: None,
                collider_size: None,
                collider_rotation: None,
                fallback_radius: fallback_player_radius,
            }));
        };
        if cached.local_player != local_player {

            self.player = None;
            return Ok(Some(PlayerState {
                name,
                model: 0,
                alive: false,
                position: None,
                collider_size: None,
                collider_rotation: None,
                fallback_radius: fallback_player_radius,
            }));

        }
        let model_instance = Instance::new(process, cached.model);
        let parent = model_instance.parent().ok().flatten();
        if cached.alive_parent.is_none()
            && let Some(parent) = parent
            && parent.name().unwrap_or_default() == "Alive"
        {
            cached.alive_parent = Some(parent.address);
        }
        if cached.humanoid.is_none()
            && let Some(reader) = self.parry_reader.as_ref()
        {

            cached.humanoid = reader.humanoid(cached.model);
            reader.request(cached.model);

        }
        let health = cached.humanoid.and_then(|humanoid| {

            let attached = Instance::new(process, humanoid)
                .parent()
                .ok()
                .flatten()
                .is_some_and(|parent| parent.address == cached.model);
            if !attached {

                cached.humanoid = None;
                return None;

            }
            read_value::<f32>(process, humanoid + offsets::humanoid::health()).ok()

        });
        // dead characters can remain in alive while their death effect plays.
        let alive = health.is_some_and(|health| health.is_finite() && health > 0.0)
            && parent.zip(cached.alive_parent).is_some_and(|(parent, alive_parent)| parent.address == alive_parent);
        if !alive {
            return Ok(Some(PlayerState {
                name: cached.name.clone(),
                model: cached.model,
                alive: false,
                position: None,
                collider_size: cached.collider_size,
                collider_rotation: None,
                fallback_radius: cached
                    .collider_size
                    .map(half_diagonal)
                    .unwrap_or(fallback_player_radius)
                    .clamp(4.0, 10.0),
            }));
        }
        let position = cached
            .root_primitive
            .and_then(|primitive| {
                read_primitive_vec(process, primitive, offsets::primitive::position())
            })
            .or_else(|| {
                cached.parry_primitive.and_then(|primitive| {
                    read_primitive_vec(process, primitive, offsets::primitive::position())
                })
            });
        let collider_rotation = cached.root_primitive.and_then(|primitive| {
            read_value::<Mat3>(process, primitive + offsets::primitive::rotation())
                .ok()
                .filter(|value| physics::valid_rotation(*value))
        });
        Ok(Some(PlayerState {
            name: cached.name.clone(),
            model: cached.model,
            alive,
            position,
            collider_size: cached.collider_size,
            collider_rotation,
            fallback_radius: cached.collider_size.map(half_diagonal).unwrap_or(fallback_player_radius).clamp(4.0, 10.0),
        }))

    }

    pub(crate) fn find_alive_model<'a>(
        &mut self,
        process: &'a dyn ProcessIo,
        workspace: usize,
        name: &str,
        now: Instant,
    ) -> Option<(Instance<'a>, usize)> {

        if self
            .last_player_scan
            .is_some_and(|last| {
                now.checked_duration_since(last).is_some_and(|elapsed| elapsed < player_recovery_scan)
            })
        {
            return None;
        }
        self.last_player_scan = Some(now);

        let cached_folder = self.alive_folder.and_then(|address| {

            let folder = Instance::new(process, address);
            let valid = folder.parent().ok().flatten().is_some_and(|parent| {
                parent.address == workspace && folder.name().unwrap_or_default() == "Alive"
            });
            valid.then_some(folder)

        });
        let folder = cached_folder.or_else(|| {
            Instance::new(process, workspace)
                .find_child("Alive")
                .ok()
                .flatten()
        })?;
        self.alive_folder = Some(folder.address);
        let model = folder.find_child(name).ok().flatten()?;
        Some((model, folder.address))

    }
}
