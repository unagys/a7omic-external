use super::*;

#[cfg(test)]
mod restoration_tests {
    use super::*;
    use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value, write_value};
    use std::sync::Mutex;

    struct Memory(Mutex<[u8; 64]>);

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            buffer.copy_from_slice(&self.0.lock().unwrap()[address..address + buffer.len()]);
            Ok(())
        }
    }

    impl ProcessWrite for Memory {
        fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
            self.0.lock().unwrap()[address..address + buffer.len()].copy_from_slice(buffer);
            Ok(())
        }
    }

    #[test]
    fn assist_cleanup_preserves_new_game_speed_and_movement_locks() {
        let memory = Memory(Mutex::new([0; 64]));
        let mut engine = PlayerModsEngine::default();
        engine.last_settings.walkspeed_floor = true;
        engine.last_settings.walkspeed = 32.0;
        write_value(&memory, 0, &16_f32).unwrap();
        write_value(&memory, 4, &16_f32).unwrap();
        engine.walkspeed.apply(&memory, 0, 32.0).unwrap();
        engine.walkspeed_check.apply(&memory, 4, 32.0).unwrap();
        engine.platform_stand.apply(&memory, 8, 0).unwrap();
        engine.auto_rotate.apply(&memory, 9, 1).unwrap();
        write_value(&memory, 0, &48_f32).unwrap();
        write_value(&memory, 8, &1_u8).unwrap();
        write_value(&memory, 9, &0_u8).unwrap();
        assert!(engine.restore_static(&memory));
        assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 48.0);
        assert_eq!(read_value::<f32>(&memory, 4).unwrap(), 16.0);
        assert_eq!(read_value::<u8>(&memory, 8).unwrap(), 1);
        assert_eq!(read_value::<u8>(&memory, 9).unwrap(), 0);
        assert!(!engine.walkspeed.active() && !engine.platform_stand.active());
    }
}

fn apply_speed(
    lease: &mut crate::services::value_lease::ValueLease<f32>,
    process: &dyn ProcessMemory,
    address: usize,
    requested: f32,
    floor: bool,
) -> Result<bool, String> {
    if floor {
        let current = crate::process::read_value::<f32>(process, address)
            .map_err(|error| error.to_string())?;
        if !current.is_finite() || current < 0.0 {
            return Err("current walk speed is invalid".into());
        }
        if current > requested {
            // the game supplied a higher speed; do not restore an older slowdown over it.
            lease.commit();
            return Ok(false);
        }
        return lease.ensure(process, address, requested);
    }
    lease.apply(process, address, requested)
}

impl PlayerModsEngine {
    pub(super) fn update_static(
        &mut self,
        process: &dyn ProcessMemory,
        addresses: &PlayerAddresses,
        settings: &PlayerModsSettings,
        due: bool,
    ) {
        if settings.walkspeed_enabled && due {
            let value = settings.walkspeed.round();
            let primary = apply_speed(
                &mut self.walkspeed,
                process,
                addresses.humanoid + offsets::humanoid::__walkspeed,
                value,
                settings.walkspeed_floor,
            );
            let check = apply_speed(
                &mut self.walkspeed_check,
                process,
                addresses.humanoid + offsets::humanoid::__walkspeed_check,
                value,
                settings.walkspeed_floor,
            );
            self.state.walkspeed_applied = self.record(primary) & self.record(check);
            self.walkspeed_ready = self.state.walkspeed_applied;
        } else if settings.walkspeed_enabled {
            self.state.walkspeed_applied = if settings.walkspeed_floor {
                self.walkspeed_ready
            } else {
                self.walkspeed.active() && self.walkspeed_check.active()
            };
        } else if !settings.walkspeed_enabled && self.previous_walkspeed {
            let [primary, check] = self.restore_speed(process);
            self.record(primary);
            self.record(check);
        }
        self.previous_walkspeed = self.walkspeed.active() || self.walkspeed_check.active();
        if !settings.walkspeed_enabled {
            self.walkspeed_ready = false;
        }

        self.update_jump(process, addresses, settings.jump, due);

        if settings.clear_stun && due {
            let platform_stand = self.platform_stand.apply(
                process,
                addresses.humanoid + offsets::humanoid::__platform_stand,
                0,
            );
            let auto_rotate = self.auto_rotate.apply(
                process,
                addresses.humanoid + offsets::humanoid::__auto_rotate,
                1,
            );
            self.state.stun_applied = self.record(platform_stand) & self.record(auto_rotate);
        } else if settings.clear_stun {
            self.state.stun_applied = self.platform_stand.active() && self.auto_rotate.active();
        } else if !settings.clear_stun && self.previous_stun {
            let platform_stand = self.platform_stand.restore_if_value(process, 0);
            let auto_rotate = self.auto_rotate.restore_if_value(process, 1);
            self.record(platform_stand);
            self.record(auto_rotate);
        }
        self.previous_stun = self.platform_stand.active() || self.auto_rotate.active();

        if settings.camera_fov_enabled {
            let result = self.camera_fov.ensure(
                process,
                addresses.camera + offsets::camera::__field_of_view,
                settings.camera_fov_degrees.round().to_radians(),
            );
            self.state.camera_fov_applied = self.record(result);
        } else if !settings.camera_fov_enabled && self.previous_fov {
            let result = self.camera_fov.restore(process);
            self.record(result);
        }
        self.previous_fov = self.camera_fov.active();
    }

