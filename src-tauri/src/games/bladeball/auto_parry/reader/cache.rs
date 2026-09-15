impl ReadCache {
    pub(crate) fn reset(&mut self) {
        self.workspace = 0;
        self.balls_folder = None;
        self.alive_folder = None;
        self.ball = None;
        self.player = None;
        self.last_ball_scan = None;
        self.last_player_scan = None;
        self.signals = None;
        self.aerodynamic = AerodynamicState::default();
    }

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
        let name = self
            .player
            .as_ref()
            .filter(|cached| cached.local_player == local_player)
            .map(|cached| cached.name.clone())
            .unwrap_or(player.name().map_err(|error| error.to_string())?);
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
                        .is_some_and(|elapsed| elapsed >= __CACHE_VALIDATION)
            });
            if rebuild {
                self.player = Some(build_player_cache(process, player, model, now)?);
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
                fallback_radius: __FALLBACK_PLAYER_RADIUS,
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
                fallback_radius: __FALLBACK_PLAYER_RADIUS,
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
        let alive = parent
            .zip(cached.alive_parent)
            .is_some_and(|(parent, alive_parent)| parent.address == alive_parent);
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
                    .unwrap_or(__FALLBACK_PLAYER_RADIUS)
                    .clamp(4.0, 10.0),
            }));
        }
        let position = cached
            .root_primitive
            .and_then(|primitive| {
                read_primitive_vec(process, primitive, offsets::primitive::POSITION)
            })
            .or_else(|| {
                cached.parry_primitive.and_then(|primitive| {
                    read_primitive_vec(process, primitive, offsets::primitive::POSITION)
                })
            });
        let collider_rotation = cached.root_primitive.and_then(|primitive| {
            read_value::<Mat3>(process, primitive + offsets::primitive::ROTATION)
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
            fallback_radius: cached
                .collider_size
                .map(half_diagonal)
                .unwrap_or(__FALLBACK_PLAYER_RADIUS)
                .clamp(4.0, 10.0),
        }))
    }

    pub(crate) fn find_alive_model<'a>(
        &mut self,
        process: &'a dyn ProcessIo,
        workspace: usize,
        name: &str,
        now: Instant,
    ) -> Option<(Instance<'a>, usize)> {
        if self.last_player_scan.is_some_and(|last| {
            now.checked_duration_since(last)
                .is_some_and(|elapsed| elapsed < __PLAYER_RECOVERY_SCAN)
        }) {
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

    pub(crate) fn read_ball(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_name: Option<&str>,
        now: Instant,
    ) -> Result<Option<BallState>, String> {
        if workspace == 0 {
            self.reset();
            return Ok(None);
        }
        if self.workspace != workspace {
            self.reset();
            self.workspace = workspace;
        }
        let folder = match self.balls_folder {
            Some(address) => address,
            None => {
                let workspace = Instance::new(process, workspace);
                let Some(folder) = workspace
                    .find_child("Balls")
                    .map_err(|error| error.to_string())?
                else {
                    return Ok(None);
                };
                self.balls_folder = Some(folder.address);
                folder.address
            }
        };

        let mut current = self
            .ball
            .as_mut()
            .and_then(|cached| read_cached_ball(process, cached, now).ok().flatten());
        if current.is_none() {
            self.ball = None;
        }
        let other_target = current.as_ref().is_some_and(|ball| {
            local_name.is_some_and(|name| !ball.target.is_empty() && ball.target != name)
        });
        let should_scan = self.ball.is_none()
            || (other_target
                && self.last_ball_scan.is_none_or(|last| {
                    now.checked_duration_since(last)
                        .is_some_and(|elapsed| elapsed >= __OTHER_TARGET_SCAN)
                }));
        if should_scan {
            self.last_ball_scan = Some(now);
            self.ball = scan_ball(process, folder, local_name, now)?;
            current = self
                .ball
                .as_mut()
                .and_then(|cached| read_cached_ball(process, cached, now).ok().flatten());
        }
        Ok(current)
    }

    pub(crate) fn read_signals(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        model: usize,
        ball: usize,
        local_position: Vec3,
        aerodynamic_enabled: bool,
        now: Instant,
    ) -> SpecialSignals {
        if let Some(cached) = self.signals
            && cached.workspace == workspace
            && cached.model == model
            && cached.ball == ball
            && cached.aerodynamic_enabled == aerodynamic_enabled
            && now
                .checked_duration_since(cached.scanned_at)
                .is_some_and(|elapsed| elapsed < __SIGNAL_SCAN)
        {
            return cached.signals;
        }

        let runtime = find_runtime(process, workspace);
        let tornado = runtime.and_then(|runtime| {
            runtime
                .find_child("Tornado")
                .ok()
                .flatten()
                .map(|instance| instance.address)
        });
        let alive = Instance::new(process, workspace)
            .find_child("Alive")
            .ok()
            .flatten()
            .map(|instance| instance.address);
        self.alive_folder = alive;
        let signals = SpecialSignals {
            singularity: singularity_active(process, model),
            aerodynamic_slash: self.aerodynamic.update(
                process,
                ball,
                tornado,
                aerodynamic_enabled,
                now,
            ),
            phantom: phantom_active(process, runtime),
            pulse: nearest_pulse_active(process, alive, model, local_position),
            ..Default::default()
        };
        self.signals = Some(SignalCache {
            workspace,
            model,
            ball,
            aerodynamic_enabled,
            scanned_at: now,
            signals,
        });
        signals
    }
}
use super::*;
