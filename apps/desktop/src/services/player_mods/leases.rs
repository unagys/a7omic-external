use bytemuck::Pod;

use crate::process::{ProcessMemory, read_value, write_value};

#[derive(Clone, Copy, Debug)]
struct LeaseValue<T> {
    address: usize,
    original: T,
    applied: Option<T>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ValueLease<T> {
    value: Option<LeaseValue<T>>,
}

impl<T> Default for ValueLease<T> {
    fn default() -> Self {

        Self { value: None }

    }
}

impl<T: Pod + Copy + PartialEq> ValueLease<T> {
    pub(super) fn active(&self) -> bool {

        self.value.is_some()

    }

    pub(super) fn apply(&mut self, process: &dyn ProcessMemory, address: usize, requested: T) -> Result<bool, String> {

        if self.value.is_some_and(|value| value.address != address) {
            self.restore(process)?;
        }

        if self.value.is_none() {
            self.value = Some(LeaseValue {
                address,
                original: read_value(process, address).map_err(|error| error.to_string())?,
                applied: None,
            });
        }

        write_value(process, address, &requested).map_err(|error| error.to_string())?;
        if let Some(value) = &mut self.value {
            value.applied = Some(requested);
        }

        let observed: T = read_value(process, address).map_err(|error| error.to_string())?;
        if observed != requested {
            return Err("modifier read-back did not match the requested value".to_string());
        }

        Ok(true)

    }

    pub(super) fn ensure(&mut self, process: &dyn ProcessMemory, address: usize, requested: T) -> Result<bool, String> {

        if self.value.is_some_and(|value| value.address != address) {
            self.restore_if_applied(process)?;
        }

        let observed: T = read_value(process, address).map_err(|error| error.to_string())?;
        if observed == requested {
            return Ok(false);
        }

        self.apply(process, address, requested)

    }

    pub(super) fn restore_if_applied(&mut self, process: &dyn ProcessMemory) -> Result<bool, String> {

        let Some(value) = self.value else {
            return Ok(false);
        };

        let observed: T = read_value(process, value.address).map_err(|error| error.to_string())?;
        if value.applied != Some(observed) {

            self.value = None;
            return Ok(false);

        }

        self.restore(process)

    }

    pub(super) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<bool, String> {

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
#[path = "../../../tests/unit/services/player_mods/leases/inline_tests.rs"]
mod tests;
