use std::time::{Duration, Instant};

use bytemuck::Pod;

use crate::games::violence_district::types::ViolenceDistrictRole;
use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess, read_value, write_value};
use crate::sdk::Instance;
use crate::settings::ViolenceDistrictWorldSettings;

const __VERIFY_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug)]
struct PropertyLease<T> {
    address: usize,
    original: T,
}

#[derive(Default)]
pub(crate) struct WorldLeaseEngine {
    brightness: Option<PropertyLease<f32>>,
    shadows: Option<PropertyLease<u8>>,
    fog_start: Option<PropertyLease<f32>>,
    fog_end: Option<PropertyLease<f32>>,
    min_zoom: Option<PropertyLease<f32>>,
    max_zoom: Option<PropertyLease<f32>>,
    camera_mode: Option<PropertyLease<i32>>,
    last_settings: ViolenceDistrictWorldSettings,
    last_role: ViolenceDistrictRole,
    last_verify: Option<Instant>,
}

impl WorldLeaseEngine {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        process: &TargetProcess,
        data_model: usize,
        local_player: usize,
        settings: &ViolenceDistrictWorldSettings,
        role: ViolenceDistrictRole,
        allowed: bool,
        now: Instant,
    ) -> Result<&'static str, String> {
        if !allowed {
            self.restore(process)?;
            self.last_settings = settings.clone();
            self.last_role = role;
            return Ok("restored");
        }
        if settings.shift_lock || settings.hide_skill_check_ui {
            self.restore(process)?;
            self.last_settings = settings.clone();
            self.last_role = role;
            return Err(
                "shift lock and SkillCheck UI mapping are unavailable for this build".to_string(),
            );
        }
        let changed = settings != &self.last_settings || role != self.last_role;
        let verify = self
            .last_verify
            .is_none_or(|last| now.saturating_duration_since(last) >= __VERIFY_INTERVAL);
        if !changed && !verify {
            return Ok("ready");
        }

        let status = self.apply_requested(process, data_model, local_player, settings, role);
        let status = match status {
            Ok(status) => status,
            Err(error) => {
                return match self.restore(process) {
                    Ok(()) => Err(format!("{error}; applied world leases were rolled back")),
                    Err(restore) => Err(format!("{error}; rollback failed: {restore}")),
                };
            }
        };
        self.last_settings = settings.clone();
        self.last_role = role;
        self.last_verify = Some(now);
        Ok(status)
    }

    fn apply_requested(
        &mut self,
        process: &TargetProcess,
        data_model: usize,
        local_player: usize,
        settings: &ViolenceDistrictWorldSettings,
        role: ViolenceDistrictRole,
    ) -> Result<&'static str, String> {
        let lighting_requested = settings.fullbright || settings.no_fog;
        let lighting = if lighting_requested {
            Instance::new(process, data_model)
                .find_class("Lighting")
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "Lighting is unavailable".to_string())?
                .address
        } else {
            0
        };
        apply_or_restore(
            process,
            &mut self.brightness,
            lighting + offsets::lighting::brightness(),
            settings.fullbright.then_some(3.0_f32),
        )?;
        apply_or_restore(
            process,
            &mut self.shadows,
            lighting + offsets::lighting::global_shadows(),
            settings.fullbright.then_some(0_u8),
        )?;
        apply_or_restore(
            process,
            &mut self.fog_start,
            lighting + offsets::lighting::fog_start(),
            settings.no_fog.then_some(100_000.0_f32),
        )?;
        apply_or_restore(
            process,
            &mut self.fog_end,
            lighting + offsets::lighting::fog_end(),
            settings.no_fog.then_some(100_000.0_f32),
        )?;

        let third_person = settings.third_person && role == ViolenceDistrictRole::Killer;
        apply_or_restore(
            process,
            &mut self.min_zoom,
            local_player + offsets::player::min_zoom_distance(),
            third_person.then_some(8.0_f32),
        )?;
        apply_or_restore(
            process,
            &mut self.max_zoom,
            local_player + offsets::player::max_zoom_distance(),
            third_person.then_some(20.0_f32),
        )?;
        apply_or_restore(
            process,
            &mut self.camera_mode,
            local_player + offsets::player::camera_mode(),
            third_person.then_some(0_i32),
        )?;
        Ok(if third_person || lighting_requested {
            "applied"
        } else {
            "idle"
        })
    }

    pub(crate) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        restore_lease(process, &mut self.brightness)?;
        restore_lease(process, &mut self.shadows)?;
        restore_lease(process, &mut self.fog_start)?;
        restore_lease(process, &mut self.fog_end)?;
        restore_lease(process, &mut self.min_zoom)?;
        restore_lease(process, &mut self.max_zoom)?;
        restore_lease(process, &mut self.camera_mode)?;
        self.last_verify = None;
        Ok(())
    }
}

fn apply_or_restore<T: Pod + Copy + PartialEq>(
    process: &dyn ProcessMemory,
    lease: &mut Option<PropertyLease<T>>,
    address: usize,
    value: Option<T>,
) -> Result<(), String> {
    let Some(value) = value else {
        return restore_lease(process, lease);
    };
    if lease.is_some_and(|current| current.address != address) {
        restore_lease(process, lease)?;
    }
    if lease.is_none() {
        *lease = Some(PropertyLease {
            address,
            original: read_value(process, address).map_err(|error| error.to_string())?,
        });
    }
    write_value(process, address, &value).map_err(|error| error.to_string())?;
    let observed: T = read_value(process, address).map_err(|error| error.to_string())?;
    if observed != value {
        return Err("world property read-back did not match the requested value".to_string());
    }
    Ok(())
}

fn restore_lease<T: Pod + Copy + PartialEq>(
    process: &dyn ProcessMemory,
    lease: &mut Option<PropertyLease<T>>,
) -> Result<(), String> {
    let Some(current) = *lease else {
        return Ok(());
    };
    write_value(process, current.address, &current.original).map_err(|error| error.to_string())?;
    let observed: T = read_value(process, current.address).map_err(|error| error.to_string())?;
    if observed != current.original {
        return Err(
            "world property restore read-back did not match the captured value".to_string(),
        );
    }
    *lease = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value, write_value};

    use super::*;

    struct FakeMemory(Mutex<Vec<u8>>);

    impl FakeMemory {
        fn new() -> Self {
            Self(Mutex::new(vec![0; 32]))
        }
    }

    impl ProcessIo for FakeMemory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            let bytes = self.0.lock().unwrap();
            let Some(source) = bytes.get(address..address + buffer.len()) else {
                return Err(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                });
            };
            buffer.copy_from_slice(source);
            Ok(())
        }
    }

    impl ProcessWrite for FakeMemory {
        fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
            let mut bytes = self.0.lock().unwrap();
            let Some(target) = bytes.get_mut(address..address + buffer.len()) else {
                return Err(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                });
            };
            target.copy_from_slice(buffer);
            Ok(())
        }
    }

    #[test]
    fn world_property_lease_restores_the_observed_value() {
        let process = FakeMemory::new();
        write_value(&process, 8, &1.25_f32).unwrap();
        let mut lease = None;

        apply_or_restore(&process, &mut lease, 8, Some(3.0_f32)).unwrap();
        assert_eq!(read_value::<f32>(&process, 8).unwrap(), 3.0);
        apply_or_restore(&process, &mut lease, 8, None).unwrap();
        assert_eq!(read_value::<f32>(&process, 8).unwrap(), 1.25);
        assert!(lease.is_none());
    }
}
