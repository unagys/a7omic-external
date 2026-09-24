use super::*;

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
            let primary = self.walkspeed.apply(
                process,
                addresses.humanoid + offsets::humanoid::walkspeed(),
                value,
            );
            let check = self.walkspeed_check.apply(
                process,
                addresses.humanoid + offsets::humanoid::walkspeed_check(),
                value,
            );
            self.state.walkspeed_applied = self.record(primary) & self.record(check);
        } else if !settings.walkspeed_enabled && self.previous_walkspeed {
            let primary = self.walkspeed.restore(process);
            let check = self.walkspeed_check.restore(process);
            self.record(primary);
            self.record(check);
        }
        self.previous_walkspeed = self.walkspeed.active() || self.walkspeed_check.active();

        if settings.jump_power_enabled && due {
            let result = self.jump_power.apply(
                process,
                addresses.humanoid + offsets::humanoid::jump_power(),
                settings.jump_power.round(),
            );
            self.state.jump_power_applied = self.record(result);
        } else if !settings.jump_power_enabled && self.previous_jump_power {
            let result = self.jump_power.restore(process);
            self.record(result);
        }
        self.previous_jump_power = self.jump_power.active();

        if settings.camera_fov_enabled && due {
            let result = self.camera_fov.apply(
                process,
                addresses.camera + offsets::camera::field_of_view(),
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
        let walkspeed = self.walkspeed.restore(process);
        let walkspeed_check = self.walkspeed_check.restore(process);
        let jump_power = self.jump_power.restore(process);
        let camera_fov = self.camera_fov.restore(process);
        let restored = self.record(walkspeed)
            & self.record(walkspeed_check)
            & self.record(jump_power)
            & self.record(camera_fov);
        self.previous_walkspeed = self.walkspeed.active() || self.walkspeed_check.active();
        self.previous_jump_power = self.jump_power.active();
        self.previous_fov = self.camera_fov.active();
        restored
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
