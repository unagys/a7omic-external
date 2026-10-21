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

    pub(crate) fn apply(&mut self, process: &dyn ProcessMemory, address: usize, requested: T) -> Result<bool, String> {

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

    pub(crate) fn ensure(&mut self, process: &dyn ProcessMemory, address: usize, requested: T) -> Result<bool, String> {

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

    pub(crate) fn restore_if_value(&mut self, process: &dyn ProcessMemory, expected: T) -> Result<bool, String> {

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
#[path = "../../tests/unit/services/value_lease/inline_tests.rs"]
mod tests;
