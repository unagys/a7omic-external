use super::*;

fn test_directory(label: &str) -> PathBuf {

    let sequence = __temp_sequence.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "a7omic-settings-{label}-{}-{sequence}",
        std::process::id()
    ))

}

#[test]
fn runtime_v2_migration_is_atomic_backed_up_and_idempotent() {

    let directory = test_directory("migration");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("settings.json");
    let backup = directory.join(__runtime_v2_backup);
    let legacy = serde_json::to_vec_pretty(&serde_json::json!({
        "universal": {
            "aimbot": {
                "aiming_method": "memory",
                "smoothness": 0.3,
                "smoothness_multiplier": 1.8
            }
        }
    }))
    .unwrap();
    fs::write(&path, &legacy).unwrap();

    let (settings, migrated) = load_path(&path).unwrap();
    assert!(migrated);
    migrate_file(&path, &settings).unwrap();

    assert_eq!(fs::read(&backup).unwrap(), legacy);
    let canonical = serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap();
    let aimbot = canonical.pointer("/universal/aimbot").unwrap();
    assert_eq!(aimbot.get("output_mode").unwrap(), "camera_smooth");
    assert_eq!(aimbot.get("sensitivity").unwrap(), 1.8);
    assert!(aimbot.get("aiming_method").is_none());
    assert!(aimbot.get("smoothness_multiplier").is_none());

    let (_, migrated_again) = load_path(&path).unwrap();
    assert!(!migrated_again);
    assert_eq!(fs::read(&backup).unwrap(), legacy);

    fs::remove_file(path).unwrap();
    fs::remove_file(backup).unwrap();
    fs::remove_dir(directory).unwrap();

}

#[test]
fn legacy_team_check_migrates_only_when_team_esp_is_absent() {

    let directory = test_directory("team-esp-migration");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("settings.json");
    let backup = directory.join(__runtime_v2_backup);
    let mut legacy = serde_json::to_value(AppSettings::default()).unwrap();
    let esp = legacy.pointer_mut("/universal/esp").and_then(serde_json::Value::as_object_mut).unwrap();
    esp.remove("team_esp");
    esp.insert("team_check".to_string(), serde_json::Value::Bool(false));
    fs::write(&path, serde_json::to_vec_pretty(&legacy).unwrap()).unwrap();

    let (settings, migrated) = load_path(&path).unwrap();
    assert!(migrated);
    assert!(settings.universal.esp.team_esp);
    migrate_file(&path, &settings).unwrap();

    let (settings, migrated_again) = load_path(&path).unwrap();
    assert!(!migrated_again);
    assert!(settings.universal.esp.team_esp);

    let mut explicit = serde_json::to_value(settings).unwrap();
    explicit["universal"]["esp"]["team_esp"] = serde_json::Value::Bool(false);
    fs::write(&path, serde_json::to_vec_pretty(&explicit).unwrap()).unwrap();
    let (settings, explicit_migrated) = load_path(&path).unwrap();
    assert!(!explicit_migrated);
    assert!(!settings.universal.esp.team_esp);

    fs::remove_file(path).unwrap();
    fs::remove_file(backup).unwrap();
    fs::remove_dir(directory).unwrap();

}

#[test]
fn invalid_settings_leave_the_original_file_untouched() {

    let directory = test_directory("invalid");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("settings.json");
    let original = br#"{"universal":{"aimbot":{"output_mode":"broken"}}}"#;
    fs::write(&path, original).unwrap();

    assert!(load_path(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(!directory.join(__runtime_v2_backup).exists());

    fs::remove_file(path).unwrap();
    fs::remove_dir(directory).unwrap();

}
