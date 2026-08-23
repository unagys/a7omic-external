impl PlayerModsEngine {
    pub fn state(&self) -> PlayerModsStateDto {
        self.state.clone()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        process: &TargetProcess,
        workspace: usize,
        local_player: usize,
        settings: &PlayerModsSettings,
        foreground: bool,
        keys: MovementKeys,
        now: Instant,
    ) -> PlayerModsStateDto {
        self.state = PlayerModsStateDto {
            status: if foreground {
                "ready".to_string()
            } else {
                "background".to_string()
            },
            foreground,
            updated_at_ms: unix_ms(),
            ..Default::default()
        };
        if !foreground {
            self.restore_disabled(process, settings);
            if self.state.last_error.is_some() {
                self.state.status = "restore_error".to_string();
            } else if self.state.writes > 0 {
                self.state.status = "restored".to_string();
            }
            return self.state();
        }
        let needs_update = settings.walkspeed_enabled
            || settings.jump_power_enabled
            || settings.camera_fov_enabled
            || settings.noclip_enabled
            || settings.fly_enabled
            || settings.spinbot_enabled
            || self.previous_walkspeed
            || self.previous_jump_power
            || self.previous_fov
            || self.previous_noclip
            || self.previous_spinbot;
        if !needs_update {
            self.state.status = "idle".to_string();
            return self.state();
        }

        let resolved = resolve(process, workspace, local_player);
        let Ok(addresses) = resolved else {
            self.state.status = "unavailable".to_string();
            self.state.last_error = resolved.err();
            return self.state();
        };
        self.last_humanoid = addresses.humanoid;
        self.last_camera = addresses.camera;
        if self.last_root_primitive != 0 && self.last_root_primitive != addresses.root_primitive {
            self.spin_initial = None;
            self.spin_started = None;
        }
        self.last_root_primitive = addresses.root_primitive;

        if settings.walkspeed_enabled || self.previous_walkspeed {
            let value = if settings.walkspeed_enabled {
                settings.walkspeed.round()
            } else {
                __DEFAULT_WALKSPEED
            };
            let primary = self.write(
                process,
                addresses.humanoid + offsets::humanoid::WALKSPEED,
                &value,
            );
            let check = self.write(
                process,
                addresses.humanoid + offsets::humanoid::WALKSPEED_CHECK,
                &value,
            );
            self.state.walkspeed_applied = settings.walkspeed_enabled && primary && check;
            self.previous_walkspeed = settings.walkspeed_enabled || !primary || !check;
        }
        if settings.jump_power_enabled || self.previous_jump_power {
            let value = if settings.jump_power_enabled {
                settings.jump_power.round()
            } else {
                __DEFAULT_JUMP_POWER
            };
            let applied = self.write(
                process,
                addresses.humanoid + offsets::humanoid::JUMP_POWER,
                &value,
            );
            self.state.jump_power_applied = settings.jump_power_enabled && applied;
            self.previous_jump_power = settings.jump_power_enabled || !applied;
        }
        if settings.camera_fov_enabled || self.previous_fov {
            let degrees = if settings.camera_fov_enabled {
                settings.camera_fov_degrees.round()
            } else {
                __DEFAULT_FOV_DEGREES
            };
            let applied = self.write(
                process,
                addresses.camera + offsets::camera::FIELD_OF_VIEW,
                &degrees.to_radians(),
            );
            self.state.camera_fov_applied = settings.camera_fov_enabled && applied;
            self.previous_fov = settings.camera_fov_enabled || !applied;
        }

        if settings.noclip_enabled {
            self.state.noclip_applied = self.apply_noclip(process, addresses.character);
            self.previous_noclip = true;
        } else if self.previous_noclip {
            self.previous_noclip = !self.restore_collision(process);
        }

        if settings.fly_enabled {
            match process.read::<Mat3>(addresses.camera + offsets::camera::ROTATION) {
                Ok(camera) => {
                    let velocity = calculate_fly_velocity(camera, keys, settings.fly_speed);
                    self.state.fly_applied = self.write(
                        process,
                        addresses.root_primitive + offsets::primitive::ASSEMBLY_LINEAR_VELOCITY,
                        &velocity,
                    );
                }
                Err(error) => self.fail(error.to_string()),
            }
        }

        if settings.spinbot_enabled {
            if !self.previous_spinbot || self.spin_initial.is_none() {
                match process.read::<Mat3>(addresses.root_primitive + offsets::primitive::ROTATION)
                {
                    Ok(rotation) => {
                        self.spin_initial = Some(rotation);
                        self.spin_started = Some(now);
                    }
                    Err(error) => self.fail(error.to_string()),
                }
            }
            if let (Some(initial), Some(started)) = (self.spin_initial, self.spin_started) {
                let angle =
                    now.saturating_duration_since(started).as_secs_f32() * settings.spinbot_speed;
                let next = rotate_yaw(initial, angle);
                self.state.spinbot_applied = self.write(
                    process,
                    addresses.root_primitive + offsets::primitive::ROTATION,
                    &next,
                );
            }
            self.previous_spinbot = true;
        } else {
            self.spin_initial = None;
            self.spin_started = None;
            self.previous_spinbot = false;
        }

        if self.state.last_error.is_some() {
            self.state.status = "error".to_string();
        } else if settings.walkspeed_enabled
            || settings.jump_power_enabled
            || settings.camera_fov_enabled
            || settings.noclip_enabled
            || settings.fly_enabled
            || settings.spinbot_enabled
        {
            self.state.status = "applied".to_string();
        }
        self.state()
    }

    fn restore_disabled(&mut self, process: &TargetProcess, settings: &PlayerModsSettings) {
        if !settings.walkspeed_enabled && self.previous_walkspeed && self.last_humanoid != 0 {
            let primary = self.write(
                process,
                self.last_humanoid + offsets::humanoid::WALKSPEED,
                &__DEFAULT_WALKSPEED,
            );
            let check = self.write(
                process,
                self.last_humanoid + offsets::humanoid::WALKSPEED_CHECK,
                &__DEFAULT_WALKSPEED,
            );
            self.previous_walkspeed = !primary || !check;
        }
        if !settings.jump_power_enabled && self.previous_jump_power && self.last_humanoid != 0 {
            let restored = self.write(
                process,
                self.last_humanoid + offsets::humanoid::JUMP_POWER,
                &__DEFAULT_JUMP_POWER,
            );
            self.previous_jump_power = !restored;
        }
        if !settings.camera_fov_enabled && self.previous_fov && self.last_camera != 0 {
            let restored = self.write(
                process,
                self.last_camera + offsets::camera::FIELD_OF_VIEW,
                &__DEFAULT_FOV_DEGREES.to_radians(),
            );
            self.previous_fov = !restored;
        }
        if !settings.noclip_enabled && self.previous_noclip {
            self.previous_noclip = !self.restore_collision(process);
        }
        if !settings.spinbot_enabled {
            self.spin_initial = None;
            self.spin_started = None;
            self.previous_spinbot = false;
        }
    }

    pub fn restore(&mut self, process: &dyn ProcessMemory) -> PlayerModsStateDto {
        self.state = PlayerModsStateDto {
            status: "restoring".to_string(),
            foreground: true,
            updated_at_ms: unix_ms(),
            ..Default::default()
        };
        if self.last_humanoid != 0 && self.previous_walkspeed {
            self.write(
                process,
                self.last_humanoid + offsets::humanoid::WALKSPEED,
                &__DEFAULT_WALKSPEED,
            );
            self.write(
                process,
                self.last_humanoid + offsets::humanoid::WALKSPEED_CHECK,
                &__DEFAULT_WALKSPEED,
            );
        }
        if self.last_humanoid != 0 && self.previous_jump_power {
            self.write(
                process,
                self.last_humanoid + offsets::humanoid::JUMP_POWER,
                &__DEFAULT_JUMP_POWER,
            );
        }
        if self.last_camera != 0 && self.previous_fov {
            self.write(
                process,
                self.last_camera + offsets::camera::FIELD_OF_VIEW,
                &__DEFAULT_FOV_DEGREES.to_radians(),
            );
        }
        self.restore_collision(process);
        let writes = self.state.writes;
        let last_error = self.state.last_error.clone();
        *self = Self::default();
        self.state.status = if last_error.is_some() {
            "restore_error".to_string()
        } else {
            "restored".to_string()
        };
        self.state.writes = writes;
        self.state.last_error = last_error;
        self.state.updated_at_ms = unix_ms();
        self.state()
    }

    fn apply_noclip(&mut self, process: &TargetProcess, character: usize) -> bool {
        let parts = Instance::new(process, character)
            .descendants(192, 4)
            .unwrap_or_default();
        let mut all_written = true;
        let mut wrote_any = false;
        for (part, _) in parts {
            let primitive = match part.primitive() {
                Ok(Some(primitive)) => primitive,
                Ok(None) => continue,
                Err(error) => {
                    self.fail(error.to_string());
                    all_written = false;
                    continue;
                }
            };
            let address = primitive + offsets::primitive::FLAGS;
            let flags = match process.read::<u8>(address) {
                Ok(flags) => flags,
                Err(error) => {
                    self.fail(error.to_string());
                    all_written = false;
                    continue;
                }
            };
            self.collision_originals.entry(address).or_insert(flags);
            let next = flags & !(offsets::primitive_flags::CAN_COLLIDE as u8);
            wrote_any = true;
            all_written &= self.write(process, address, &next);
        }
        if !wrote_any && self.state.last_error.is_none() {
            self.fail("no writable character primitives were found".to_string());
        }
        wrote_any && all_written
    }

    fn restore_collision(&mut self, process: &dyn ProcessMemory) -> bool {
        let originals = std::mem::take(&mut self.collision_originals);
        let mut remaining = HashMap::new();
        for (address, flags) in originals {
            if !self.write(process, address, &flags) {
                remaining.insert(address, flags);
            }
        }
        let restored = remaining.is_empty();
        self.collision_originals = remaining;
        restored
    }

    fn write<T: bytemuck::Pod>(
        &mut self,
        process: &dyn ProcessMemory,
        address: usize,
        value: &T,
    ) -> bool {
        match write_value(process, address, value) {
            Ok(()) => {
                self.state.writes = self.state.writes.saturating_add(1);
                true
            }
            Err(error) => {
                self.fail(error.to_string());
                false
            }
        }
    }

    fn fail(&mut self, error: String) {
        if self.state.last_error.is_none() {
            self.state.last_error = Some(error);
        }
    }
}
use super::*;
