#![allow(non_upper_case_globals)]

use super::*;
use crate::settings::UniversalFastFlagSettings;

const max_custom: usize = 256;
const max_excluded: usize = 256;
const max_name: usize = 96;

pub(crate) fn merge_global(mut profile: FastFlagSettings, global: &UniversalFastFlagSettings) -> FastFlagSettings {

    profile.custom_values.extend(global.custom_values.clone());
    for name in &global.excluded_flags {
        if !profile.excluded_flags.contains(name) {
            profile.excluded_flags.push(name.clone());
        }
    }
    profile

}

pub(crate) fn valid_flag_name(name: &str) -> bool {

    let suffix = flag_prefixes.iter().find_map(|prefix| name.strip_prefix(prefix));
    let Some(suffix) = suffix else {
        return false;
    };

    !suffix.is_empty()
        && name.len() <= max_name
        && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')

}

pub(crate) fn validate_values(custom: &serde_json::Map<String, Value>, excluded: &[String]) -> Result<(), String> {

    if custom.len() > max_custom || excluded.len() > max_excluded {
        return Err("FastFlag selection exceeds the 256 flag limit".to_string());
    }

    for (name, value) in custom {

        if !valid_flag_name(name) {
            return Err(format!("Invalid FastFlag name: {name}"));
        }
        flag_bytes(value).map_err(|error| format!("{name}: {error}"))?;

    }
    for name in excluded {
        if !valid_flag_name(name) {
            return Err(format!("Invalid excluded FastFlag name: {name}"));
        }
    }

    Ok(())

}

pub(crate) fn configured_values(settings: &FastFlagSettings) -> Result<serde_json::Map<String, Value>, String> {

    validate_values(&settings.custom_values, &settings.excluded_flags)?;
    let selected = enabled(settings);
    let mut merged = serde_json::Map::new();
    let directory = preset_directory()?;

    for (index, asset) in preset_assets.iter().enumerate() {

        if !selected[index] {
            continue;
        }
        let mut values = load_preset(&directory, *asset)?
            .as_object()
            .cloned()
            .ok_or_else(|| format!("{} must contain a JSON object", asset.file))?;
        apply_dynamic_values(&mut values, asset.preset, settings);
        merged.extend(values);

    }
    merged.extend(settings.custom_values.clone());
    for name in &settings.excluded_flags {
        merged.remove(name);
    }

    Ok(merged)

}

pub(super) fn apply_dynamic_values(
    values: &mut serde_json::Map<String, Value>,
    preset: FastFlagPreset,
    settings: &FastFlagSettings,
) {

    match preset {

        FastFlagPreset::DisableShadows => {
            values.insert("FIntDebugFRMQualityLevelOverride".to_string(), Value::from(settings.disable_shadows_value));
        }
        FastFlagPreset::LowQuality => {
            values.insert("FIntDebugTextureManagerSkipMips".to_string(), Value::from(settings.low_quality_value));
        }
        _ => {}

    }

}

#[cfg(test)]
#[path = "../../../tests/unit/services/fastflags/configured/inline_global_tests.rs"]
mod global_tests;
