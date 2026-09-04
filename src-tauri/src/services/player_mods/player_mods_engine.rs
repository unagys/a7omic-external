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
        let previous_state = self.state.clone();
        let demand = mod_demand(settings, &self.last_settings, self.last_verify, now);
        let requested_jump = PlayerJumpMode::from(settings.jump);
        let retain_jump = !demand.static_due
            && previous_state.requested_jump == requested_jump
            && previous_state.jump_applied;
        self.state = PlayerModsStateDto {
            status: if foreground {
                "ready".to_string()
            } else {
                "background".to_string()
            },
            foreground,
            requested_jump,
            jump_applied: retain_jump,
            jump_power_applied: retain_jump && requested_jump == PlayerJumpMode::Power,
            updated_at_ms: unix_ms(),
            ..Default::default()
        };
        if !foreground {
            self.restore(process);
            self.state.foreground = false;
            self.state.requested_jump = requested_jump;
            return self.state();
        }
        let needs_update = settings.walkspeed_enabled
            || settings.jump != PlayerJump::Disabled
            || settings.clear_stun
            || settings.fall_guard_enabled
            || settings.camera_fov_enabled
            || settings.noclip_enabled
            || settings.fly_enabled
            || settings.spinbot_enabled
            || self.previous_walkspeed
            || self.previous_jump != PlayerJump::Disabled
            || self.previous_stun
            || self.previous_fall_guard
            || self.previous_fov
            || self.previous_fly
            || self.previous_noclip
            || self.previous_spinbot;
        if !needs_update {
            self.state.status = "idle".to_string();
            self.last_settings = settings.clone();
            return self.state();
        }

        if !demand.static_due && !demand.noclip_due && !demand.dynamic {
            self.state = previous_state;
            self.state.foreground = true;
            self.state.updated_at_ms = unix_ms();
            return self.state();
        }

        let refresh_addresses = demand.static_due
            || self.last_character == 0
            || self.last_humanoid == 0
            || self.last_camera == 0
            || self.last_root_primitive == 0;
        let addresses = if refresh_addresses {
            let resolved = resolve(process, workspace, local_player);
            let Ok(addresses) = resolved else {
                if settings.fall_guard_enabled || self.previous_fall_guard {
                    self.reset_fall_guard();
                }
                self.state.status = "unavailable".to_string();
                self.state.last_error = resolved.err();
                return self.state();
            };
            self.last_verify = Some(now);
            addresses
        } else {
            PlayerAddresses {
                character: self.last_character,
                humanoid: self.last_humanoid,
                root_primitive: self.last_root_primitive,
                camera: self.last_camera,
            }
        };
        let character_changed =
            self.last_character != 0 && self.last_character != addresses.character;
        if character_changed {
            self.collision_originals.clear();
            self.previous_noclip = false;
        }
        self.last_character = addresses.character;
        self.last_humanoid = addresses.humanoid;
        self.last_camera = addresses.camera;
        let root_changed =
            self.last_root_primitive != 0 && self.last_root_primitive != addresses.root_primitive;
        if root_changed {
            self.spin_initial = None;
            self.spin_started = None;
        }
        if character_changed || root_changed {
            self.reset_fall_guard();
        }
        self.last_root_primitive = addresses.root_primitive;

        self.update_static(process, &addresses, settings, demand.static_due);
        self.update_fall_guard(process, &addresses, settings.fall_guard_enabled, now);

        if settings.noclip_enabled && (demand.noclip_due || character_changed) {
            self.state.noclip_applied = self.apply_noclip(process, addresses.character);
            self.previous_noclip = true;
        } else if settings.noclip_enabled {
            self.state.noclip_applied = self.previous_noclip;
        } else if self.previous_noclip {
            self.previous_noclip = !self.restore_collision(process);
        }

        if settings.fly_enabled {
            match process.read::<Mat3>(addresses.camera + offsets::camera::ROTATION) {
                Ok(camera) => {
                    let velocity = calculate_fly_velocity(camera, keys, settings.fly_speed);
                    let result = self.fly_velocity.apply(
                        process,
                        addresses.root_primitive + offsets::primitive::ASSEMBLY_LINEAR_VELOCITY,
                        velocity,
                    );
                    self.state.fly_applied = self.record(result);
                    self.previous_fly = self.fly_velocity.active();
                }
                Err(error) => self.fail(error.to_string()),
            }
        } else if self.previous_fly {
            let result = self.fly_velocity.restore(process);
            self.record(result);
            self.previous_fly = self.fly_velocity.active();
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
                let result = self.spin_rotation.apply(
                    process,
                    addresses.root_primitive + offsets::primitive::ROTATION,
                    next,
                );
                self.state.spinbot_applied = self.record(result);
            }
            self.previous_spinbot = self.spin_rotation.active();
        } else {
            let result = self.spin_rotation.restore(process);
            self.record(result);
            self.spin_initial = None;
            self.spin_started = None;
            self.previous_spinbot = self.spin_rotation.active();
        }

        if self.state.last_error.is_some() {
            self.state.status = "error".to_string();
        } else if settings.walkspeed_enabled
            || settings.jump != PlayerJump::Disabled
            || settings.clear_stun
            || settings.fall_guard_enabled
            || settings.camera_fov_enabled
            || settings.noclip_enabled
            || settings.fly_enabled
            || settings.spinbot_enabled
        {
            self.state.status = "applied".to_string();
        }
        self.last_settings = settings.clone();
        self.state()
    }

    pub fn restore(&mut self, process: &dyn ProcessMemory) -> PlayerModsStateDto {
        self.state = PlayerModsStateDto {
            status: "restoring".to_string(),
            foreground: true,
            updated_at_ms: unix_ms(),
            ..Default::default()
        };
        let mut restored = self.restore_static(process);
        let fly = self.fly_velocity.restore(process);
        restored &= self.record(fly);
        let spin = self.spin_rotation.restore(process);
        restored &= self.record(spin);
        restored &= self.restore_collision(process);
        let writes = self.state.writes;
        let last_error = self.state.last_error.clone();
        if restored {
            *self = Self::default();
        }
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
            let Ok(class) = part.class() else {
                continue;
            };
            if !is_noclip_part(&class) {
                continue;
            }
            let primitive = match part.primitive() {
                Ok(Some(primitive)) => primitive,
                Ok(None) => continue,
                Err(_) => continue,
            };
            let address = primitive + offsets::primitive::FLAGS;
            let flags = match process.read::<u8>(address) {
                Ok(flags) => flags,
                Err(_) => continue,
            };
            self.collision_originals.entry(address).or_insert(flags);
            let next = flags & !(offsets::primitive_flags::CAN_COLLIDE as u8);
            if self.write(process, address, &next) {
                wrote_any = true;
            } else {
                self.collision_originals.remove(&address);
                all_written = false;
            }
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

    pub(super) fn write<T: bytemuck::Pod>(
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

    pub(super) fn fail(&mut self, error: String) {
        if self.state.last_error.is_none() {
            self.state.last_error = Some(error);
        }
    }
}
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ModDemand {
    pub(super) static_due: bool,
    pub(super) noclip_due: bool,
    pub(super) dynamic: bool,
}

pub(super) fn mod_demand(
    settings: &PlayerModsSettings,
    previous: &PlayerModsSettings,
    last_verify: Option<Instant>,
    now: Instant,
) -> ModDemand {
    let changed = settings != previous;
    let verify =
        last_verify.is_none_or(|last| now.saturating_duration_since(last) >= __VERIFY_INTERVAL);
    ModDemand {
        static_due: changed || verify,
        noclip_due: (settings.noclip_enabled || previous.noclip_enabled) && (changed || verify),
        dynamic: settings.fall_guard_enabled
            || settings.camera_fov_enabled
            || settings.fly_enabled
            || settings.spinbot_enabled,
    }
}

pub(super) fn is_noclip_part(class: &str) -> bool {
    class.ends_with("Part")
        || matches!(
            class,
            "UnionOperation"
                | "NegateOperation"
                | "PartOperation"
                | "SpawnLocation"
                | "Seat"
                | "VehicleSeat"
        )
}
