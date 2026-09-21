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

#[test]
fn legacy_team_check_migrates_for_every_named_config_shape() {
    let directory = std::env::temp_dir().join(format!(
        "a7omic-config-team-esp-migration-{}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).unwrap();
    let fixtures = [
        (
            "scoped",
            serde_json::to_value(ScopedConfigFile {
                version: __config_version,
                profile: GameProfile::Universal,
                payload: ConfigPayload::Universal(Box::default()),
            })
            .unwrap(),
            "/payload/settings/esp",
        ),
        (
            "legacy",
            serde_json::json!({
                "profile": GameProfile::Universal,
                "settings": AppSettings::default(),
            }),
            "/settings/universal/esp",
        ),
        (
            "settings",
            serde_json::to_value(AppSettings::default()).unwrap(),
            "/universal/esp",
        ),
    ];

    for (label, mut raw, esp_path) in fixtures {
        let esp = raw
            .pointer_mut(esp_path)
            .and_then(serde_json::Value::as_object_mut)
            .unwrap();
        esp.remove("team_esp");
        esp.insert("team_check".to_string(), serde_json::Value::Bool(false));
        let path = directory.join(format!("{label}.json"));
        fs::write(&path, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();

        for _ in 0..2 {
            let mut settings = AppSettings::default();
            read_config(&path, GameProfile::Universal)
                .unwrap()
                .apply_to(&mut settings);
            assert!(settings.universal.esp.team_esp, "legacy {label} config");
        }

        raw.pointer_mut(esp_path).unwrap()["team_esp"] = serde_json::Value::Bool(false);
        fs::write(&path, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        let mut settings = AppSettings::default();
        read_config(&path, GameProfile::Universal)
            .unwrap()
            .apply_to(&mut settings);
        assert!(!settings.universal.esp.team_esp, "explicit {label} config");

        fs::remove_file(path).unwrap();
    }
    fs::remove_dir(directory).unwrap();
}
