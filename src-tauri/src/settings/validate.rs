pub(super) fn validate_key(label: &str, key: u16) -> Result<(), String> {
    if !(1..=254).contains(&key) {
        return Err(format!("{label} must be a valid virtual key"));
    }
    Ok(())
}

pub(super) fn validate_optional_key(label: &str, key: u16) -> Result<(), String> {
    if key == 0 {
        return Ok(());
    }

    validate_key(label, key)
}

pub(super) fn validate_float(
    label: &str,
    value: f32,
    minimum: f32,
    maximum: f32,
) -> Result<(), String> {
    if !value.is_finite() || !(minimum..=maximum).contains(&value) {
        return Err(format!("{label} must be between {minimum} and {maximum}"));
    }

    Ok(())
}

pub(super) fn validate_spam(label: &str, key: u16, rps: u16) -> Result<(), String> {
    validate_key(&format!("{label} keybind"), key)?;
    if !(50..=1_000).contains(&rps) {
        return Err(format!("{label} RPS must be between 50 and 1000"));
    }
    Ok(())
}

pub(super) fn set<T>(target: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *target = value;
    }
}

pub(super) fn set_color(target: &mut String, value: Option<String>) -> Result<(), String> {
    if let Some(value) = value {
        let valid = value.len() == 7
            && value.starts_with('#')
            && value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit);
        if !valid {
            return Err("color must use #RRGGBB".to_string());
        }
        *target = value.to_ascii_uppercase();
    }

    Ok(())
}
