use super::*;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct AppSettings {
    pub application: ApplicationSettings,
    pub blade_ball: BladeBallSettings,
    pub universal: UniversalSettings,
    pub violence_district: ViolenceDistrictSettings,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BoundFeaturePatch {
    pub enabled: Option<bool>,
    pub keybind: Option<u16>,
    pub mode: Option<FeatureMode>,
    pub notify: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PlayerModsPatch {
    pub walkspeed_enabled: Option<bool>,
    pub walkspeed: Option<f32>,
    pub jump_power_enabled: Option<bool>,
    pub jump_power: Option<f32>,
    pub infinite_jump_enabled: Option<bool>,
    pub anti_fling_enabled: Option<bool>,
    pub camera_fov_enabled: Option<bool>,
    pub camera_fov_degrees: Option<f32>,
    pub noclip_enabled: Option<bool>,
    pub fly_enabled: Option<bool>,
    pub fly_speed: Option<f32>,
    pub spinbot_enabled: Option<bool>,
    pub spinbot_speed: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SettingsPatch {
    pub application: Option<ApplicationPatch>,
    pub blade_ball: Option<BladeBallPatch>,
    pub universal: Option<UniversalPatch>,
    pub violence_district: Option<ViolenceDistrictPatch>,
}

impl BoundFeatureSettings {
    pub(crate) fn apply(&mut self, patch: BoundFeaturePatch) -> Result<(), String> {
        set(&mut self.enabled, patch.enabled);
        set(&mut self.keybind, patch.keybind);
        set(&mut self.mode, patch.mode);
        set(&mut self.notify, patch.notify);
        self.validate("feature keybind")
    }

    pub(crate) fn validate(&self, label: &str) -> Result<(), String> {
        validate_optional_key(&format!("{label} keybind"), self.keybind)
    }
}

pub(crate) fn apply_bound(
    target: &mut BoundFeatureSettings,
    patch: Option<BoundFeaturePatch>,
) -> Result<(), String> {
    if let Some(patch) = patch {
        let mut next = target.clone();
        next.apply(patch)?;
        *target = next;
    }
    Ok(())
}

pub(crate) fn validate_fastflag_values(
    disable_shadows_value: i32,
    low_quality_value: i32,
) -> Result<(), String> {
    if !(0..=21).contains(&disable_shadows_value) {
        return Err("disable shadows value must be between 0 and 21".to_string());
    }
    if !(0..=255).contains(&low_quality_value) {
        return Err("low quality value must be between 0 and 255".to_string());
    }
    Ok(())
}

pub(crate) fn validate_custom_fastflags(
    values: &serde_json::Map<String, serde_json::Value>,
    excluded: &[String],
) -> Result<(), String> {
    fn valid_name(name: &str) -> bool {
        const PREFIXES: [&str; 8] = [
            "DFString", "DFFlag", "DFInt", "DFLog", "FString", "FFlag", "FInt", "FLog",
        ];

        PREFIXES.iter().any(|prefix| {
            name.strip_prefix(prefix).is_some_and(|suffix| {
                !suffix.is_empty()
                    && suffix
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '_')
            })
        })
    }

    for (name, value) in values {
        if !valid_name(name) {
            return Err(format!("invalid custom FastFlag name: {name}"));
        }
        let valid_integer = value
            .as_i64()
            .is_some_and(|value| i32::try_from(value).is_ok())
            || value
                .as_u64()
                .is_some_and(|value| u32::try_from(value).is_ok());
        if !value.is_boolean() && !valid_integer {
            return Err(format!(
                "custom FastFlag {name} must use a boolean or 32-bit integer value"
            ));
        }
    }
    for name in excluded {
        if !valid_name(name) {
            return Err(format!("invalid excluded FastFlag name: {name}"));
        }
    }

    Ok(())
}

pub(super) fn validate_key(label: &str, key: u16) -> Result<(), String> {
    if !(1..=254).contains(&key) || key == 0x07 {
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
