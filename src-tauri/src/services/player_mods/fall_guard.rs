use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessMemory, read_value};
use crate::shared::shared_math::Vec3;

use super::*;

const __FALL_SPEED: f32 = -35.0;
const __LANDING_GUARD: Duration = Duration::from_millis(900);

#[derive(Default)]
pub(super) struct FallGuard {
    health: Option<f32>,
    until: Option<Instant>,
}

impl PlayerModsEngine {
    pub(super) fn update_fall_guard(
        &mut self,
        process: &dyn ProcessMemory,
        addresses: &PlayerAddresses,
        enabled: bool,
        now: Instant,
    ) {
        self.state.fall_guard_ready = false;
        if !enabled {
            self.reset_fall_guard();
            return;
        }
        self.previous_fall_guard = true;

        let velocity = match read_value::<Vec3>(
            process,
            addresses.root_primitive + offsets::primitive::ASSEMBLY_LINEAR_VELOCITY,
        ) {
            Ok(velocity) if velocity.y.is_finite() => velocity,
            Ok(_) => {
                self.reset_fall_guard();
                self.fail("fall guard velocity is invalid".to_string());
                return;
            }
            Err(error) => {
                self.reset_fall_guard();
                self.fail(error.to_string());
                return;
            }
        };
        let health_address = addresses.humanoid + offsets::humanoid::HEALTH;
        let health = match read_value::<f32>(process, health_address) {
            Ok(health) if health.is_finite() && health > 0.0 => health,
            Ok(_) => {
                self.reset_fall_guard();
                self.fail("fall guard health is invalid".to_string());
                return;
            }
            Err(error) => {
                self.reset_fall_guard();
                self.fail(error.to_string());
                return;
            }
        };

        let Some(protected) = self.fall_guard.observe(now, velocity.y, health) else {
            self.state.fall_guard_ready = true;
            return;
        };
        if !self.write(process, health_address, &protected) {
            return;
        }
        match read_value::<f32>(process, health_address) {
            Ok(observed) if observed.is_finite() && observed == protected => {
                self.state.fall_guard_ready = true;
            }
            Ok(_) => self.fail("fall guard health read-back did not match".to_string()),
            Err(error) => self.fail(error.to_string()),
        }
    }

    pub(super) fn reset_fall_guard(&mut self) {
        self.fall_guard.reset();
        self.previous_fall_guard = false;
    }
}

impl FallGuard {
    fn observe(&mut self, now: Instant, vertical_speed: f32, health: f32) -> Option<f32> {
        if vertical_speed <= __FALL_SPEED {
            self.health = Some(self.health.map_or(health, |current| current.max(health)));
            self.until = Some(now + __LANDING_GUARD);
        }
        if self.until.is_none_or(|until| now > until) {
            self.reset();
            return None;
        }
        self.health.filter(|protected| health < *protected)
    }

    fn reset(&mut self) {
        self.health = None;
        self.until = None;
    }
}
