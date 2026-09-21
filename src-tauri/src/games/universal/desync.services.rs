use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::offsets;
use crate::process::{
    ProcessIo, ProcessMemory, TargetProcess, WindowBounds, read_value, write_value,
};
use crate::sdk::Instance;
use crate::settings::UniversalDesyncSettings;
use crate::shared::frame::{DrawCommand, RenderFrame, TextFont, TextSegment};
use crate::shared::shared_math::{Mat4, Vec2, Vec3, world_to_screen};
use crate::shared::time::unix_ms;

const __pulse_window: Duration = Duration::from_millis(25);
const __network_verify: Duration = Duration::from_millis(250);
const __walk_verify: Duration = Duration::from_millis(250);
const __max_tracks: usize = 64;
const __server_sender_rate: i32 = 240;
const __server_bandwidth: i32 = 1_000_000;
const __server_bandwidth_scaling: i32 = 100;
const __gate_values: [i32; 3] = [0, 0, 0];
const __pulse_values: [i32; 3] = [
    __server_sender_rate,
    __server_bandwidth,
    __server_bandwidth_scaling,
];
const __network_names: [&str; 3] = [
    "S2PhysicsSenderRate",
    "PhysicsSenderMaxBandwidthBps",
    "PhysicsSenderMaxBandwidthBpsScaling",
];

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct DesyncStateDto {
    pub status: String,
    pub phase: String,
    pub server_position: Option<Vec3>,
    pub sender_rate: Option<i32>,
    pub bandwidth_bps: Option<i32>,
    pub bandwidth_scaling: Option<i32>,
    pub walk_tracks_removed: usize,
    pub applied: bool,
    pub error: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Clone, Copy)]
struct NetworkField {
    address: usize,
    original: i32,
}

#[derive(Default)]
struct NetworkControls {
    fields: Option<[NetworkField; 3]>,
    values: Option<[i32; 3]>,
    last_verify: Option<Instant>,
}

impl NetworkControls {
    fn capture(
        &mut self,
        process: &dyn ProcessMemory,
        addresses: [usize; 3],
    ) -> Result<(), String> {
        if let Some(fields) = self.fields {
            if fields
                .iter()
                .zip(addresses)
                .all(|(field, address)| field.address == address)
            {
                return Ok(());
            }
            self.restore(process)?;
        }
        let mut fields = [NetworkField {
            address: 0,
            original: 0,
        }; 3];
        for (index, address) in addresses.into_iter().enumerate() {
            fields[index] = NetworkField {
                address,
                original: read_value(process, address).map_err(|error| {
                    format!("{} backup failed: {error}", __network_names[index])
                })?,
            };
        }
        self.fields = Some(fields);
        self.values = Some(fields.map(|field| field.original));
        self.last_verify = None;
        Ok(())
    }

    fn ensure(
        &mut self,
        process: &dyn ProcessMemory,
        values: [i32; 3],
        now: Instant,
    ) -> Result<(), String> {
        let verify = self.values != Some(values)
            || self
                .last_verify
                .is_none_or(|last| now.saturating_duration_since(last) >= __network_verify);

        if !verify {
            return Ok(());
        }
        self.apply(process, values)?;
        self.last_verify = Some(now);
        Ok(())
    }

    fn apply(&mut self, process: &dyn ProcessMemory, values: [i32; 3]) -> Result<(), String> {
        let fields = self
            .fields
            .ok_or_else(|| "desync network values were not captured".to_string())?;
        let before = fields
            .map(|field| read_value::<i32>(process, field.address))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("desync network read failed: {error}"))?;
        let mut changed = 0usize;

