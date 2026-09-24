use std::f32::consts::{PI, TAU};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess, WindowBounds, read_value, write_value};
use crate::services::players::{PlayerKey, PlayerSnapshot as PlayerData};
use crate::settings::UniversalTargetHoveringSettings;
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::render::parse_color;
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};
use crate::shared::time::unix_ms;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct TargetHoveringStateDto {
    pub status: String,
    pub target: Option<String>,
    pub target_key: Option<String>,
    pub destination: Option<Vec3>,
    pub applied: bool,
    pub error: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Default)]
pub(crate) struct TargetHovering {
    target: Option<PlayerKey>,
    target_position: Option<Vec3>,
    angle: f32,
    height: f32,
    last_update: Option<Instant>,
    pub(crate) state: TargetHoveringStateDto,
}

impl TargetHovering {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        process: &TargetProcess,
        local_root: usize,
        local_position: Vec3,
        players: &[PlayerData],
        matrix: Mat4,
        bounds: WindowBounds,
        anchor: Vec2,
        settings: &UniversalTargetHoveringSettings,
        active: bool,
        input_allowed: bool,
        now: Instant,
    ) {
        self.update_with(
            process,
            process.can_write(),
            local_root,
            local_position,
            players,
            matrix,
            bounds,
            anchor,
            settings,
            active,
            input_allowed,
            now,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn update_with(
        &mut self,
        process: &dyn ProcessMemory,
        writable: bool,
        local_root: usize,
        local_position: Vec3,
        players: &[PlayerData],
        matrix: Mat4,
        bounds: WindowBounds,
        anchor: Vec2,
        settings: &UniversalTargetHoveringSettings,
        active: bool,
        input_allowed: bool,
        now: Instant,
    ) {
        let now_ms = unix_ms();

        if !settings.binding.enabled || !active {
            self.release();
            self.state = TargetHoveringStateDto {
                status: if settings.binding.enabled {
                    "ready"
                } else {
                    "disabled"
                }
                .to_string(),
                updated_at_ms: now_ms,
                ..Default::default()
            };
            return;
        }
        if !input_allowed {
            self.fail("input is unavailable", now_ms);
            return;
        }
        if !writable {
            self.fail("Roblox memory is not writable", now_ms);
            return;
        }
        if local_root == 0 || !finite(local_position) {
            self.fail("the local root snapshot is unavailable", now_ms);
            return;
        }

        let target = self
            .target
            .and_then(|key| find_target(players, key, matrix, bounds, settings))
            .or_else(|| closest_target(players, matrix, bounds, anchor, settings));
        let Some(target) = target else {
            self.target = None;
            self.target_position = None;
            self.state = TargetHoveringStateDto {
                status: "no_target".to_string(),
                updated_at_ms: now_ms,
                ..Default::default()
            };
            return;
        };
        let Some(target_position) = target.position.filter(|position| finite(*position)) else {
            self.fail("the selected target position is unavailable", now_ms);
            return;
        };
        if self.target != Some(target.key) {
            self.target = Some(target.key);
            self.angle =
                (local_position.z - target_position.z).atan2(local_position.x - target_position.x);
            if !self.angle.is_finite() {
                self.angle = 0.0;
            }
            self.height = (local_position.y - target_position.y).clamp(-25.0, 25.0);
            self.last_update = Some(now);
        } else if let Some(previous) = self.last_update {
            let elapsed = now
                .saturating_duration_since(previous)
                .as_secs_f32()
                .min(0.05);

            self.angle = (self.angle + settings.speed.to_radians() * elapsed) % TAU;
        }
        self.last_update = Some(now);
        self.target_position = Some(target_position);

        let destination = Vec3 {
            x: target_position.x + self.angle.cos() * settings.radius,
            y: target_position.y + self.height,
            z: target_position.z + self.angle.sin() * settings.radius,
        };
        let result = apply_position(process, local_root, destination);

        self.state = TargetHoveringStateDto {
            status: if result.is_ok() { "applied" } else { "failed" }.to_string(),
            target: Some(target.name.clone()),
            target_key: Some(format!(
                "{}:{}",
                target.key.player_address, target.key.generation
            )),
            destination: Some(destination),
            applied: result.is_ok(),
            error: result.err(),
            updated_at_ms: now_ms,
        };
    }

    fn fail(&mut self, error: &str, now_ms: u64) {
        self.state = TargetHoveringStateDto {
            status: "blocked".to_string(),
            target: self.state.target.clone(),
            target_key: self.state.target_key.clone(),
            error: Some(error.to_string()),
            updated_at_ms: now_ms,
            ..Default::default()
        };
    }

    fn release(&mut self) {
        self.target = None;
        self.target_position = None;
        self.last_update = None;
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn draw(
        &self,
        frame: &mut RenderFrame,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalTargetHoveringSettings,
    ) {
        if !settings.binding.enabled || !settings.display_circle || self.state.status != "applied" {
            return;
        }
        let Some(center) = self.target_position else {
            return;
        };
        let points = (0..64)
            .filter_map(|index| {
                let angle = index as f32 / 64.0 * 2.0 * PI;

                world_to_screen(
                    Vec3 {
                        x: center.x + angle.cos() * settings.radius,
                        y: center.y + self.height,
                        z: center.z + angle.sin() * settings.radius,
                    },
                    matrix,
                    bounds.width as f32,
                    bounds.height as f32,
                )
            })
            .collect::<Vec<_>>();
        if points.len() != 64 {
            return;
        }
        frame.commands.push(DrawCommand::Polygon {
            points,
            color: parse_color(&settings.color),
            filled: false,
            thickness: 1.5,
        });
    }
}

fn eligible(player: &PlayerData, settings: &UniversalTargetHoveringSettings) -> bool {
    !player.control.profile_actor
        && (!settings.team_check || !player.filtered_teammate())
        && (!settings.health_check || player.health.is_finite() && player.health > 0.0)
        && player.position.is_some_and(finite)
}

fn find_target<'a>(
    players: &'a [PlayerData],
    key: PlayerKey,
    matrix: Mat4,
    bounds: WindowBounds,
    settings: &UniversalTargetHoveringSettings,
) -> Option<&'a PlayerData> {
    players.iter().find(|player| {
        player.key == key
            && eligible(player, settings)
            && player.position.is_some_and(|position| {
                world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
                    .is_some()
            })
    })
}

