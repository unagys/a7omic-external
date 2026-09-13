use std::collections::{HashMap, HashSet};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::games::esp::{ProjectedPlayer, hitbox_points};
use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess, WindowBounds, read_value};
use crate::services::players::PlayerSnapshot as PlayerData;
use crate::services::value_lease::ValueLease;
use crate::settings::{UniversalHitboxPart, UniversalHitboxSettings};
use crate::shared::frame::{DrawCommand, RenderFrame};
use crate::shared::render::parse_color;
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};
use crate::shared::time::unix_ms;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct HitboxExtenderStateDto {
    pub status: String,
    pub eligible_players: usize,
    pub applied_parts: usize,
    pub error: Option<String>,
    pub updated_at_ms: u64,
}

struct HitboxLease {
    primitive: usize,
    requested: Vec3,
    size: ValueLease<Vec3>,
}

#[derive(Default)]
pub(crate) struct HitboxExtender {
    entries: HashMap<usize, HitboxLease>,
    pub(crate) state: HitboxExtenderStateDto,
}

impl HitboxExtender {
    pub(crate) fn update(
        &mut self,
        process: &TargetProcess,
        players: &[PlayerData],
        settings: &UniversalHitboxSettings,
        now: Instant,
    ) {
        self.update_with(process, process.can_write(), players, settings, now);
    }

    fn update_with(
        &mut self,
        process: &dyn ProcessMemory,
        writable: bool,
        players: &[PlayerData],
        settings: &UniversalHitboxSettings,
        _now: Instant,
    ) {
        if !settings.enabled {
            let error = self.restore(process).err();

            self.state = HitboxExtenderStateDto {
                status: if error.is_some() {
                    "restore_failed"
                } else {
                    "disabled"
                }
                .to_string(),
                applied_parts: self.entries.len(),
                error,
                updated_at_ms: unix_ms(),
                ..Default::default()
            };
            return;
        }
        if !writable {
            self.state = HitboxExtenderStateDto {
                status: "write_unavailable".to_string(),
                applied_parts: self.entries.len(),
                error: Some("Roblox memory is not writable".to_string()),
                updated_at_ms: unix_ms(),
                ..Default::default()
            };
            return;
        }

        let requested = Vec3 {
            x: settings.size,
            y: settings.size,
            z: settings.size,
        };
        let eligible = players
            .iter()
            .filter(|player| eligible_player(player, settings))
            .collect::<Vec<_>>();
        let mut seen = HashSet::new();
        let mut wanted = HashSet::new();
        let mut errors = Vec::new();

        for player in &eligible {
            for (name, part) in &player.part_addresses {
                if !selected_part(name, settings.part) || *part == 0 || !seen.insert(*part) {
                    continue;
                }
                let primitive = match primitive(process, *part) {
                    Ok(primitive) => primitive,
                    Err(error) => {
                        errors.push(format!("{} {name}: {error}", player.name));
                        continue;
                    }
                };
                if self
                    .entries
                    .get(part)
                    .is_some_and(|entry| entry.primitive != primitive)
                {
                    if let Some(mut stale) = self.entries.remove(part) {
                        stale.size.commit();
                    }
                }
                let entry = self.entries.entry(*part).or_insert_with(|| HitboxLease {
                    primitive,
                    requested,
                    size: ValueLease::default(),
                });
                entry.requested = requested;
                let Some(address) = primitive.checked_add(offsets::primitive::__size) else {
                    errors.push(format!("{} {name}: size address overflowed", player.name));
                    continue;
                };
                match entry.size.ensure(process, address, requested) {
                    Ok(_) => {
                        wanted.insert(*part);
                    }
                    Err(error) => {
                        errors.push(format!("{} {name}: {error}", player.name));
                    }
                }
            }
        }

        let stale = self
            .entries
            .keys()
            .filter(|part| !wanted.contains(part))
            .copied()
            .collect::<Vec<_>>();
        for part in stale {
            if let Some(mut entry) = self.entries.remove(&part)
                && let Err(error) = restore_entry(process, part, &mut entry)
            {
                errors.push(error);
                self.entries.insert(part, entry);
            }
        }

        self.state = HitboxExtenderStateDto {
            status: if !errors.is_empty() {
                "partial"
            } else if self.entries.is_empty() {
                "waiting_for_targets"
            } else {
                "applied"
            }
            .to_string(),
            eligible_players: eligible.len(),
            applied_parts: self.entries.len(),
            error: (!errors.is_empty()).then(|| errors.join("; ")),
            updated_at_ms: unix_ms(),
        };
    }

