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
        let source = bytes.get(address..address + output.len()).ok_or(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected: output.len(),
        })?;

        output.copy_from_slice(source);
        Ok(())

    }
}

impl ProcessWrite for Memory {
    fn write_bytes(&self, address: usize, input: &[u8]) -> Result<(), ProcessError> {

        let mut bytes = self.0.lock().unwrap();
        let expected = input.len();
        let target = bytes.get_mut(address..address + expected).ok_or(ProcessError::PartialTransfer {
            address,
            actual: 0,
            expected,
        })?;

        target.copy_from_slice(input);
        Ok(())

    }
}

fn settings(multiply: f32) -> UniversalTimerSettings {

    UniversalTimerSettings {
        binding: BoundFeatureSettings { enabled: true, ..Default::default() },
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

    timer.update_with(&memory, Ok(0), &UniversalTimerSettings::default(), false, true, now + Duration::from_millis(1));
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
