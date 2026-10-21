use super::*;

pub(super) fn find_offset(name: &str) -> Option<usize> {

    offsets::fastflags::flags()
        .binary_search_by_key(&name, |(flag, _)| *flag)
        .ok()
        .map(|index| offsets::fastflags::flags()[index].1)

}

pub(super) fn flag_name(name: &str) -> &str {

    flag_prefixes.iter().find_map(|prefix| name.strip_prefix(prefix)).unwrap_or(name)

}

pub(super) fn flag_bytes(value: &Value) -> Result<[u8; 4], String> {

    if let Some(value) = value.as_str() {

        let value = value.trim();
        if value.eq_ignore_ascii_case("true") {
            return Ok(1_u32.to_le_bytes());
        }
        if value.eq_ignore_ascii_case("false") {
            return Ok(0_u32.to_le_bytes());
        }
        if let Ok(value) = value.parse::<i64>() {
            return flag_bytes(&Value::from(value));
        }
        if let Ok(value) = value.parse::<u64>() {
            return flag_bytes(&Value::from(value));
        }

    }
    if let Some(value) = value.as_bool() {
        return Ok(u32::from(value).to_le_bytes());
    }
    if let Some(value) = value.as_i64() {

        if value < i32::MIN as i64 || value > u32::MAX as i64 {
            return Err("FastFlag integer must fit 32 bits".to_string());
        }
        return Ok((value as u32).to_le_bytes());

    }
    if let Some(value) = value.as_u64() {

        if value > u32::MAX as u64 {
            return Err("FastFlag integer must fit 32 bits".to_string());
        }
        return Ok((value as u32).to_le_bytes());

    }
    Err("only boolean and 32-bit integer FastFlags or their string forms are supported".to_string())

}

pub(super) fn enabled(settings: &FastFlagSettings) -> [bool; 10] {

    [
        settings.fps_boost,
        settings.gray_sky,
        settings.force_region,
        settings.lag_ball,
        settings.disable_shadows,
        settings.hide_gui,
        settings.ping_boost,
        settings.low_quality,
        settings.display_roblox_fps,
        settings.fps_ping_boost_streamable,
    ]

}

pub(super) fn unix_ms() -> u64 {

    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64

}