        for (index, field) in fields.into_iter().enumerate() {
            if let Err(error) = write_checked(process, field.address, values[index]) {
                let rollback = fields
                    .iter()
                    .take(changed)
                    .zip(before.iter())
                    .rev()
                    .filter_map(|(field, value)| {
                        write_checked(process, field.address, *value)
                            .err()
                            .map(|rollback| format!("0x{:x}: {rollback}", field.address))
                    })
                    .collect::<Vec<_>>();
                return Err(if rollback.is_empty() {
                    format!("{} write failed: {error}", __network_names[index])
                } else {
                    format!(
                        "{} write failed: {error}; rollback failed: {}",
                        __network_names[index],
                        rollback.join(", ")
                    )
                });
            }
            changed += 1;
        }
        self.values = Some(values);
        Ok(())
    }

    fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let Some(fields) = self.fields else {
            self.values = None;
            self.last_verify = None;
            return Ok(());
        };
        let failures = fields
            .iter()
            .enumerate()
            .filter_map(|(index, field)| {
                write_checked(process, field.address, field.original)
                    .err()
                    .map(|error| format!("{}: {error}", __network_names[index]))
            })
            .collect::<Vec<_>>();

        if failures.is_empty() {
            self.fields = None;
            self.values = None;
            self.last_verify = None;
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    }
}

#[derive(Clone, Copy)]
struct WalkLease {
    address: usize,
    animator: usize,
    original: f32,
}

#[derive(Default)]
struct WalkAnimations {
    leases: HashMap<usize, WalkLease>,
    last_verify: Option<Instant>,
}

impl WalkAnimations {
    fn update(
        &mut self,
        process: &dyn ProcessMemory,
        local_root: usize,
        enabled: bool,
        now: Instant,
    ) -> Result<usize, String> {
        if !enabled {
            self.restore(process)?;
            return Ok(0);
        }
        if self
            .last_verify
            .is_some_and(|last| now.saturating_duration_since(last) < __walk_verify)
        {
            return Ok(self.leases.len());
        }
        let tracks = walk_tracks(process, local_root)?;
        let active = tracks
            .iter()
            .map(|(address, _)| *address)
            .collect::<HashSet<_>>();
        let stale = self
            .leases
            .keys()
            .copied()
            .filter(|address| !active.contains(address))
            .collect::<Vec<_>>();
        for address in stale {
            self.restore_one(process, address)?;
        }
        for (address, animator) in tracks {
            if !self.leases.contains_key(&address) {
                let original =
                    read_value::<f32>(process, address + offsets::animation_track::__speed)
                        .map_err(|error| format!("walk animation backup failed: {error}"))?;
                if !original.is_finite() {
                    return Err("walk animation speed is invalid".to_string());
                }
                self.leases.insert(
                    address,
                    WalkLease {
                        address,
                        animator,
                        original,
                    },
                );
            }
            write_checked_f32(process, address + offsets::animation_track::__speed, 0.0)?;
        }
        self.last_verify = Some(now);
        Ok(self.leases.len())
    }

    fn restore_one(&mut self, process: &dyn ProcessMemory, address: usize) -> Result<(), String> {
        let Some(lease) = self.leases.get(&address).copied() else {
            return Ok(());
        };
        if track_owned(process, lease.address, lease.animator) {
            write_checked_f32(
                process,
                lease.address + offsets::animation_track::__speed,
                lease.original,
            )?;
        }
        self.leases.remove(&address);
        Ok(())
    }

    fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let addresses = self.leases.keys().copied().collect::<Vec<_>>();
        let mut errors = Vec::new();
        for address in addresses {
            if let Err(error) = self.restore_one(process, address) {
                errors.push(error);
            }
        }
        if errors.is_empty() {
            self.last_verify = None;
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum PulsePhase {
    #[default]
    Idle,
    Gated,
    Open,
}

#[derive(Default)]
pub(crate) struct Desync {
    network: NetworkControls,
    walk: WalkAnimations,
    phase: PulsePhase,
    phase_started: Option<Instant>,
    last_tick: Option<Instant>,
    local_root: usize,
    server_position: Option<Vec3>,
    pub(crate) state: DesyncStateDto,
}

impl Desync {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        process: &TargetProcess,
        local_root: usize,
        local_position: Vec3,
        settings: &UniversalDesyncSettings,
        active: bool,
        allowed: bool,
        now: Instant,
    ) {
        let now_ms = unix_ms();

        if !settings.binding.enabled || !active || !allowed {
            let status = if !settings.binding.enabled {
                "disabled"
            } else if !active {
                "ready"
            } else {
                "paused"
            };
            let cleanup = process.cleanup();
            self.restore_as(
                &cleanup,
                status,
                settings,
                finite(local_position).then_some(local_position),
                now_ms,
            );
            return;
        }
        let addresses = match network_addresses(process) {
            Ok(addresses) => addresses,
            Err(error) => {
                let cleanup = process.cleanup();
                self.fail(&cleanup, error, now_ms);
                return;
            }
        };
        if self.local_root != 0 && self.local_root != local_root {
            let cleanup = process.cleanup();
            if let Err(error) = self.restore(&cleanup) {
                self.fail(&cleanup, error, now_ms);
                return;
            }
        }
        if let Err(error) = self.network.capture(process, addresses) {
            let cleanup = process.cleanup();
            self.fail(&cleanup, error, now_ms);
            return;
        }
        self.local_root = local_root;
        if self.server_position.is_none() && finite(local_position) {
            self.server_position = Some(local_position);
        }

        let network = self.update_server_pulse(process, local_position, settings, now);
        if let Err(error) = network {
            let cleanup = process.cleanup();
            self.fail(&cleanup, error, now_ms);
            return;
        }
        let walk_tracks_removed = match self.walk.update(
            process,
            local_root,
            settings.remove_walk_animation && local_root != 0,
            now,
        ) {
            Ok(count) => count,
            Err(error) => {
                let cleanup = process.cleanup();
                self.fail(&cleanup, error, now_ms);
                return;
            }
        };
        let values = self.network.values.unwrap_or_default();
        self.state = DesyncStateDto {
            status: if self.phase == PulsePhase::Open {
                "sending"
            } else {
                "gated"
            }
            .to_string(),
            phase: phase_name(self.phase).to_string(),
            server_position: self.server_position,
            sender_rate: Some(values[0]),
            bandwidth_bps: Some(values[1]),
            bandwidth_scaling: Some(values[2]),
            walk_tracks_removed,
            applied: true,
            error: None,
            updated_at_ms: now_ms,
        };
    }

    fn update_server_pulse(
        &mut self,
        process: &dyn ProcessMemory,
        local_position: Vec3,
        settings: &UniversalDesyncSettings,
        now: Instant,
    ) -> Result<(), String> {
        if self.phase == PulsePhase::Open {
            let elapsed = self
                .phase_started
                .map(|started| now.saturating_duration_since(started))
                .unwrap_or(__pulse_window);
            if elapsed < __pulse_window {
                return self.network.ensure(process, __pulse_values, now);
            }
            self.network.ensure(process, __gate_values, now)?;
            self.phase = PulsePhase::Gated;
            self.phase_started = Some(now);
            return Ok(());
        }
        if self.phase == PulsePhase::Idle {
            self.network.ensure(process, __gate_values, now)?;
            self.phase = PulsePhase::Gated;
            self.phase_started = Some(now);
        }
        let interval = Duration::from_millis(u64::from(settings.interval_ms));
        let due = if settings.use_tick {
            self.last_tick
                .is_none_or(|last| now.saturating_duration_since(last) >= interval)
        } else {
            true
        };
        if !due {
            return self.network.ensure(process, __gate_values, now);
        }
        self.network.ensure(process, __pulse_values, now)?;
        self.phase = PulsePhase::Open;
        self.phase_started = Some(now);
        self.last_tick = Some(now);
        if finite(local_position) {
            self.server_position = Some(local_position);
        }
        Ok(())
    }

    fn fail(&mut self, process: &dyn ProcessMemory, error: String, now_ms: u64) {
        let rollback = self.restore(process).err();

        self.state = DesyncStateDto {
            status: "failed".to_string(),
            error: Some(rollback.map_or(error.clone(), |rollback| {
                format!("{error}; rollback failed: {rollback}")
            })),
            updated_at_ms: now_ms,
            ..Default::default()
        };
    }

    fn restore_as(
        &mut self,
        process: &dyn ProcessMemory,
        status: &str,
        settings: &UniversalDesyncSettings,
        current_position: Option<Vec3>,
        now_ms: u64,
    ) {
        let was_applied = self.network.fields.is_some();
        let server_position = self.server_position.or(current_position);
        let reset = if settings.reset_on_desync_off && was_applied {
            server_position
                .ok_or_else(|| "desync server position is unavailable".to_string())
                .and_then(|position| reset_position(process, self.local_root, position))
        } else {
            Ok(())
        };
        let restore = self.restore(process);
        let errors = reset
            .err()
            .into_iter()
            .chain(restore.err())
            .collect::<Vec<_>>();

        self.state = DesyncStateDto {
            status: if errors.is_empty() {
                status.to_string()
            } else {
                "restore_failed".to_string()
            },
            server_position: settings
                .display_server_position
                .then_some(server_position)
                .flatten(),
            applied: !errors.is_empty() && self.network.fields.is_some(),
            error: (!errors.is_empty()).then(|| errors.join("; ")),
            updated_at_ms: now_ms,
            ..Default::default()
        };
        if self.state.status != "restore_failed" {
            self.server_position = None;
        }
    }

    pub(crate) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let walk = self.walk.restore(process);
        let network = self.network.restore(process);
        let errors = walk
            .err()
            .into_iter()
            .chain(network.err())
            .collect::<Vec<_>>();

        if errors.is_empty() {
            self.phase = PulsePhase::Idle;
            self.phase_started = None;
            self.last_tick = None;
            self.local_root = 0;
            self.server_position = None;
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }

    pub(crate) fn draw(
        &self,
        frame: &mut RenderFrame,
        matrix: Mat4,
        bounds: WindowBounds,
        settings: &UniversalDesyncSettings,
    ) {
        if !settings.binding.enabled || !settings.display_server_position || !self.state.applied {
            return;
        }
        let Some(position) = self.server_position else {
            return;
        };
        let Some(center) =
            world_to_screen(position, matrix, bounds.width as f32, bounds.height as f32)
        else {
            return;
        };
        let color = [255, 77, 90, 220];

        frame.commands.push(DrawCommand::Circle {
            center,
            radius: 9.0,
            color,
            thickness: 1.5,
        });
        frame.commands.push(DrawCommand::Line {
            start: Vec2 {
                x: center.x - 13.0,
                y: center.y,
            },
            end: Vec2 {
                x: center.x + 13.0,
                y: center.y,
            },
            color,
            thickness: 1.0,
        });
        frame.commands.push(DrawCommand::Line {
            start: Vec2 {
                x: center.x,
                y: center.y - 13.0,
            },
            end: Vec2 {
                x: center.x,
                y: center.y + 13.0,
            },
            color,
            thickness: 1.0,
        });
        frame.commands.push(DrawCommand::TextLine {
            position: Vec2 {
                x: center.x,
                y: center.y + 16.0,
            },
            segments: vec![TextSegment {
                text: "SERVER".to_string(),
                color,
            }],
            size: 10.0,
            font: TextFont::InterMedium,
            centered: true,
            outline: true,
        });
    }
}

pub(crate) fn reserve_fastflags(values: &mut serde_json::Map<String, serde_json::Value>) {
    values.retain(|raw, _| {
        let name = raw
            .strip_prefix("DFInt")
            .or_else(|| raw.strip_prefix("FInt"))
            .unwrap_or(raw);

        !__network_names.contains(&name)
    });
}

fn network_addresses(process: &TargetProcess) -> Result<[usize; 3], String> {
    if process.version != offsets::universal_runtime::__client_version
        || process.version != offsets::fastflags::__client_version
    {
        return Err("desync offset version does not match the attached target".to_string());
    }
    if process.identity_sha256() != offsets::universal_runtime::__executable_sha256 {
        return Err("desync executable hash does not match the verified offset build".to_string());
    }
    if !process.can_write() {
        return Err("target process does not grant desync write access".to_string());
    }
    let mut addresses = [0usize; 3];
    for (index, name) in __network_names.into_iter().enumerate() {
        let offset = offsets::fastflags::__flags
            .iter()
            .find_map(|(candidate, offset)| (*candidate == name).then_some(*offset))
            .ok_or_else(|| format!("desync FastFlag offset is missing for {name}"))?;
        if offset.saturating_add(std::mem::size_of::<i32>()) > process.module_size {
            return Err(format!(
                "desync FastFlag offset exceeds the module for {name}"
            ));
        }
        addresses[index] = process
            .module_base
            .checked_add(offset)
            .ok_or_else(|| format!("desync address overflow for {name}"))?;
    }
    Ok(addresses)
}

fn write_checked(process: &dyn ProcessMemory, address: usize, value: i32) -> Result<(), String> {
    write_value(process, address, &value).map_err(|error| error.to_string())?;
    let observed = read_value::<i32>(process, address).map_err(|error| error.to_string())?;
    if observed != value {
        return Err(format!("read-back was {observed}, expected {value}"));
    }
    Ok(())
}

fn write_checked_f32(
    process: &dyn ProcessMemory,
    address: usize,
    value: f32,
) -> Result<(), String> {
    write_value(process, address, &value).map_err(|error| error.to_string())?;
    let observed = read_value::<f32>(process, address).map_err(|error| error.to_string())?;
    if observed.to_bits() != value.to_bits() {
        return Err("walk animation read-back did not match".to_string());
    }
    Ok(())
}

fn reset_position(
    process: &dyn ProcessMemory,
    local_root: usize,
    destination: Vec3,
) -> Result<(), String> {
    if !pointer(local_root) || !finite(destination) {
        return Err("desync reset target is invalid".to_string());
    }
    let primitive_address = local_root
        .checked_add(offsets::base_part::__primitive)
        .ok_or_else(|| "desync root primitive address overflowed".to_string())?;
    let primitive = read_value::<usize>(process, primitive_address)
        .map_err(|error| format!("desync root primitive read failed: {error}"))?;
    if !pointer(primitive) {
        return Err("desync root primitive is unavailable".to_string());
    }
    let position_address = primitive
        .checked_add(offsets::primitive::__position)
        .ok_or_else(|| "desync reset position address overflowed".to_string())?;
    let velocity_address = primitive
        .checked_add(offsets::primitive::__assembly_linear_velocity)
        .ok_or_else(|| "desync reset velocity address overflowed".to_string())?;
    let original_position = read_value::<Vec3>(process, position_address)
        .map_err(|error| format!("desync reset position backup failed: {error}"))?;
    let original_velocity = read_value::<Vec3>(process, velocity_address)
        .map_err(|error| format!("desync reset velocity backup failed: {error}"))?;
    if !finite(original_position) || !finite(original_velocity) {
        return Err("desync reset backup is invalid".to_string());
    }

    write_checked_vec3(process, velocity_address, Vec3::default(), "velocity")?;
    if let Err(error) = write_checked_vec3(process, position_address, destination, "position") {
        let rollback =
            write_checked_vec3(process, velocity_address, original_velocity, "velocity").err();

        return Err(rollback.map_or(error.clone(), |rollback| {
            format!("{error}; desync reset rollback failed: {rollback}")
        }));
    }
    if read_value::<usize>(process, primitive_address).ok() != Some(primitive) {
        let rollback_position =
            write_checked_vec3(process, position_address, original_position, "position").err();
        let rollback_velocity =
            write_checked_vec3(process, velocity_address, original_velocity, "velocity").err();
        let rollback = rollback_position
            .into_iter()
            .chain(rollback_velocity)
            .collect::<Vec<_>>();

        return Err(if rollback.is_empty() {
            "desync root primitive changed during reset".to_string()
        } else {
            format!(
                "desync root primitive changed during reset; rollback failed: {}",
                rollback.join("; ")
            )
        });
    }
    Ok(())
}

fn write_checked_vec3(
    process: &dyn ProcessMemory,
    address: usize,
    value: Vec3,
    field: &str,
) -> Result<(), String> {
    write_value(process, address, &value)
        .map_err(|error| format!("desync reset {field} write failed: {error}"))?;
    let observed = read_value::<Vec3>(process, address)
        .map_err(|error| format!("desync reset {field} read-back failed: {error}"))?;
    if observed.distance(value) > 0.05 {
        return Err(format!("desync reset {field} read-back did not match"));
    }
    Ok(())
}

fn walk_tracks(process: &dyn ProcessIo, local_root: usize) -> Result<Vec<(usize, usize)>, String> {
    if local_root == 0 {
        return Ok(Vec::new());
    }
    let character = Instance::new(process, local_root)
        .parent()
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "local character is unavailable".to_string())?;
    let humanoid = character
        .find_class("Humanoid")
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "local Humanoid is unavailable".to_string())?;
    let animator = humanoid
        .find_class("Animator")
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "local Animator is unavailable".to_string())?;
    let sentinel = read_value::<usize>(
        process,
        animator.address + offsets::animator::__active_animations,
    )
    .map_err(|error| error.to_string())?;
    if !pointer(sentinel) {
        return Err("active animation registry is unavailable".to_string());
    }
    let ends = read_value::<[usize; 2]>(process, sentinel).map_err(|error| error.to_string())?;
    if !ends.into_iter().all(pointer) {
        return Err("active animation registry endpoints are invalid".to_string());
    }
    let mut current = ends[0];
    let mut previous = sentinel;
    let mut visited = Vec::new();
    let mut tracks = Vec::new();
    while current != sentinel {
        if visited.len() == __max_tracks || visited.contains(&current) {
            return Err("active animation registry exceeded its bounded ring".to_string());
        }
        let links =
            read_value::<[usize; 3]>(process, current).map_err(|error| error.to_string())?;
        if !links.into_iter().all(pointer)
            || links[1] != previous
            || read_value::<usize>(process, links[0] + 8).ok() != Some(current)
        {
            return Err("active animation registry changed during traversal".to_string());
        }
        let track = links[2];
        if Instance::new(process, track)
            .class()
            .is_ok_and(|class| class == "AnimationTrack")
            && track_owned(process, track, animator.address)
            && read_value::<u8>(process, track + offsets::animation_track::__is_playing).ok()
                == Some(1)
            && is_walk_track(process, track)
        {
            tracks.push((track, animator.address));
        }
        visited.push(current);
        previous = current;
        current = links[0];
    }
    if previous != ends[1] || read_value::<[usize; 2]>(process, sentinel).ok() != Some(ends) {
        return Err("active animation registry changed during verification".to_string());
    }
    Ok(tracks)
}

