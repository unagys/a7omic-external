use bytemuck::Pod;

use crate::process::{ProcessMemory, read_value, write_value};

#[derive(Clone, Copy, Debug)]
struct LeaseValue<T> {
    address: usize,
    original: T,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ValueLease<T> {
    value: Option<LeaseValue<T>>,
}

impl<T> Default for ValueLease<T> {
    fn default() -> Self {
        Self { value: None }
    }
}

impl<T: Pod + Copy + PartialEq> ValueLease<T> {
    pub(crate) fn active(&self) -> bool {
        self.value.is_some()
    }

    pub(crate) fn apply(
        &mut self,
        process: &dyn ProcessMemory,
        address: usize,
        requested: T,
    ) -> Result<bool, String> {
        if self.value.is_some_and(|value| value.address != address) {
            self.restore(process)?;
        }
        if self.value.is_none() {
            self.value = Some(LeaseValue {
                address,
                original: read_value(process, address).map_err(|error| error.to_string())?,
            });
        }
        // a game update can land between the write and readback.
        for _ in 0..2 {
            write_value(process, address, &requested).map_err(|error| error.to_string())?;
            let observed: T = read_value(process, address).map_err(|error| error.to_string())?;
            if observed == requested {
                return Ok(true);
            }
        }
        Err("modifier read-back did not match the requested value".to_string())
    }

    pub(crate) fn ensure(
        &mut self,
        process: &dyn ProcessMemory,
        address: usize,
        requested: T,
    ) -> Result<bool, String> {
        if self.value.is_some_and(|value| value.address == address) {
            let observed: T = read_value(process, address).map_err(|error| error.to_string())?;
            if observed == requested {
                return Ok(false);
            }
        }
        self.apply(process, address, requested)
    }

    pub(crate) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<bool, String> {
        let Some(value) = self.value else {
            return Ok(false);
        };
        write_value(process, value.address, &value.original).map_err(|error| error.to_string())?;
        let observed: T = read_value(process, value.address).map_err(|error| error.to_string())?;
        if observed != value.original {
            return Err("modifier restore read-back did not match the captured value".to_string());
        }
        self.value = None;
        Ok(true)
    }

    pub(crate) fn commit(&mut self) -> bool {
        self.value.take().is_some()
    }

    pub(crate) fn restore_if_value(
        &mut self,
        process: &dyn ProcessMemory,
        expected: T,
    ) -> Result<bool, String> {
        let Some(value) = self.value else {
            return Ok(false);
        };
        let current: T = read_value(process, value.address).map_err(|error| error.to_string())?;
        if current != expected {
            // the game replaced our value; its newer state wins.
            self.commit();
            return Ok(false);
        }
        self.restore(process)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};

    use super::*;

    struct FakeMemory {
        bytes: Mutex<Vec<u8>>,
        fail_writes: AtomicBool,
        overwrites: AtomicUsize,
    }

    impl FakeMemory {
        fn new(value: f32) -> Self {
            Self {
                bytes: Mutex::new(bytemuck::bytes_of(&value).to_vec()),
                fail_writes: AtomicBool::new(false),
                overwrites: AtomicUsize::new(0),
            }
        }
    }

    impl ProcessIo for FakeMemory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
            let bytes = self.bytes.lock().unwrap();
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
            if self.fail_writes.load(Ordering::Acquire) {
                return Err(ProcessError::WriteUnavailable);
            }
            let mut bytes = self.bytes.lock().unwrap();
            let Some(target) = bytes.get_mut(address..address + buffer.len()) else {
                return Err(ProcessError::PartialTransfer {
                    address,
                    actual: 0,
                    expected: buffer.len(),
                });
            };
            target.copy_from_slice(buffer);
            if self
                .overwrites
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                    count.checked_sub(1)
                })
                .is_ok()
            {
                target.fill(0);
            }
            Ok(())
        }
    }

    #[test]
    fn lease_restores_the_first_observed_value() {
        let memory = FakeMemory::new(16.5);
        let mut lease = ValueLease::<f32>::default();

        assert_eq!(lease.apply(&memory, 0, 80.0), Ok(true));
        assert_eq!(lease.apply(&memory, 0, 90.0), Ok(true));
        assert_eq!(lease.restore(&memory), Ok(true));
        assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 16.5);
        assert!(!lease.active());
    }

    #[test]
    fn failed_restore_keeps_the_lease_for_retry() {
        let memory = FakeMemory::new(24.0);
        let mut lease = ValueLease::<f32>::default();
        lease.apply(&memory, 0, 64.0).unwrap();

        memory.fail_writes.store(true, Ordering::Release);
        assert!(lease.restore(&memory).is_err());
        assert!(lease.active());

        memory.fail_writes.store(false, Ordering::Release);
        assert_eq!(lease.restore(&memory), Ok(true));
        assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 24.0);
    }

    #[test]
    fn a_racing_write_retries_without_losing_the_original() {
        let memory = FakeMemory::new(16.5);
        let mut lease = ValueLease::<f32>::default();
        memory.overwrites.store(1, Ordering::Release);

        assert_eq!(lease.apply(&memory, 0, 80.0), Ok(true));
        assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 80.0);
        assert_eq!(lease.restore(&memory), Ok(true));
        assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 16.5);
    }

    #[test]
    fn repeated_write_conflicts_keep_the_lease_after_one_retry() {
        let memory = FakeMemory::new(16.5);
        let mut lease = ValueLease::<f32>::default();
        memory.overwrites.store(3, Ordering::Release);

        assert!(lease.apply(&memory, 0, 80.0).is_err());
        assert_eq!(memory.overwrites.load(Ordering::Acquire), 1);
        assert!(lease.active());
        memory.overwrites.store(0, Ordering::Release);
        assert_eq!(lease.restore(&memory), Ok(true));
        assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 16.5);
    }

    #[test]
    fn committed_lease_forgets_the_completed_action() {
        let memory = FakeMemory::new(12.0);
        let mut lease = ValueLease::<f32>::default();

        lease.apply(&memory, 0, 0.0).unwrap();
        assert!(lease.commit());
        assert_eq!(lease.restore(&memory), Ok(false));
        assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 0.0);
    }

    #[test]
    fn ensure_reapplies_a_value_only_after_it_changes() {
        let memory = FakeMemory::new(70.0);
        let mut lease = ValueLease::<f32>::default();

        assert_eq!(lease.ensure(&memory, 0, 100.0_f32.to_radians()), Ok(true));
        assert_eq!(lease.ensure(&memory, 0, 100.0_f32.to_radians()), Ok(false));
        memory
            .bytes
            .lock()
            .unwrap()
            .copy_from_slice(bytemuck::bytes_of(&1.0_f32));
        assert_eq!(lease.ensure(&memory, 0, 100.0_f32.to_radians()), Ok(true));
        assert_eq!(lease.restore(&memory), Ok(true));
        assert_eq!(read_value::<f32>(&memory, 0).unwrap(), 70.0);
    }
}
