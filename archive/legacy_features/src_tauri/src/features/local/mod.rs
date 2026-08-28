use crate::offsets;
use crate::sdk::Instance;
use crate::settings::AppSettings;

use super::{EngineSession, string_error};

impl EngineSession {
    pub fn tick_local(&mut self, settings: &AppSettings) -> Result<(), String> {
        if !settings.local.speed_enabled {
            self.restore_walk()?;
        }
        if !settings.local.jump_enabled {
            self.restore_jump()?;
        }
        if settings.local.desync_enabled != self.desync_active {
            let value = if settings.local.desync_enabled {
                0.0
            } else {
                5.431_4e-41
            };
            self.process
                .write(
                    self.process.module_base + offsets::desync::PHYSICS_SENDER_MAX_BANDWIDTH_BPS,
                    value,
                )
                .map_err(string_error)?;
            self.desync_active = settings.local.desync_enabled;
        }
        if !settings.local.speed_enabled && !settings.local.jump_enabled {
            return Ok(());
        }

        let humanoid_address = {
            let local = Instance::new(&self.process, self.addresses.local_player);
            let Some(character) = local.model().map_err(string_error)? else {
                return Ok(());
            };
            let Some(humanoid) = character.find_class("Humanoid").map_err(string_error)? else {
                return Ok(());
            };
            humanoid.address
        };

        if settings.local.speed_enabled {
            if self.walk_restore.map(|backup| backup.0) != Some(humanoid_address) {
                let _ = self.restore_walk();
                self.walk_restore = Some((
                    humanoid_address,
                    self.process
                        .read(humanoid_address + offsets::humanoid::WALK_SPEED)
                        .map_err(string_error)?,
                    self.process
                        .read(humanoid_address + offsets::humanoid::WALK_SPEED_CHECK)
                        .map_err(string_error)?,
                ));
            }
            self.process
                .write(
                    humanoid_address + offsets::humanoid::WALK_SPEED,
                    settings.local.walk_speed,
                )
                .map_err(string_error)?;
            self.process
                .write(
                    humanoid_address + offsets::humanoid::WALK_SPEED_CHECK,
                    settings.local.walk_speed,
                )
                .map_err(string_error)?;
        }
        if settings.local.jump_enabled {
            if self.jump_restore.map(|backup| backup.0) != Some(humanoid_address) {
                let _ = self.restore_jump();
                self.jump_restore = Some((
                    humanoid_address,
                    self.process
                        .read(humanoid_address + offsets::humanoid::JUMP_POWER)
                        .map_err(string_error)?,
                ));
            }
            self.process
                .write(
                    humanoid_address + offsets::humanoid::JUMP_POWER,
                    settings.local.jump_power,
                )
                .map_err(string_error)?;
        }
        Ok(())
    }

    pub(super) fn restore_walk(&mut self) -> Result<(), String> {
        let Some((humanoid, speed, check)) = self.walk_restore.take() else {
            return Ok(());
        };
        self.process
            .write(humanoid + offsets::humanoid::WALK_SPEED, speed)
            .and_then(|_| {
                self.process
                    .write(humanoid + offsets::humanoid::WALK_SPEED_CHECK, check)
            })
            .map_err(string_error)
    }

    pub(super) fn restore_jump(&mut self) -> Result<(), String> {
        let Some((humanoid, power)) = self.jump_restore.take() else {
            return Ok(());
        };
        self.process
            .write(humanoid + offsets::humanoid::JUMP_POWER, power)
            .map_err(string_error)
    }
}