fn closest_target<'a>(
    players: &'a [PlayerData],
    matrix: Mat4,
    bounds: WindowBounds,
    anchor: Vec2,
    settings: &UniversalTargetHoveringSettings,
) -> Option<&'a PlayerData> {
    players
        .iter()
        .filter(|player| eligible(player, settings))
        .filter_map(|player| {
            let screen = world_to_screen(
                player.position?,
                matrix,
                bounds.width as f32,
                bounds.height as f32,
            )?;
            let distance = (screen.x - anchor.x).hypot(screen.y - anchor.y);

            distance.is_finite().then_some((player, distance))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(player, _)| player)
}

fn apply_position(
    process: &dyn ProcessMemory,
    local_root: usize,
    destination: Vec3,
) -> Result<(), String> {
    if !finite(destination) {
        return Err("the target hovering destination is invalid".to_string());
    }
    let primitive_address = local_root
        .checked_add(offsets::base_part::__primitive)
        .ok_or_else(|| "the local root primitive address overflowed".to_string())?;
    let primitive =
        read_value::<usize>(process, primitive_address).map_err(|error| error.to_string())?;
    if !pointer(primitive) {
        return Err("the local root primitive pointer is invalid".to_string());
    }
    let velocity_address = primitive
        .checked_add(offsets::primitive::__assembly_linear_velocity)
        .ok_or_else(|| "the local root velocity address overflowed".to_string())?;
    let position_address = primitive
        .checked_add(offsets::primitive::__position)
        .ok_or_else(|| "the local root position address overflowed".to_string())?;
    let original_velocity = read_vec3(process, velocity_address, "velocity")?;
    let original_position = read_vec3(process, position_address, "position")?;
    let current_primitive =
        read_value::<usize>(process, primitive_address).map_err(|error| error.to_string())?;
    if current_primitive != primitive {
        return Err("the local root primitive changed before target hovering applied".to_string());
    }

    if let Err(error) = write_checked_vec3(process, velocity_address, Vec3::default(), "velocity") {
        return Err(error);
    }
    if let Err(error) = write_checked_vec3(process, position_address, destination, "position") {
        let rollback = rollback_pose(
            process,
            velocity_address,
            original_velocity,
            Vec3::default(),
            position_address,
            original_position,
            destination,
        );

        return Err(with_rollback(error, rollback));
    }
    let current_primitive =
        read_value::<usize>(process, primitive_address).map_err(|error| error.to_string())?;
    if current_primitive != primitive {
        let rollback = rollback_pose(
            process,
            velocity_address,
            original_velocity,
            Vec3::default(),
            position_address,
            original_position,
            destination,
        );

        return Err(with_rollback(
            "the local root primitive changed during target hovering".to_string(),
            rollback,
        ));
    }

    Ok(())
}

