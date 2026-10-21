use crate::offsets;
use crate::process::{ProcessMemory, read_value, write_value};
use crate::sdk::read_string;

#[derive(Clone, Debug)]
struct LeaseValue {
    address: usize,
    original: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StringLease {
    value: Option<LeaseValue>,
}

impl StringLease {
    pub(crate) fn apply(
        &mut self,
        process: &dyn ProcessMemory,
        address: usize,
        requested: &str,
    ) -> Result<bool, String> {

        if self.value.as_ref().is_some_and(|value| value.address != address) {
            self.restore(process)?;
        }

        if self.value.is_none() {
            self.value = Some(LeaseValue {
                address,
                original: read_string(process, address).map_err(|error| error.to_string())?,
            });
        }

        for _ in 0..2 {

            write_existing_string(process, address, requested)?;
            if read_string(process, address).ok().as_deref() == Some(requested) {
                return Ok(true);
            }

        }

        Err("string modifier read-back did not match the requested value".to_string())

    }

    pub(crate) fn ensure(
        &mut self,
        process: &dyn ProcessMemory,
        address: usize,
        requested: &str,
    ) -> Result<bool, String> {

        if self.value.as_ref().is_some_and(|value| value.address == address)
            && read_string(process, address).ok().as_deref() == Some(requested)
        {
            return Ok(false);
        }
        self.apply(process, address, requested)

    }

    pub(crate) fn restore(&mut self, process: &dyn ProcessMemory) -> Result<bool, String> {

        let Some(value) = self.value.as_ref() else {
            return Ok(false);
        };

        write_existing_string(process, value.address, &value.original)?;
        if read_string(process, value.address).ok().as_deref() != Some(value.original.as_str()) {
            return Err("string modifier restore read-back did not match the captured value".into());
        }

        self.value = None;
        Ok(true)

    }
}

fn write_existing_string(process: &dyn ProcessMemory, address: usize, value: &str) -> Result<(), String> {

    if address == 0 || value.len() > 255 || value.as_bytes().contains(&0) {
        return Err("string modifier value or address is invalid".to_string());
    }

    let length_address = address
        .checked_add(offsets::misc::__string_length)
        .ok_or_else(|| "string modifier address overflowed".to_string())?;
    let current_length = read_value::<u64>(process, length_address).map_err(|error| error.to_string())? as usize;
    if current_length > 255 {
        return Err("string modifier layout is invalid".to_string());
    }

    let inline = current_length < 16;
    let capacity = if inline {
        15
    } else {

        let capacity_address = length_address
            .checked_add(std::mem::size_of::<u64>())
            .ok_or_else(|| "string modifier capacity address overflowed".to_string())?;
        let capacity = read_value::<u64>(process, capacity_address).map_err(|error| error.to_string())? as usize;
        if !(current_length..=4_096).contains(&capacity) {
            return Err("string modifier capacity is invalid".to_string());
        }
        capacity

    };

    if value.len() > capacity || (!inline && value.len() < 16) {
        return Err(format!(
            "string modifier requires {} bytes but the existing Roblox allocation holds {capacity}",
            value.len()
        ));
    }

    let data_address = if inline {
        address
    } else {
        read_value::<usize>(process, address).map_err(|error| error.to_string())?
    };
    if data_address == 0 {
        return Err("string modifier storage is invalid".to_string());
    }

    let span = current_length.max(value.len()) + 1;
    let mut original = vec![0_u8; span];
    process.read_bytes(data_address, &mut original).map_err(|error| error.to_string())?;

    let mut changed = original.clone();
    changed[..value.len()].copy_from_slice(value.as_bytes());
    changed[value.len()..].fill(0);
    process.write_bytes(data_address, &changed).map_err(|error| error.to_string())?;

    if let Err(error) = write_value(process, length_address, &(value.len() as u64)) {

        let _ = process.write_bytes(data_address, &original);
        return Err(error.to_string());

    }

    if read_string(process, address).ok().as_deref() == Some(value) {
        return Ok(());
    }

    let _ = write_value(process, length_address, &(current_length as u64));
    let _ = process.write_bytes(data_address, &original);
    Err("string modifier write did not persist".to_string())

}

#[cfg(test)]
#[path = "../../tests/unit/services/string_lease/inline_tests.rs"]
mod tests;