fn is_walk_track(process: &dyn ProcessIo, track: usize) -> bool {
    let track_name = Instance::new(process, track).name().unwrap_or_default();
    let animation = read_value::<usize>(process, track + offsets::animation_track::__animation)
        .ok()
        .filter(|address| pointer(*address));
    let animation_name = animation
        .and_then(|address| Instance::new(process, address).name().ok())
        .unwrap_or_default();
    let names = format!("{track_name} {animation_name}").to_ascii_lowercase();

    names.contains("walk") || names.contains("run")
}

fn track_owned(process: &dyn ProcessIo, track: usize, animator: usize) -> bool {
    pointer(track)
        && pointer(animator)
        && read_value::<usize>(process, track + offsets::animation_track::__animator).ok()
            == Some(animator)
        && Instance::new(process, track)
            .class()
            .is_ok_and(|class| class == "AnimationTrack")
}

fn pointer(value: usize) -> bool {
    (0x1000..0x0000_8000_0000_0000).contains(&value) && value % 8 == 0
}

fn finite(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

fn phase_name(phase: PulsePhase) -> &'static str {
    match phase {
        PulsePhase::Idle => "idle",
        PulsePhase::Gated => "gated",
        PulsePhase::Open => "open",
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use crate::process::{ProcessError, ProcessWrite};

    use super::*;

    #[derive(Default)]
    struct Memory(Mutex<HashMap<usize, u8>>);

    impl Memory {
        fn set<T: bytemuck::Pod>(&self, address: usize, value: T) {
            let mut bytes = self.0.lock().unwrap();
            for (index, byte) in bytemuck::bytes_of(&value).iter().copied().enumerate() {
                bytes.insert(address + index, byte);
            }
        }
    }

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, output: &mut [u8]) -> Result<(), ProcessError> {
            let bytes = self.0.lock().unwrap();
            let expected = output.len();
            for (index, target) in output.iter_mut().enumerate() {
                *target = *bytes
                    .get(&(address + index))
                    .ok_or(ProcessError::PartialTransfer {
                        address,
                        actual: index,
                        expected,
                    })?;
            }
            Ok(())
        }
    }

    impl ProcessWrite for Memory {
        fn write_bytes(&self, address: usize, input: &[u8]) -> Result<(), ProcessError> {
            let mut bytes = self.0.lock().unwrap();
            for (index, byte) in input.iter().copied().enumerate() {
                bytes.insert(address + index, byte);
            }
            Ok(())
        }
    }

    #[test]
    fn network_gate_restores_all_captured_values() {
        let memory = Memory::default();
        let addresses = [0x1000, 0x2000, 0x3000];
        let originals = [15, 38_760, 5];
        for (address, value) in addresses.into_iter().zip(originals) {
            memory.set(address, value);
        }
        let mut network = NetworkControls::default();

        network.capture(&memory, addresses).unwrap();
        network.apply(&memory, __gate_values).unwrap();
        assert_eq!(
            addresses.map(|address| read_value::<i32>(&memory, address).unwrap()),
            __gate_values
        );
        network.restore(&memory).unwrap();
        assert_eq!(
            addresses.map(|address| read_value::<i32>(&memory, address).unwrap()),
            originals
        );
    }

    #[test]
    fn reserved_desync_flags_are_removed_from_custom_fastflags() {
        let mut values = serde_json::json!({
            "DFIntS2PhysicsSenderRate": 500,
            "FIntPhysicsSenderMaxBandwidthBps": 1,
            "DFIntDataSenderRate": 120
        })
        .as_object()
        .unwrap()
        .clone();

        reserve_fastflags(&mut values);

        assert_eq!(values.len(), 1);
        assert_eq!(values["DFIntDataSenderRate"], 120);
    }

    #[test]
    fn disabling_desync_resets_position_and_velocity_before_restoring_network() {
        let memory = Memory::default();
        let local_root = 0x10_000;
        let primitive = 0x20_000;
        let position_address = primitive + offsets::primitive::__position;
        let velocity_address = primitive + offsets::primitive::__assembly_linear_velocity;
        let network_addresses = [0x30_000, 0x31_000, 0x32_000];
        let network_originals = [15, 38_760, 5];
        let server_position = Vec3 {
            x: 4.0,
            y: 5.0,
            z: 6.0,
        };

        memory.set(local_root + offsets::base_part::__primitive, primitive);
        memory.set(
            position_address,
            Vec3 {
                x: 40.0,
                y: 50.0,
                z: 60.0,
            },
        );
        memory.set(
            velocity_address,
            Vec3 {
                x: 8.0,
                y: 9.0,
                z: 10.0,
            },
        );
        for (address, value) in network_addresses.into_iter().zip(network_originals) {
            memory.set(address, value);
        }
        let mut desync = Desync {
            local_root,
            server_position: Some(server_position),
            ..Default::default()
        };
        desync.network.capture(&memory, network_addresses).unwrap();
        desync.network.apply(&memory, __gate_values).unwrap();
        let settings = UniversalDesyncSettings {
            reset_on_desync_off: true,
            display_server_position: true,
            ..Default::default()
        };

        desync.restore_as(&memory, "ready", &settings, None, 77);

        assert_eq!(desync.state.status, "ready");
        assert_eq!(desync.state.server_position, Some(server_position));
        assert_eq!(desync.state.error, None);
        assert_eq!(
            read_value::<Vec3>(&memory, position_address).unwrap(),
            server_position
        );
        assert_eq!(
            read_value::<Vec3>(&memory, velocity_address).unwrap(),
            Vec3::default()
        );
        assert_eq!(
            network_addresses.map(|address| read_value::<i32>(&memory, address).unwrap()),
            network_originals
        );
    }
}
