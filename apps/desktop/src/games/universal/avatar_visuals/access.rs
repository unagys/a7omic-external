use super::HeadTarget;
use crate::process::{ProcessIo, read_value};

pub(super) fn read_modifier(process: &dyn ProcessIo, target: HeadTarget) -> Result<f32, String> {

    let value = read_raw_modifier(process, target)?;
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err("Avatar transparency modifier is invalid".to_string());
    }
    Ok(value)

}

pub(super) fn read_raw_modifier(process: &dyn ProcessIo, target: HeadTarget) -> Result<f32, String> {

    read_value(process, target.modifier_address()?).map_err(error)

}

pub(super) fn partial_value(from: f32, to: f32, current: f32) -> bool {

    // retain ownership of a failed transfer's possible byte prefixes.
    let original = from.to_ne_bytes();
    let desired = to.to_ne_bytes();
    (0..=4).any(|count| {

        let mut partial = original;
        partial[..count].copy_from_slice(&desired[..count]);
        current.to_ne_bytes() == partial

    })

}

pub(super) fn pointer(process: &dyn ProcessIo, base: usize, offset: usize) -> Result<usize, String> {

    let value: usize = read_value(process, address(base, offset)?).map_err(error)?;
    if value != 0 && !(0x1000..0x0000_8000_0000_0000).contains(&value) {
        return Err("Avatar pointer is invalid".to_string());
    }
    Ok(value)

}

pub(super) fn address(base: usize, offset: usize) -> Result<usize, String> {

    if !(0x1000..0x0000_8000_0000_0000).contains(&base) {
        return Err("Avatar base address is invalid".to_string());
    }
    base.checked_add(offset).ok_or_else(|| "Avatar address overflowed".to_string())

}

pub(super) fn error(error: impl std::fmt::Display) -> String {

    error.to_string()

}
