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
                addresses.humanoid + offsets::humanoid::WALKSPEED,
                value,
            );
            let check = self.walkspeed_check.apply(
                process,
                addresses.humanoid + offsets::humanoid::WALKSPEED_CHECK,
                value,
            );
            self.state.walkspeed_applied = self.record(primary) & self.record(check);
        } else if settings.walkspeed_enabled {
            self.state.walkspeed_applied = self.walkspeed.active() && self.walkspeed_check.active();
        } else if !settings.walkspeed_enabled && self.previous_walkspeed {
            let primary = self.walkspeed.restore(process);
            let check = self.walkspeed_check.restore(process);
            self.record(primary);
            self.record(check);
        }
        self.previous_walkspeed = self.walkspeed.active() || self.walkspeed_check.active();

        self.update_jump(process, addresses, settings.jump, due);

        if settings.clear_stun && due {
            let platform_stand = self.platform_stand.apply(
                process,
                addresses.humanoid + offsets::humanoid::PLATFORM_STAND,
                0,
            );
            let auto_rotate = self.auto_rotate.apply(
                process,
                addresses.humanoid + offsets::humanoid::AUTO_ROTATE,
                1,
            );
            self.state.stun_applied = self.record(platform_stand) & self.record(auto_rotate);
        } else if settings.clear_stun {
            self.state.stun_applied = self.platform_stand.active() && self.auto_rotate.active();
        } else if !settings.clear_stun && self.previous_stun {
            let platform_stand = self.platform_stand.restore(process);
            let auto_rotate = self.auto_rotate.restore(process);
            self.record(platform_stand);
            self.record(auto_rotate);
        }
        self.previous_stun = self.platform_stand.active() || self.auto_rotate.active();

        if settings.camera_fov_enabled {
            let result = self.camera_fov.ensure(
                process,
                addresses.camera + offsets::camera::FIELD_OF_VIEW,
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
        let mut restored = self.record(walkspeed) & self.record(walkspeed_check);
        restored &= self.restore_jump(process);
        let platform_stand = self.platform_stand.restore(process);
        let auto_rotate = self.auto_rotate.restore(process);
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
            addresses.humanoid + offsets::humanoid::JUMP_POWER,
            value.round(),
        );
        if !self.record(power) {
            return false;
        }
        let selector = self.use_jump_power.apply(
            process,
            addresses.humanoid + offsets::humanoid::USE_JUMP_POWER,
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
            addresses.humanoid + offsets::humanoid::JUMP_HEIGHT,
            value,
        );
        if !self.record(height) {
            return false;
        }
        let selector = self.use_jump_power.apply(
            process,
            addresses.humanoid + offsets::humanoid::USE_JUMP_POWER,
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
