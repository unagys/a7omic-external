use super::*;
use crate::settings::UniversalFastFlagSettings;

const __MAX_CUSTOM: usize = 256;
const __MAX_EXCLUDED: usize = 256;
const __MAX_NAME: usize = 96;

pub(crate) fn merge_global(
    mut profile: FastFlagSettings,
    global: &UniversalFastFlagSettings,
) -> FastFlagSettings {
    profile.custom_values.extend(global.custom_values.clone());
    for name in &global.excluded_flags {
        if !profile.excluded_flags.contains(name) {
            profile.excluded_flags.push(name.clone());
        }
    }
    profile
}

pub(crate) fn valid_flag_name(name: &str) -> bool {
    let suffix = __PREFIXES
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix));
    let Some(suffix) = suffix else {
        return false;
    };

    !suffix.is_empty()
        && name.len() <= __MAX_NAME
        && suffix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(crate) fn validate_values(
    custom: &serde_json::Map<String, Value>,
    excluded: &[String],
) -> Result<(), String> {
    if custom.len() > __MAX_CUSTOM || excluded.len() > __MAX_EXCLUDED {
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

pub(crate) fn configured_values(
    settings: &FastFlagSettings,
) -> Result<serde_json::Map<String, Value>, String> {
    validate_values(&settings.custom_values, &settings.excluded_flags)?;
    let selected = enabled(settings);
    let mut merged = serde_json::Map::new();

    for (index, asset) in __ASSETS.iter().enumerate() {
        if !selected[index] {
            continue;
        }
        let mut values: serde_json::Map<String, Value> =
            serde_json::from_str(asset.json).map_err(|error| format!("{}: {error}", asset.file))?;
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
            values.insert(
                "FIntDebugFRMQualityLevelOverride".to_string(),
                Value::from(settings.disable_shadows_value),
            );
        }
        FastFlagPreset::LowQuality => {
            values.insert(
                "FIntDebugTextureManagerSkipMips".to_string(),
                Value::from(settings.low_quality_value),
            );
        }
        _ => {}
    }
}

#[cfg(test)]
mod global_tests {
    use super::*;

    #[test]
    fn merge_keeps_profile_presets_and_global_custom_wins() {
        let mut profile = FastFlagSettings {
            fps_boost: true,
            disable_shadows: true,
            disable_shadows_value: 7,
            ..Default::default()
        };
        profile
            .custom_values
            .insert("FFlagExample".to_string(), Value::Bool(false));
        let mut global = UniversalFastFlagSettings::default();
        global.fps_boost = false;
        global.disable_shadows_value = 1;
        global
            .custom_values
            .insert("FFlagExample".to_string(), Value::Bool(true));

        let merged = merge_global(profile, &global);
        assert!(merged.fps_boost);
        assert!(merged.disable_shadows);
        assert_eq!(merged.disable_shadows_value, 7);
        assert_eq!(merged.custom_values["FFlagExample"], Value::Bool(true));
        assert_eq!(
            configured_values(&merged).unwrap()["FFlagExample"],
            Value::Bool(true)
        );
    }

    #[test]
    fn global_exclusions_mask_presets_and_custom_values() {
        let mut profile = FastFlagSettings {
            fps_boost: true,
            ..Default::default()
        };
        profile
            .custom_values
            .insert("FFlagProfileOnly".to_string(), Value::Bool(true));
        profile.excluded_flags.push("FFlagProfileOnly".to_string());
        let mut global = UniversalFastFlagSettings::default();
        global
            .custom_values
            .insert("FFlagGlobalOnly".to_string(), Value::Bool(true));
        global.excluded_flags.push("FFlagGlobalOnly".to_string());
        global.excluded_flags.push("FFlagProfileOnly".to_string());
        global
            .excluded_flags
            .push("FFlagDebugGraphicsPreferD3D11".to_string());

        let merged = merge_global(profile, &global);
        assert_eq!(merged.excluded_flags.len(), 3);
        assert!(merged.fps_boost);
        let values = configured_values(&merged).unwrap();
        assert!(!values.contains_key("FFlagProfileOnly"));
        assert!(!values.contains_key("FFlagGlobalOnly"));
        assert!(!values.contains_key("FFlagDebugGraphicsPreferD3D11"));
    }
}