    pub(super) fn restore_static(&mut self, process: &dyn ProcessMemory) -> bool {
        self.walkspeed_ready = false;
        let [walkspeed, walkspeed_check] = self.restore_speed(process);
        let mut restored = self.record(walkspeed) & self.record(walkspeed_check);
        restored &= self.restore_jump(process);
        let platform_stand = self.platform_stand.restore_if_value(process, 0);
        let auto_rotate = self.auto_rotate.restore_if_value(process, 1);
        restored &= self.record(platform_stand) & self.record(auto_rotate);
        self.reset_fall_guard();
        let camera_fov = self.camera_fov.restore(process);
        restored &= self.record(camera_fov);
        self.previous_walkspeed = self.walkspeed.active() || self.walkspeed_check.active();
        self.sync_jump_ownership(PlayerJump::Disabled);
        self.previous_stun = self.platform_stand.active() || self.auto_rotate.active();
        self.previous_fov = self.camera_fov.active();
        restored
    }

    fn restore_speed(&mut self, process: &dyn ProcessMemory) -> [Result<bool, String>; 2] {
        if self.last_settings.walkspeed_floor {
            let owned = self.last_settings.walkspeed.round();
            [
                self.walkspeed.restore_if_value(process, owned),
                self.walkspeed_check.restore_if_value(process, owned),
            ]
        } else {
            [
                self.walkspeed.restore(process),
                self.walkspeed_check.restore(process),
            ]
        }
    }

    fn update_jump(
        &mut self,
        process: &dyn ProcessMemory,
        addresses: &PlayerAddresses,
        jump: PlayerJump,
        due: bool,
    ) {
        if due {
            self.state.jump_applied = false;
            self.state.jump_power_applied = false;
        }
        match jump {
            PlayerJump::Disabled if self.previous_jump != PlayerJump::Disabled => {
                self.restore_jump(process);
            }
            PlayerJump::Power(value) if due => {
                self.apply_jump_power(process, addresses, value);
            }
            PlayerJump::Height(value) if due => {
                self.apply_jump_height(process, addresses, value);
            }
            _ => {}
        }
        self.sync_jump_ownership(jump);
    }

    fn apply_jump_power(
        &mut self,
        process: &dyn ProcessMemory,
        addresses: &PlayerAddresses,
        value: f32,
    ) -> bool {
        let height = self.jump_height.restore(process);
        if !self.record(height) {
            return false;
        }
        let power = self.jump_power.apply(
            process,
            addresses.humanoid + offsets::humanoid::__jump_power,
            value.round(),
        );
        if !self.record(power) {
            return false;
        }
        let selector = self.use_jump_power.apply(
            process,
            addresses.humanoid + offsets::humanoid::__use_jump_power,
            1,
        );
        let applied = self.record(selector);
        self.state.jump_applied = applied;
        self.state.jump_power_applied = applied;
        applied
    }

    fn apply_jump_height(
        &mut self,
        process: &dyn ProcessMemory,
        addresses: &PlayerAddresses,
        value: f32,
    ) -> bool {
        let power = self.jump_power.restore(process);
        if !self.record(power) {
            return false;
        }
        let height = self.jump_height.apply(
            process,
            addresses.humanoid + offsets::humanoid::__jump_height,
            value,
        );
        if !self.record(height) {
            return false;
        }
        let selector = self.use_jump_power.apply(
            process,
            addresses.humanoid + offsets::humanoid::__use_jump_power,
            0,
        );
        let applied = self.record(selector);
        self.state.jump_applied = applied;
        applied
    }

    fn restore_jump(&mut self, process: &dyn ProcessMemory) -> bool {
        let power = self.jump_power.restore(process);
        let height = self.jump_height.restore(process);
        let numerics = self.record(power) & self.record(height);
        if !numerics {
            return false;
        }
        let selector = self.use_jump_power.restore(process);
        self.record(selector)
    }

    fn sync_jump_ownership(&mut self, requested: PlayerJump) {
        if self.use_jump_power.active() || self.jump_power.active() || self.jump_height.active() {
            if requested != PlayerJump::Disabled {
                self.previous_jump = requested;
            }
        } else {
            self.previous_jump = PlayerJump::Disabled;
        }
    }

    pub(super) fn record(&mut self, result: Result<bool, String>) -> bool {
        match result {
            Ok(wrote) => {
                if wrote {
                    self.state.writes = self.state.writes.saturating_add(1);
                }
                true
            }
            Err(error) => {
                self.fail(error);
                false
            }
        }
    }
}
