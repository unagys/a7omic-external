use super::*;

pub(super) fn read_config(path: &Path, fallback_profile: GameProfile) -> Result<LoadedConfig, String> {

    crate::games::require_available(fallback_profile)?;
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let raw = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
    if let Ok(file) = serde_json::from_slice::<ScopedConfigFile>(&bytes) {

        let payload_matches = matches!(
            (&file.profile, &file.payload),
            (GameProfile::Universal, ConfigPayload::Universal(_))
                | (GameProfile::BladeBall, ConfigPayload::BladeBall(_))
                | (
                    GameProfile::ViolenceDistrict,
                    ConfigPayload::ViolenceDistrict(_)
                )
        );
        if !matches!(file.version, 1 | config_version) || !payload_matches {
            return Err("config profile payload is invalid".to_string());
        }
        let mut loaded = LoadedConfig { profile: file.profile, payload: file.payload };
        loaded.migrate_runtime_v2(
            raw.as_ref().and_then(|value| value.pointer("/payload/settings/aimbot")),
            raw.as_ref().and_then(|value| value.pointer("/payload/settings/aim")),
        );
        return Ok(loaded);

    }
    if let Ok(file) = serde_json::from_slice::<LegacyConfigFile>(&bytes) {

        let payload = match file.profile {

            GameProfile::Universal => ConfigPayload::Universal(Box::new(file.settings.universal)),
            GameProfile::BladeBall => {
                ConfigPayload::BladeBall(Box::new(BladeBallConfig::from_settings(&file.settings)))
            }
            GameProfile::ViolenceDistrict => {
                ConfigPayload::ViolenceDistrict(Box::new(file.settings.violence_district))
            }
            GameProfile::Hypershoot => {
                return Err("game profile is unavailable".to_string());
            }

        };
        let mut loaded = LoadedConfig { profile: file.profile, payload };
        loaded.migrate_runtime_v2(
            raw.as_ref().and_then(|value| value.pointer("/settings/universal/aimbot")),
            raw.as_ref().and_then(|value| value.pointer("/settings/violence_district/aim")),
        );
        return Ok(loaded);

    }
    serde_json::from_slice::<AppSettings>(&bytes)
        .map(|settings| {

            let payload = match fallback_profile {

                GameProfile::Universal => ConfigPayload::Universal(Box::new(settings.universal)),
                GameProfile::BladeBall => {
                    ConfigPayload::BladeBall(Box::new(BladeBallConfig::from_settings(&settings)))
                }
                GameProfile::ViolenceDistrict => {
                    ConfigPayload::ViolenceDistrict(Box::new(settings.violence_district))
                }
                GameProfile::Hypershoot => {
                    unreachable!("unavailable profiles cannot be config fallbacks")
                }

            };
            let mut loaded = LoadedConfig { profile: fallback_profile, payload };
            loaded.migrate_runtime_v2(
                raw.as_ref().and_then(|value| value.pointer("/universal/aimbot")),
                raw.as_ref().and_then(|value| value.pointer("/violence_district/aim")),
            );
            loaded

        })
        .map_err(|error| format!("invalid config: {error}"))

}
