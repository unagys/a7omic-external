use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::offsets;
use crate::process::{ProcessMemory, TargetProcess};
use crate::services::value_lease::ValueLease;
use crate::settings::UniversalTimerSettings;
use crate::shared::time::unix_ms;

const __verify_interval: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct TimerStateDto {
    pub status: String,
    pub requested_multiply: f32,
    pub applied_world_steps: Option<i32>,
    pub applied: bool,
    pub error: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Default)]
pub(crate) struct TimerManipulation {
    lease: ValueLease<i32>,
    last_verify: Option<Instant>,
    applied_world_steps: Option<i32>,
    pub(crate) state: TimerStateDto,
}

impl TimerManipulation {
    pub(crate) fn update(
        &mut self,
        process: &TargetProcess,
        settings: &UniversalTimerSettings,
        active: bool,
        allowed: bool,
        now: Instant,
    ) {
        if !settings.binding.enabled || !active || !allowed {
            let cleanup = process.cleanup();

            self.update_with(&cleanup, Ok(0), settings, active, allowed, now);
            return;
        }
        let address = timer_address(process);

        self.update_with(process, address, settings, active, allowed, now);
    }

    fn update_with(
        &mut self,
        process: &dyn ProcessMemory,
        address: Result<usize, String>,
        settings: &UniversalTimerSettings,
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
            self.restore_as(process, status, settings.multiply, now_ms);
            return;
        }

        let address = match address {
            Ok(address) => address,
            Err(error) => {
                self.fail(process, settings.multiply, error, now_ms);
                return;
            }
        };
        let world_steps = settings.multiply.round() as i32;
        if !(1..=8).contains(&world_steps)
            || (settings.multiply - world_steps as f32).abs() > f32::EPSILON
        {
            self.fail(
                process,
                settings.multiply,
                "timer multiply must be a whole value from 1 through 8".to_string(),
                now_ms,
            );
            return;
        }
        let changed = self.applied_world_steps != Some(world_steps);
        let verify = self
            .last_verify
            .is_none_or(|last| now.saturating_duration_since(last) >= __verify_interval);
        if !changed && !verify {
            self.state.updated_at_ms = now_ms;
            return;
        }

        match self.lease.ensure(process, address, world_steps) {
            Ok(_) => {
                self.applied_world_steps = Some(world_steps);
                self.last_verify = Some(now);
                self.state = TimerStateDto {
                    status: "applied".to_string(),
                    requested_multiply: settings.multiply,
                    applied_world_steps: Some(world_steps),
                    applied: true,
                    error: None,
                    updated_at_ms: now_ms,
                };
            }
            Err(error) => self.fail(
                process,
                settings.multiply,
                format!("timer write failed: {error}"),
                now_ms,
            ),
        }
    }

    fn fail(&mut self, process: &dyn ProcessMemory, multiply: f32, error: String, now_ms: u64) {
        let rollback = self.lease.restore(process).err();

        self.applied_world_steps = None;
        self.last_verify = None;
        self.state = TimerStateDto {
            status: "failed".to_string(),
            requested_multiply: multiply,
            applied_world_steps: None,
            applied: false,
            error: Some(rollback.map_or(error.clone(), |rollback| {
                format!("{error}; rollback failed: {rollback}")
            })),
            updated_at_ms: now_ms,
        };
    }

    fn restore_as(
        &mut self,
        process: &dyn ProcessMemory,
        status: &str,
        multiply: f32,
        now_ms: u64,
    ) {
        let result = self.lease.restore(process);

        if result.is_ok() {
            self.applied_world_steps = None;
            self.last_verify = None;
        }
        self.state = TimerStateDto {
            status: if result.is_ok() {
                status.to_string()
            } else {
                "restore_failed".to_string()
            },
            requested_multiply: multiply,
            applied_world_steps: self.applied_world_steps,
            applied: self.lease.active(),
            error: result.err(),
            updated_at_ms: now_ms,
        };
    }

    pub(crate) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
        let result = self.lease.restore(process).map(|_| ());

        if result.is_ok() {
            self.applied_world_steps = None;
            self.last_verify = None;
            self.state = TimerStateDto {
                status: "restored".to_string(),
                updated_at_ms: unix_ms(),
                ..Default::default()
            };
        }
        result
    }
}

fn timer_address(process: &TargetProcess) -> Result<usize, String> {
    if process.version != offsets::universal_runtime::__client_version {
        return Err(format!(
            "timer offsets target {}, attached target is {}",
            offsets::universal_runtime::__client_version,
            process.version
        ));
    }
    if process.identity_sha256() != offsets::universal_runtime::__executable_sha256 {
        return Err("timer executable hash does not match the verified offset build".to_string());
    }
    if !process.can_write() {
        return Err("target process does not grant timer write access".to_string());
    }
    if offsets::universal_runtime::__world_step_override.saturating_add(std::mem::size_of::<i32>())
        > process.module_size
    {
        return Err("timer runtime offset exceeds the target module".to_string());
    }
    process
        .module_base
        .checked_add(offsets::universal_runtime::__world_step_override)
        .ok_or_else(|| "timer runtime address overflow".to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};
    use crate::settings::BoundFeatureSettings;

    use super::*;

    struct Memory(Mutex<[u8; 4]>);

    impl Memory {
        fn new(value: i32) -> Self {
            Self(Mutex::new(value.to_ne_bytes()))
        }
    }

    impl ProcessIo for Memory {
        fn read_bytes(&self, address: usize, output: &mut [u8]) -> Result<(), ProcessError> {
            let bytes = self.0.lock().unwrap();
            let source = bytes.get(address..address + output.len()).ok_or(
                ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: output.len(),
                },
            )?;

            output.copy_from_slice(source);
            Ok(())
        }
    }

    impl ProcessWrite for Memory {
        fn write_bytes(&self, address: usize, input: &[u8]) -> Result<(), ProcessError> {
            let mut bytes = self.0.lock().unwrap();
            let expected = input.len();
            let target = bytes.get_mut(address..address + expected).ok_or(
                ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected,
                },
            )?;

            target.copy_from_slice(input);
            Ok(())
        }
    }

    fn settings(multiply: f32) -> UniversalTimerSettings {
        UniversalTimerSettings {
            binding: BoundFeatureSettings {
                enabled: true,
                ..Default::default()
            },
            multiply,
        }
    }

    #[test]
    fn applies_exact_world_steps_and_restores_the_captured_value() {
        let memory = Memory::new(0);
        let mut timer = TimerManipulation::default();
        let now = Instant::now();

        timer.update_with(&memory, Ok(0), &settings(2.0), true, true, now);
        assert_eq!(read_value::<i32>(&memory, 0).unwrap(), 2);
        assert_eq!(timer.state.status, "applied");
        assert!(timer.state.applied);

        timer.update_with(
            &memory,
            Ok(0),
            &UniversalTimerSettings::default(),
            false,
            true,
            now + Duration::from_millis(1),
        );
        assert_eq!(read_value::<i32>(&memory, 0).unwrap(), 0);
        assert_eq!(timer.state.status, "disabled");
        assert!(!timer.state.applied);
    }

    #[test]
    fn rejects_fractional_world_steps_without_leaving_a_write() {
        let memory = Memory::new(0);
        let mut timer = TimerManipulation::default();

        timer.update_with(&memory, Ok(0), &settings(2.5), true, true, Instant::now());

        assert_eq!(read_value::<i32>(&memory, 0).unwrap(), 0);
        assert_eq!(timer.state.status, "failed");
        assert!(
            timer
                .state
                .error
                .as_deref()
                .unwrap()
                .contains("whole value")
        );
    }
}
