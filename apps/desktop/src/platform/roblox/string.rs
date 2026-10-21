use crate::offsets;
use crate::process::{ProcessError, ProcessIo, read_value};

use super::add;

pub fn read_string(process: &dyn ProcessIo, address: usize) -> Result<String, ProcessError> {

    if address == 0 {
        return Err(ProcessError::InvalidString);
    }

    let length: u64 = read_value(process, add(address, offsets::misc::string_length())?)?;
    if length > 255 {
        return Err(ProcessError::InvalidString);
    }

    let data = if length >= 16 {
        read_value(process, address)?
    } else {
        address
    };
    let mut bytes = vec![0; length as usize];
    process.read_bytes(data, &mut bytes)?;

    String::from_utf8(bytes).map_err(|_| ProcessError::InvalidString)

}