    pub(crate) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let parts = self.entries.keys().copied().collect::<Vec<_>>();
        let mut errors = Vec::new();

        for part in parts {
            if let Some(mut entry) = self.entries.remove(&part)
                && let Err(error) = restore_entry(process, part, &mut entry)
            {
                errors.push(error);
                self.entries.insert(part, entry);
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    pub(crate) fn draw(
        &self,
        frame: &mut RenderFrame,
        players: &[ProjectedPlayer<'_>],
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalHitboxSettings,
    ) {
        if !settings.enabled || !settings.visualize || self.entries.is_empty() {
            return;
        }
        let color = parse_color(&settings.color);

        for projected in players {
            let player = projected.player;
            if !eligible_player(player, settings) {
                continue;
            }
            for (name, part) in &player.part_addresses {
                if !selected_part(name, settings.part) || !self.entries.contains_key(part) {
                    continue;
                }
                let Some(position) = player.parts.get(name).copied() else {
                    continue;
                };
                let points = hitbox_points(
                    position,
                    Some(Vec3 {
                        x: settings.size,
                        y: settings.size,
                        z: settings.size,
                    }),
                )
                .filter_map(|point| {
                    world_to_screen(point, matrix, bounds.width as f32, bounds.height as f32)
                })
                .collect::<Vec<_>>();
                let Some((min, max)) = screen_bounds(&points) else {
                    continue;
                };
                frame.commands.push(DrawCommand::Rect {
                    min,
                    max,
                    color,
                    thickness: 1.5,
                });
            }
        }
    }
}

fn eligible_player(player: &PlayerData, settings: &UniversalHitboxSettings) -> bool {
    !player.control.profile_actor
        && (!settings.team_check || !player.filtered_teammate())
        && (!settings.health_check || player.health.is_finite() && player.health > 0.0)
}

fn selected_part(name: &str, part: UniversalHitboxPart) -> bool {
    match part {
        UniversalHitboxPart::Head => name == "Head",
        UniversalHitboxPart::HumanoidRootPart => name == "HumanoidRootPart",
        UniversalHitboxPart::All => true,
    }
}

fn primitive(process: &dyn ProcessMemory, part: usize) -> Result<usize, String> {
    let address = part
        .checked_add(offsets::base_part::__primitive)
        .ok_or_else(|| "primitive address overflowed".to_string())?;
    let primitive = read_value::<usize>(process, address).map_err(|error| error.to_string())?;

    pointer(primitive)
        .then_some(primitive)
        .ok_or_else(|| "primitive pointer is invalid".to_string())
}

fn pointer(value: usize) -> bool {
    (0x1000..0x0000_8000_0000_0000).contains(&value) && value % 8 == 0
}

fn restore_entry(
    process: &dyn ProcessMemory,
    part: usize,
    entry: &mut HitboxLease,
) -> Result<(), String> {
    match primitive(process, part) {
        Ok(current) if current == entry.primitive => entry.size.restore(process).map(|_| ()),
        Ok(_) | Err(_) => {
            entry.size.commit();
            Ok(())
        }
    }
}

fn screen_bounds(points: &[Vec2]) -> Option<(Vec2, Vec2)> {
    if points.len() != 8 {
        return None;
    }
    let mut min = Vec2 {
        x: f32::INFINITY,
        y: f32::INFINITY,
    };
    let mut max = Vec2 {
        x: f32::NEG_INFINITY,
        y: f32::NEG_INFINITY,
    };

    for point in points {
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    }
    (min.x.is_finite() && min.y.is_finite() && max.x.is_finite() && max.y.is_finite())
        .then_some((min, max))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use bytemuck::Pod;

    use crate::process::{ProcessError, ProcessIo, ProcessWrite};
    use crate::services::players::PlayerKey;

    use super::*;

    struct Memory(Mutex<Vec<u8>>);

    impl Memory {
        fn new(size: usize) -> Self {
            Self(Mutex::new(vec![0; size]))
        }

        fn set<T: Pod>(&self, address: usize, value: T) {
            let bytes = bytemuck::bytes_of(&value);

            self.0.lock().unwrap()[address..address + bytes.len()].copy_from_slice(bytes);
        }
    }

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            let bytes = self.0.lock().unwrap();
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
            let mut bytes = self.0.lock().unwrap();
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

    fn player(part: usize, teammate: bool, local: bool) -> PlayerData {
        PlayerData {
            key: PlayerKey {
                player_address: part + 1,
                generation: 7,
            },
            user_id: Some(part as u64),
            name: "target".to_string(),
            health: 100.0,
            teammate,
            control: crate::services::players::PlayerControlState {
                profile_actor: local,
                ..Default::default()
            },
            part_addresses: [("Head".to_string(), part)].into(),
            parts: [(
                "Head".to_string(),
                Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 5.0,
                },
            )]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn applies_and_restores_the_exact_original_size() {
        let memory = Memory::new(0x2000);
        let part = 0x100;
        let primitive = 0x1000;
        let original = Vec3 {
            x: 2.0,
            y: 1.0,
            z: 1.0,
        };

        memory.set(part + offsets::base_part::__primitive, primitive);
        memory.set(primitive + offsets::primitive::__size, original);
        let mut extender = HitboxExtender::default();
        let mut settings = UniversalHitboxSettings {
            enabled: true,
            ..Default::default()
        };

        extender.update_with(
            &memory,
            true,
            &[player(part, false, false)],
            &settings,
            Instant::now(),
        );
        assert_eq!(extender.state.status, "applied");
        assert_eq!(
            read_value::<Vec3>(&memory, primitive + offsets::primitive::__size).unwrap(),
            Vec3 {
                x: 8.0,
                y: 8.0,
                z: 8.0
            }
        );

        settings.enabled = false;
        extender.update_with(&memory, true, &[], &settings, Instant::now());
        assert_eq!(extender.state.status, "disabled");
        assert_eq!(
            read_value::<Vec3>(&memory, primitive + offsets::primitive::__size).unwrap(),
            original
        );
    }

    #[test]
    fn team_check_never_writes_an_allied_player() {
        let memory = Memory::new(0x2000);
        let part = 0x100;
        let primitive = 0x1000;
        let original = Vec3 {
            x: 2.0,
            y: 1.0,
            z: 1.0,
        };

        memory.set(part + offsets::base_part::__primitive, primitive);
        memory.set(primitive + offsets::primitive::__size, original);
        let mut extender = HitboxExtender::default();
        let settings = UniversalHitboxSettings {
            enabled: true,
            ..Default::default()
        };

        extender.update_with(
            &memory,
            true,
            &[player(part, true, false)],
            &settings,
            Instant::now(),
        );
        assert_eq!(extender.state.status, "waiting_for_targets");
        assert_eq!(
            read_value::<Vec3>(&memory, primitive + offsets::primitive::__size).unwrap(),
            original
        );
    }

    #[test]
    fn local_actor_is_never_modified_when_team_check_is_off() {
        let memory = Memory::new(0x2000);
        let part = 0x100;
        let primitive = 0x1000;
        let original = Vec3 {
            x: 2.0,
            y: 1.0,
            z: 1.0,
        };

        memory.set(part + offsets::base_part::__primitive, primitive);
        memory.set(primitive + offsets::primitive::__size, original);
        let mut extender = HitboxExtender::default();
        let settings = UniversalHitboxSettings {
            enabled: true,
            team_check: false,
            ..Default::default()
        };

        extender.update_with(
            &memory,
            true,
            &[player(part, false, true)],
            &settings,
            Instant::now(),
        );

        assert_eq!(extender.state.status, "waiting_for_targets");
        assert_eq!(extender.state.eligible_players, 0);
        assert_eq!(
            read_value::<Vec3>(&memory, primitive + offsets::primitive::__size).unwrap(),
            original
        );
    }
}
