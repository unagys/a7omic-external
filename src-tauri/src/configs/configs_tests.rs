use super::*;

#[test]
fn validates_config_names() {
    assert!(validate_name("Default Auto Load").is_ok());
    assert!(validate_name("universal_1").is_ok());
    assert!(validate_name("../escape").is_err());
    assert!(validate_name("bad/name").is_err());
    assert!(validate_name("").is_err());
}

#[test]
fn config_path_stays_inside_the_universal_directory() {
    let path = config_path("Default", GameProfile::Universal).unwrap();
    let directory = profile_directory(GameProfile::Universal).unwrap();
    assert_eq!(path.parent(), Some(directory.as_path()));
}

#[test]
fn universal_config_only_replaces_universal_settings() {
    let mut current = AppSettings::default();
    current.application.preferences.behavior.display_fps = true;
    let original_application = current.application.clone();
    let mut universal = crate::settings::UniversalSettings::default();
    universal.aimbot.enabled = true;

    LoadedConfig {
        profile: GameProfile::Universal,
        payload: ConfigPayload::Universal(Box::new(universal.clone())),
    }
    .apply_to(&mut current);

    assert_eq!(current.universal, universal);
    assert_eq!(current.application, original_application);
}

#[test]
fn scoped_config_round_trip_keeps_universal_payload() {
    let file = ScopedConfigFile {
        version: __config_version,
        profile: GameProfile::Universal,
        payload: ConfigPayload::Universal(Box::default()),
    };
    let encoded = serde_json::to_vec(&file).unwrap();
    let decoded: ScopedConfigFile = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(decoded.profile, GameProfile::Universal);
    assert!(matches!(decoded.payload, ConfigPayload::Universal(_)));
}
