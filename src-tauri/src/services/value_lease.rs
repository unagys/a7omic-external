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
        write_value(process, address, &requested).map_err(|error| error.to_string())?;
        let observed: T = read_value(process, address).map_err(|error| error.to_string())?;
        if observed != requested {
            return Err("modifier read-back did not match the requested value".to_string());
        }
        Ok(true)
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
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use crate::process::{ProcessError, ProcessIo, ProcessWrite, read_value};

    use super::*;

    struct FakeMemory {
        bytes: Mutex<Vec<u8>>,
        fail_writes: AtomicBool,
    }

    impl FakeMemory {
        fn new(value: f32) -> Self {
            Self {
                bytes: Mutex::new(bytemuck::bytes_of(&value).to_vec()),
                fail_writes: AtomicBool::new(false),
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
}
