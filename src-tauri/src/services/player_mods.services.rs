use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess, write_value};
use crate::sdk::Instance;
use crate::settings::{PlayerJump, PlayerModsSettings};
use crate::shared::shared_math::{Mat3, Vec3};
use crate::shared::time::unix_ms;

const __verify_interval: Duration = Duration::from_millis(500);
const __anti_fling_linear_speed: f32 = 350.0;
const __anti_fling_angular_speed: f32 = 80.0;
const __anti_fling_settle_speed: f32 = 1.0;

mod fall_guard {
    use std::time::{Duration, Instant};

    use crate::offsets;
    use crate::process::{ProcessMemory, read_value};
    use crate::shared::shared_math::Vec3;

    use super::*;

    const __fall_speed: f32 = -35.0;
    const __landing_guard: Duration = Duration::from_millis(900);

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
                addresses.root_primitive + offsets::primitive::__assembly_linear_velocity,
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
            let health_address = addresses.humanoid + offsets::humanoid::__health;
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
            if vertical_speed <= __fall_speed {
                self.health = Some(self.health.map_or(health, |current| current.max(health)));
                self.until = Some(now + __landing_guard);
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
}

#[path = "player_mods.tests.rs"]
#[cfg(test)]
mod player_mod_tests;

mod player_mods_engine {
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
                self.infinite_jump_key_down = false;
                self.restore(process);
                self.state.foreground = false;
                self.state.requested_jump = requested_jump;
                return self.state();
            }
            let needs_update = settings.walkspeed_enabled
                || settings.jump != PlayerJump::Disabled
                || settings.infinite_jump_enabled
                || settings.anti_fling_enabled
                || settings.clear_stun
                || settings.fall_guard_enabled
                || settings.camera_fov_enabled
                || settings.noclip_enabled
                || settings.fly_enabled
                || settings.float_enabled
                || settings.spinbot_enabled
                || self.previous_walkspeed
                || self.previous_jump != PlayerJump::Disabled
                || self.last_settings.infinite_jump_enabled
                || self.last_settings.anti_fling_enabled
                || self.previous_stun
                || self.previous_fall_guard
                || self.previous_fov
                || self.previous_fly
                || self.float_anchor.is_some()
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
                    root_part: self.last_root_part,
                    camera: self.last_camera,
                }
            };
            let character_changed =
                self.last_character != 0 && self.last_character != addresses.character;
            if character_changed {
                self.collision_originals.clear();
                self.previous_noclip = false;
                self.infinite_jump_key_down = false;
            }
            self.last_character = addresses.character;
            self.last_humanoid = addresses.humanoid;
            self.last_camera = addresses.camera;
            let root_changed = self.last_root_primitive != 0
                && self.last_root_primitive != addresses.root_primitive
                || self.last_root_part != 0 && self.last_root_part != addresses.root_part;
            if root_changed {
                self.spin_initial = None;
                self.spin_started = None;
            }
            if character_changed || root_changed {
                self.reset_fall_guard();
                self.float_anchor = None;
            }
            self.last_root_primitive = addresses.root_primitive;
            self.last_root_part = addresses.root_part;

            self.update_static(process, &addresses, settings, demand.static_due);
            self.update_fall_guard(process, &addresses, settings.fall_guard_enabled, now);
            self.update_infinite_jump(process, &addresses, settings.infinite_jump_enabled, keys.up);
            self.update_anti_fling(process, &addresses, settings.anti_fling_enabled);

            if settings.noclip_enabled && (demand.noclip_due || character_changed) {
                self.state.noclip_applied = self.apply_noclip(process, addresses.character);
                self.previous_noclip = true;
            } else if settings.noclip_enabled {
                self.state.noclip_applied = self.previous_noclip;
            } else if self.previous_noclip {
                self.previous_noclip = !self.restore_collision(process);
            }

            if settings.fly_enabled {
                match process.read::<Mat3>(addresses.camera + offsets::camera::__rotation) {
                    Ok(camera) => {
                        let velocity = calculate_fly_velocity(camera, keys, settings.fly_speed);
                        let result = self.fly_velocity.apply(
                            process,
                            addresses.root_primitive
                                + offsets::primitive::__assembly_linear_velocity,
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

            self.update_float(
                process,
                local_player,
                &addresses,
                settings.float_enabled && !settings.fly_enabled,
                settings.float_height,
            );

            if settings.spinbot_enabled {
                if !self.previous_spinbot || self.spin_initial.is_none() {
                    match process
                        .read::<Mat3>(addresses.root_primitive + offsets::primitive::__rotation)
                    {
                        Ok(rotation) => {
                            self.spin_initial = Some(rotation);
                            self.spin_started = Some(now);
                        }
                        Err(error) => self.fail(error.to_string()),
                    }
                }
                if let (Some(initial), Some(started)) = (self.spin_initial, self.spin_started) {
                    let angle = now.saturating_duration_since(started).as_secs_f32()
                        * settings.spinbot_speed;
                    let next = rotate_yaw(initial, angle);
                    let result = self.spin_rotation.apply(
                        process,
                        addresses.root_primitive + offsets::primitive::__rotation,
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
                || settings.infinite_jump_enabled
                || settings.anti_fling_enabled
                || settings.clear_stun
                || settings.fall_guard_enabled
                || settings.camera_fov_enabled
                || settings.noclip_enabled
                || settings.fly_enabled
                || settings.float_enabled
                || settings.spinbot_enabled
            {
                self.state.status = "applied".to_string();
            }
            self.last_settings = settings.clone();
            self.state()
        }

        pub fn restore(&mut self, process: &dyn ProcessMemory) -> PlayerModsStateDto {
            self.infinite_jump_key_down = false;
            self.float_anchor = None;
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
                let address = primitive + offsets::primitive::__flags;
                let flags = match process.read::<u8>(address) {
                    Ok(flags) => flags,
                    Err(_) => continue,
                };
                self.collision_originals.entry(address).or_insert(flags);
                let next = flags & !(offsets::primitive_flags::__can_collide as u8);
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

        pub(super) fn update_float(
            &mut self,
            process: &dyn ProcessMemory,
            local_player: usize,
            addresses: &PlayerAddresses,
            enabled: bool,
            height: f32,
        ) {
            self.state.float_applied = false;
            if !enabled {
                self.float_anchor = None;
                return;
            }
            let result = (|| {
                let read_pointer = |address| {
                    crate::process::read_value::<usize>(process, address)
                        .map_err(|error| error.to_string())
                };
                if read_pointer(local_player + offsets::player::__model_instance)?
                    != addresses.character
                    || read_pointer(addresses.root_part + offsets::instance::__parent)?
                        != addresses.character
                    || read_pointer(addresses.root_part + offsets::base_part::__primitive)?
                        != addresses.root_primitive
                {
                    self.float_anchor = None;
                    return Err("float character or root changed".to_string());
                }
                let position_address = addresses.root_primitive + offsets::primitive::__position;
                let velocity_address =
                    addresses.root_primitive + offsets::primitive::__assembly_linear_velocity;
                let position = crate::process::read_value::<Vec3>(process, position_address)
                    .map_err(|error| error.to_string())?;
                let velocity = crate::process::read_value::<Vec3>(process, velocity_address)
                    .map_err(|error| error.to_string())?;
                let anchor = self.float_anchor.unwrap_or(position.y);
                let next = float_position(position, anchor, height)?;
                if !velocity_valid(velocity) {
                    return Err("float velocity is invalid".to_string());
                }
                self.float_anchor = Some(anchor);
                // keep horizontal physics and stop supplying vertical force when disabled.
                let vertical = Vec3 { y: 0.0, ..velocity };
                if !self.write(process, position_address, &next)
                    || !self.write(process, velocity_address, &vertical)
                {
                    return Err("float write failed".to_string());
                }
                let observed = crate::process::read_value::<Vec3>(process, position_address)
                    .map_err(|error| error.to_string())?;
                if !velocity_valid(observed) || (observed.y - next.y).abs() > 0.05 {
                    return Err("float height read-back did not match".to_string());
                }
                let observed = crate::process::read_value::<Vec3>(process, velocity_address)
                    .map_err(|error| error.to_string())?;
                if !velocity_valid(observed) || observed.y.abs() > 0.5 {
                    return Err("float vertical velocity did not settle".to_string());
                }
                Ok(())
            })();
            match result {
                Ok(()) => self.state.float_applied = true,
                Err(error) => {
                    self.last_root_primitive = 0;
                    self.fail(error);
                }
            }
        }

        fn update_infinite_jump(
            &mut self,
            process: &TargetProcess,
            addresses: &PlayerAddresses,
            enabled: bool,
            jump_down: bool,
        ) {
            if !enabled {
                self.infinite_jump_key_down = false;
                return;
            }
            self.state.infinite_jump_ready = true;
            let pressed = jump_down && !self.infinite_jump_key_down;
            self.infinite_jump_key_down = jump_down;
            if !pressed {
                return;
            }
            let address = addresses.humanoid + offsets::humanoid::__jump;
            if !self.write(process, address, &1_u8) {
                self.state.infinite_jump_ready = false;
                return;
            }
            match process.read::<u8>(address) {
                Ok(1) => self.state.infinite_jump_pulsed = true,
                Ok(_) => {
                    self.state.infinite_jump_ready = false;
                    self.fail("infinite jump pulse was rejected".to_string());
                }
                Err(error) => {
                    self.state.infinite_jump_ready = false;
                    self.fail(error.to_string());
                }
            }
        }

        fn update_anti_fling(
            &mut self,
            process: &TargetProcess,
            addresses: &PlayerAddresses,
            enabled: bool,
        ) {
            if !enabled {
                return;
            }
            let linear_address =
                addresses.root_primitive + offsets::primitive::__assembly_linear_velocity;
            let angular_address =
                addresses.root_primitive + offsets::primitive::__assembly_angular_velocity;
            let linear = match process.read::<Vec3>(linear_address) {
                Ok(value) if velocity_valid(value) => value,
                Ok(_) => {
                    self.fail("anti-fling linear velocity is invalid".to_string());
                    return;
                }
                Err(error) => {
                    self.fail(error.to_string());
                    return;
                }
            };
            let angular = match process.read::<Vec3>(angular_address) {
                Ok(value) if velocity_valid(value) => value,
                Ok(_) => {
                    self.fail("anti-fling angular velocity is invalid".to_string());
                    return;
                }
                Err(error) => {
                    self.fail(error.to_string());
                    return;
                }
            };
            self.state.anti_fling_ready = true;
            let linear_bad = magnitude(linear) > __anti_fling_linear_speed;
            let angular_bad = magnitude(angular) > __anti_fling_angular_speed;
            if !linear_bad && !angular_bad {
                return;
            }
            let mut applied = true;
            if linear_bad {
                applied &= self.clear_fling_velocity(process, linear_address);
            }
            if angular_bad {
                applied &= self.clear_fling_velocity(process, angular_address);
            }
            self.state.anti_fling_applied = applied;
        }

        fn clear_fling_velocity(&mut self, process: &TargetProcess, address: usize) -> bool {
            if !self.write(process, address, &Vec3::default()) {
                return false;
            }
            match process.read::<Vec3>(address) {
                Ok(value)
                    if velocity_valid(value) && magnitude(value) <= __anti_fling_settle_speed =>
                {
                    true
                }
                Ok(_) => {
                    self.fail("anti-fling velocity read-back did not settle".to_string());
                    false
                }
                Err(error) => {
                    self.fail(error.to_string());
                    false
                }
            }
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
            last_verify.is_none_or(|last| now.saturating_duration_since(last) >= __verify_interval);
        ModDemand {
            static_due: changed || verify,
            noclip_due: (settings.noclip_enabled || previous.noclip_enabled) && (changed || verify),
            dynamic: settings.fall_guard_enabled
                || settings.camera_fov_enabled
                || settings.infinite_jump_enabled
                || settings.anti_fling_enabled
                || settings.fly_enabled
                || settings.float_enabled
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
}

mod player_mods_math {
    use super::*;

    pub(super) struct PlayerAddresses {
        pub(super) character: usize,
        pub(super) humanoid: usize,
        pub(super) root_primitive: usize,
        pub(super) root_part: usize,
        pub(super) camera: usize,
    }

    pub(super) fn resolve(
        process: &TargetProcess,
        workspace: usize,
        local_player: usize,
    ) -> Result<PlayerAddresses, String> {
        let character = Instance::new(process, local_player)
            .model()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "local character is unavailable".to_string())?;
        let humanoid = character
            .find_class("Humanoid")
            .map_err(|error| error.to_string())?
            .or_else(|| character.find_child("Humanoid").ok().flatten())
            .ok_or_else(|| "local humanoid is unavailable".to_string())?;
        let root = character
            .find_child("HumanoidRootPart")
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "local root part is unavailable".to_string())?;
        let root_primitive = root
            .primitive()
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "local root primitive is unavailable".to_string())?;
        let camera = process
            .read::<usize>(workspace + offsets::workspace::__current_camera)
            .map_err(|error| error.to_string())?;
        if camera == 0 {
            return Err("current camera is unavailable".to_string());
        }
        Ok(PlayerAddresses {
            character: character.address,
            humanoid: humanoid.address,
            root_primitive,
            root_part: root.address,
            camera,
        })
    }

    pub fn calculate_fly_velocity(camera: Mat3, keys: MovementKeys, speed: f32) -> Vec3 {
        let right = Vec3 {
            x: camera.data[0],
            y: camera.data[3],
            z: camera.data[6],
        };
        let forward = Vec3 {
            x: -camera.data[2],
            y: -camera.data[5],
            z: -camera.data[8],
        };
        let mut direction = Vec3::default();
        if keys.forward {
            direction = add(direction, forward);
        }
        if keys.backward {
            direction = subtract(direction, forward);
        }
        if keys.left {
            direction = subtract(direction, right);
        }
        if keys.right {
            direction = add(direction, right);
        }
        if keys.up {
            direction.y += 1.0;
        }
        if keys.down {
            direction.y -= 1.0;
        }
        let length = magnitude(direction);
        if length == 0.0 {
            return Vec3 {
                x: 0.0,
                y: 2.6,
                z: 0.0,
            };
        }
        scale(direction, speed / length)
    }

    pub(super) fn float_position(position: Vec3, anchor: f32, height: f32) -> Result<Vec3, String> {
        if !velocity_valid(position)
            || !anchor.is_finite()
            || !height.is_finite()
            || !(-100.0..=100.0).contains(&height)
        {
            return Err("float position or height is invalid".to_string());
        }
        let y = anchor + height;
        if !y.is_finite() {
            return Err("float height overflow".to_string());
        }
        Ok(Vec3 { y, ..position })
    }

    pub fn rotate_yaw(initial: Mat3, angle: f32) -> Mat3 {
        let cosine = angle.cos();
        let sine = angle.sin();
        let mut output = initial;
        for row in 0..3 {
            let base = row * 3;
            let x = initial.data[base];
            let z = initial.data[base + 2];
            output.data[base] = cosine * x - sine * z;
            output.data[base + 2] = sine * x + cosine * z;
        }
        output
    }

    pub(super) fn add(left: Vec3, right: Vec3) -> Vec3 {
        Vec3 {
            x: left.x + right.x,
            y: left.y + right.y,
            z: left.z + right.z,
        }
    }

    pub(super) fn subtract(left: Vec3, right: Vec3) -> Vec3 {
        Vec3 {
            x: left.x - right.x,
            y: left.y - right.y,
            z: left.z - right.z,
        }
    }

    pub(super) fn scale(value: Vec3, amount: f32) -> Vec3 {
        Vec3 {
            x: value.x * amount,
            y: value.y * amount,
            z: value.z * amount,
        }
    }

    pub(super) fn magnitude(value: Vec3) -> f32 {
        (value.x * value.x + value.y * value.y + value.z * value.z).sqrt()
    }

    pub(super) fn velocity_valid(value: Vec3) -> bool {
        [value.x, value.y, value.z].into_iter().all(f32::is_finite)
    }
}

mod player_mods_types {
    #[derive(Clone, Copy, Debug, Default)]
    pub struct MovementKeys {
        pub forward: bool,
        pub backward: bool,
        pub left: bool,
        pub right: bool,
        pub up: bool,
        pub down: bool,
    }

    #[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum PlayerJumpMode {
        #[default]
        Disabled,
        Power,
        Height,
    }

    impl From<PlayerJump> for PlayerJumpMode {
        fn from(jump: PlayerJump) -> Self {
            match jump {
                PlayerJump::Disabled => Self::Disabled,
                PlayerJump::Power(_) => Self::Power,
                PlayerJump::Height(_) => Self::Height,
            }
        }
    }

    #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
    pub struct PlayerModsStateDto {
        pub status: String,
        pub foreground: bool,
        pub requested_jump: PlayerJumpMode,
        pub jump_applied: bool,
        pub walkspeed_applied: bool,
        pub stun_applied: bool,
        pub fall_guard_ready: bool,
        pub jump_power_applied: bool,
        pub infinite_jump_ready: bool,
        pub infinite_jump_pulsed: bool,
        pub anti_fling_ready: bool,
        pub anti_fling_applied: bool,
        pub camera_fov_applied: bool,
        pub noclip_applied: bool,
        pub fly_applied: bool,
        pub float_applied: bool,
        pub spinbot_applied: bool,
        pub writes: u32,
        pub last_error: Option<String>,
        pub updated_at_ms: u64,
    }

    #[derive(Default)]
    pub struct PlayerModsEngine {
        pub(super) previous_walkspeed: bool,
        pub(super) walkspeed_ready: bool,
        pub(super) previous_jump: PlayerJump,
        pub(super) previous_stun: bool,
        pub(super) previous_fall_guard: bool,
        pub(super) previous_fov: bool,
        pub(super) previous_fly: bool,
        pub(super) previous_noclip: bool,
        pub(super) previous_spinbot: bool,
        pub(super) infinite_jump_key_down: bool,
        pub(super) collision_originals: HashMap<usize, u8>,
        pub(super) walkspeed: ValueLease<f32>,
        pub(super) walkspeed_check: ValueLease<f32>,
        pub(super) use_jump_power: ValueLease<u8>,
        pub(super) jump_power: ValueLease<f32>,
        pub(super) jump_height: ValueLease<f32>,
        pub(super) platform_stand: ValueLease<u8>,
        pub(super) auto_rotate: ValueLease<u8>,
        pub(super) fall_guard: FallGuard,
        pub(super) camera_fov: ValueLease<f32>,
        pub(super) fly_velocity: ValueLease<Vec3>,
        pub(super) spin_rotation: ValueLease<Mat3>,
        pub(super) spin_initial: Option<Mat3>,
        pub(super) spin_started: Option<Instant>,
        pub(super) float_anchor: Option<f32>,
        pub(super) last_humanoid: usize,
        pub(super) last_camera: usize,
        pub(super) last_root_primitive: usize,
        pub(super) last_root_part: usize,
        pub(super) last_character: usize,
        pub(super) last_settings: PlayerModsSettings,
        pub(super) last_verify: Option<Instant>,
        pub(super) state: PlayerModsStateDto,
    }
    use std::collections::HashMap;
    use std::time::Instant;

    use serde::{Deserialize, Serialize};

    use crate::services::value_lease::ValueLease;
    use crate::settings::{PlayerJump, PlayerModsSettings};
    use crate::shared::shared_math::{Mat3, Vec3};

    use super::fall_guard::FallGuard;
}

#[path = "player_mods.static.rs"]
mod static_mods;

#[cfg(test)]
use player_mods_engine::{is_noclip_part, mod_demand};
use player_mods_math::*;
pub(crate) use player_mods_types::*;