fn read_vec3(process: &dyn ProcessMemory, address: usize, field: &str) -> Result<Vec3, String> {
    let value = read_value::<Vec3>(process, address).map_err(|error| error.to_string())?;

    finite(value)
        .then_some(value)
        .ok_or_else(|| format!("the local root {field} is invalid"))
}

fn write_checked_vec3(
    process: &dyn ProcessMemory,
    address: usize,
    requested: Vec3,
    field: &str,
) -> Result<(), String> {
    write_value(process, address, &requested).map_err(|error| error.to_string())?;
    let observed = read_vec3(process, address, field)?;

    if observed.distance(requested) > 0.05 {
        return Err(format!("target hovering {field} read-back did not match"));
    }

    Ok(())
}

fn rollback_pose(
    process: &dyn ProcessMemory,
    velocity_address: usize,
    original_velocity: Vec3,
    requested_velocity: Vec3,
    position_address: usize,
    original_position: Vec3,
    requested_position: Vec3,
) -> Result<(), String> {
    let mut errors = Vec::new();

    rollback_value(
        process,
        position_address,
        original_position,
        requested_position,
        "position",
        &mut errors,
    );
    rollback_value(
        process,
        velocity_address,
        original_velocity,
        requested_velocity,
        "velocity",
        &mut errors,
    );

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn rollback_value(
    process: &dyn ProcessMemory,
    address: usize,
    original: Vec3,
    requested: Vec3,
    field: &str,
    errors: &mut Vec<String>,
) {
    let current = match read_vec3(process, address, field) {
        Ok(current) => current,
        Err(error) => {
            errors.push(error);
            return;
        }
    };
    if current.distance(requested) > 0.05 {
        return;
    }
    if let Err(error) = write_checked_vec3(process, address, original, field) {
        errors.push(error);
    }
}

fn with_rollback(error: String, rollback: Result<(), String>) -> String {
    match rollback {
        Ok(()) => error,
        Err(rollback) => format!("{error}; rollback failed: {rollback}"),
    }
}

fn pointer(value: usize) -> bool {
    (0x1000..0x0000_8000_0000_0000).contains(&value) && value % 8 == 0
}

fn finite(value: Vec3) -> bool {
    [value.x, value.y, value.z].into_iter().all(f32::is_finite)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use bytemuck::Pod;

    use crate::process::{ProcessError, ProcessIo, ProcessWrite};

    use super::*;

    struct Memory {
        bytes: Mutex<Vec<u8>>,
        fail_once_at: AtomicUsize,
    }

    impl Memory {
        fn new(size: usize) -> Self {
            Self {
                bytes: Mutex::new(vec![0; size]),
                fail_once_at: AtomicUsize::new(0),
            }
        }

        fn set<T: Pod>(&self, address: usize, value: T) {
            let bytes = bytemuck::bytes_of(&value);

            self.bytes.lock().unwrap()[address..address + bytes.len()].copy_from_slice(bytes);
        }

        fn fail_once_at(&self, address: usize) {
            self.fail_once_at.store(address, Ordering::Release);
        }
    }

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            let bytes = self.bytes.lock().unwrap();
            let source = bytes.get(address..address + buffer.len()).ok_or(
                ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                },
            )?;

            buffer.copy_from_slice(source);
            Ok(())
        }
    }

    impl ProcessWrite for Memory {
        fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
            if self
                .fail_once_at
                .compare_exchange(address, 0, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                return Err(ProcessError::WriteUnavailable);
            }
            let mut bytes = self.bytes.lock().unwrap();
            let expected = buffer.len();
            let target = bytes.get_mut(address..address + expected).ok_or(
                ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected,
                },
            )?;

            target.copy_from_slice(buffer);
            Ok(())
        }
    }

    #[test]
    fn applies_and_reads_back_the_orbit_destination() {
        let memory = Memory::new(0x2000);
        let part = 0x100;
        let primitive = 0x1000;
        let destination = Vec3 {
            x: 4.0,
            y: 5.0,
            z: 6.0,
        };

        memory.set(part + offsets::base_part::__primitive, primitive);
        memory.set(
            primitive + offsets::primitive::__position,
            Vec3 {
                x: 1.0,
                y: 2.0,
                z: 3.0,
            },
        );
        memory.set(
            primitive + offsets::primitive::__assembly_linear_velocity,
            Vec3 {
                x: 7.0,
                y: 8.0,
                z: 9.0,
            },
        );
        apply_position(&memory, part, destination).unwrap();

        assert_eq!(
            read_value::<Vec3>(&memory, primitive + offsets::primitive::__position).unwrap(),
            destination
        );
        assert_eq!(
            read_value::<Vec3>(
                &memory,
                primitive + offsets::primitive::__assembly_linear_velocity
            )
            .unwrap(),
            Vec3::default()
        );
    }

    #[test]
    fn failed_position_write_rolls_velocity_back() {
        let memory = Memory::new(0x2000);
        let part = 0x100;
        let primitive = 0x1000;
        let original_position = Vec3 {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        };
        let original_velocity = Vec3 {
            x: 7.0,
            y: 8.0,
            z: 9.0,
        };

        memory.set(part + offsets::base_part::__primitive, primitive);
        memory.set(
            primitive + offsets::primitive::__position,
            original_position,
        );
        memory.set(
            primitive + offsets::primitive::__assembly_linear_velocity,
            original_velocity,
        );
        memory.fail_once_at(primitive + offsets::primitive::__position);

        assert!(
            apply_position(
                &memory,
                part,
                Vec3 {
                    x: 4.0,
                    y: 5.0,
                    z: 6.0,
                },
            )
            .is_err()
        );
        assert_eq!(
            read_value::<Vec3>(&memory, primitive + offsets::primitive::__position).unwrap(),
            original_position
        );
        assert_eq!(
            read_value::<Vec3>(
                &memory,
                primitive + offsets::primitive::__assembly_linear_velocity
            )
            .unwrap(),
            original_velocity
        );
    }

    #[test]
    fn closest_target_rejects_the_local_actor_and_teammates() {
        let settings = UniversalTargetHoveringSettings::default();
        let bounds = WindowBounds {
            width: 100,
            height: 100,
            ..Default::default()
        };
        let matrix = Mat4 {
            data: [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -0.1, 0.0, 0.0, 1.0, 0.0,
            ],
        };
        let actor = |address, x, local, teammate| PlayerData {
            key: PlayerKey {
                player_address: address,
                generation: 1,
            },
            position: Some(Vec3 { x, y: 0.0, z: 10.0 }),
            health: 100.0,
            teammate,
            control: crate::services::players::PlayerControlState {
                profile_actor: local,
                ..Default::default()
            },
            ..Default::default()
        };
        let players = [
            actor(1, 0.0, true, false),
            actor(2, 0.1, false, true),
            actor(3, 0.3, false, false),
        ];

        assert_eq!(
            closest_target(
                &players,
                matrix,
                bounds,
                Vec2 { x: 50.0, y: 50.0 },
                &settings
            )
            .unwrap()
            .key
            .player_address,
            3
        );
    }
}
