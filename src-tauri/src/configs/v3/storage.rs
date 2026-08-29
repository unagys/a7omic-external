use super::*;

pub(super) fn envelope(name: &str, scope: ConfigScope, settings: &AppSettings) -> ConfigEnvelope {
    let mut value = ConfigEnvelope {
        format: __FORMAT.to_string(),
        version: __VERSION,
        scope,
        name: name.to_string(),
        created_at_ms: unix_ms(),
        application: None,
        profiles: ConfigProfiles::default(),
    };
    match scope {
        ConfigScope::Settings => value.application = Some(settings.application.clone()),
        ConfigScope::Universal => value.profiles.universal = Some(settings.universal.clone()),
        ConfigScope::BladeBall => {
            value.profiles.blade_ball = Some(BladeBallConfig::from_settings(settings));
        }
        ConfigScope::ViolenceDistrict => {
            value.profiles.violence_district = Some(settings.violence_district.clone());
        }
        ConfigScope::Bundle => {
            value.application = Some(settings.application.clone());
            value.profiles.universal = Some(settings.universal.clone());
            value.profiles.blade_ball = Some(BladeBallConfig::from_settings(settings));
            value.profiles.violence_district = Some(settings.violence_district.clone());
        }
    }
    value
}

pub(super) fn validate_envelope(value: &ConfigEnvelope) -> Result<(), String> {
    if value.format != __FORMAT {
        return Err("format must be a7omic_config".to_string());
    }
    if value.version != __VERSION {
        return Err(format!("version {} is unsupported", value.version));
    }
    validate_name(&value.name)?;
    let application = value.application.is_some();
    let universal = value.profiles.universal.is_some();
    let blade_ball = value.profiles.blade_ball.is_some();
    let violence = value.profiles.violence_district.is_some();
    let valid = match value.scope {
        ConfigScope::Settings => application && !universal && !blade_ball && !violence,
        ConfigScope::Universal => !application && universal && !blade_ball && !violence,
        ConfigScope::BladeBall => !application && !universal && blade_ball && !violence,
        ConfigScope::ViolenceDistrict => !application && !universal && !blade_ball && violence,
        ConfigScope::Bundle => application && universal && blade_ball && violence,
    };
    if !valid {
        return Err("scope payload does not match the declared scope".to_string());
    }
    let mut check = AppSettings::default();
    apply_envelope(value.clone(), &mut check);
    check.validate_for_persistence()
}

pub(super) fn apply_envelope(value: ConfigEnvelope, settings: &mut AppSettings) {
    if let Some(application) = value.application {
        settings.application = application;
    }
    if let Some(universal) = value.profiles.universal {
        settings.universal = universal;
    }
    if let Some(blade_ball) = value.profiles.blade_ball {
        blade_ball.apply_to(settings);
    }
    if let Some(violence) = value.profiles.violence_district {
        settings.violence_district = violence;
    }
}

pub(super) fn affected_scopes(value: &ConfigEnvelope) -> Vec<ConfigScope> {
    let mut scopes = Vec::new();
    if value.application.is_some() {
        scopes.push(ConfigScope::Settings);
    }
    if value.profiles.universal.is_some() {
        scopes.push(ConfigScope::Universal);
    }
    if value.profiles.blade_ball.is_some() {
        scopes.push(ConfigScope::BladeBall);
    }
    if value.profiles.violence_district.is_some() {
        scopes.push(ConfigScope::ViolenceDistrict);
    }
    scopes
}

pub(super) fn change_labels(value: &ConfigEnvelope) -> Vec<String> {
    affected_scopes(value)
        .into_iter()
        .map(|scope| format!("replace {} settings", scope.directory()))
        .collect()
}

pub(super) fn decode_import(bytes: &[u8]) -> Result<(ConfigEnvelope, bool), String> {
    let raw = serde_json::from_slice::<serde_json::Value>(bytes)
        .map_err(|error| format!("invalid config JSON: {error}"))?;
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    match serde_path_to_error::deserialize::<_, ConfigEnvelope>(&mut deserializer) {
        Ok(value) => return Ok((value, false)),
        Err(v3_error) => {
            if raw.get("format").is_some() {
                return Err(format!(
                    "invalid config at {}: {}",
                    v3_error.path(),
                    v3_error.inner()
                ));
            }
            if let Ok(file) = serde_json::from_slice::<ScopedConfigFile>(bytes) {
                let mut settings = AppSettings::default();
                super::super::LoadedConfig {
                    profile: file.profile,
                    payload: file.payload,
                }
                .apply_to(&mut settings);
                let scope = ConfigScope::from_profile(file.profile);
                return Ok((envelope("imported config", scope, &settings), true));
            }
            let looks_like_settings = raw.get("application").is_some()
                || raw.get("universal").is_some()
                || raw.get("auto_parry").is_some()
                || raw.get("misc").is_some();
            if looks_like_settings
                && let Ok(settings) = serde_json::from_slice::<AppSettings>(bytes)
            {
                return Ok((
                    envelope("imported config", ConfigScope::Bundle, &settings),
                    true,
                ));
            }
            return Err(format!(
                "invalid config at {}: {}",
                v3_error.path(),
                v3_error.inner()
            ));
        }
    }
}

pub(super) fn write_envelope(value: &ConfigEnvelope) -> Result<(), String> {
    let path = config_path(&value.name, value.scope)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    write_atomic(&path, &bytes)
}

pub(super) fn read_envelope(path: &Path) -> Result<ConfigEnvelope, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let mut deserializer = serde_json::Deserializer::from_slice(&bytes);
    serde_path_to_error::deserialize(&mut deserializer)
        .map_err(|error| format!("invalid config at {}: {}", error.path(), error.inner()))
}

pub(super) fn entry_for(path: &Path, value: &ConfigEnvelope) -> Result<ConfigEntryDto, String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    let modified_at_ms = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_millis() as u64)
        .unwrap_or_default();
    let meta = read_meta()?.unwrap_or_default();
    Ok(ConfigEntryDto {
        id: format!("{}:{}", value.scope.directory(), value.name),
        name: value.name.clone(),
        scope: value.scope,
        profile: value.scope.profile(),
        modified_at_ms,
        size: metadata.len(),
        version: __VERSION,
        auto_load: meta.auto_load.get(&value.scope) == Some(&value.name),
    })
}

pub(super) fn root_directory() -> Result<PathBuf, String> {
    Ok(config_directory()?.join("v3"))
}

pub(super) fn scope_directory(scope: ConfigScope) -> Result<PathBuf, String> {
    Ok(root_directory()?.join(scope.directory()))
}

pub(super) fn config_path(name: &str, scope: ConfigScope) -> Result<PathBuf, String> {
    validate_name(name)?;
    Ok(scope_directory(scope)?.join(format!("{name}.json")))
}

pub(super) fn meta_path() -> Result<PathBuf, String> {
    Ok(root_directory()?.join("config_meta.json"))
}

pub(super) fn read_meta() -> Result<Option<ConfigMetaV3>, String> {
    let path = meta_path()?;
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| format!("invalid v3 config metadata: {error}"))
}

pub(super) fn write_meta(value: &ConfigMetaV3) -> Result<(), String> {
    let path = meta_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    write_atomic(&path, &bytes)
}

pub(super) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
