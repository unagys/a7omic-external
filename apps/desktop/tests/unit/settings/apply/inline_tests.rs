use super::*;

fn test_directory(label: &str) -> PathBuf {

    let sequence = temp_sequence.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fatomic-settings-{label}-{}-{sequence}",
        std::process::id()
    ))

}

#[test]
fn old_humanizer_settings_enable_multiplier_timing_on_load() {

    let directory = test_directory("humanizer-migration");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("settings.json");
    let mut value = serde_json::to_value(AppSettings::default()).unwrap();
    let auto_parry = value["auto_parry"].as_object_mut().unwrap();
    auto_parry.insert("accuracy".to_string(), serde_json::json!(0.0));
    auto_parry.insert("humanizer_enabled".to_string(), serde_json::json!(true));
    auto_parry.remove("multiplier_timing");
    auto_parry.remove("randomized_accuracy_min");
    auto_parry.remove("randomized_accuracy_max");
    let encoded = serde_json::to_vec(&value).unwrap();
    fs::write(&path, encoded).unwrap();

    let (settings, migrated) = load_path(&path).unwrap();
    assert!(!migrated);
    assert!(settings.auto_parry.multiplier_timing);
    assert_eq!(settings.auto_parry.accuracy, 1.5);
    assert_eq!(settings.auto_parry.randomized_accuracy_min, 1.5);
    assert_eq!(settings.auto_parry.randomized_accuracy_max, 2.0);

    fs::remove_file(&path).unwrap();
    fs::remove_dir(directory).unwrap();

}

#[test]
fn runtime_v2_migration_is_atomic_backed_up_and_idempotent() {

    let directory = test_directory("migration");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("settings.json");
    let backup = directory.join(runtime_v2_backup);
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
fn invalid_settings_leave_the_original_file_untouched() {

    let directory = test_directory("invalid");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("settings.json");
    let original = br#"{"universal":{"aimbot":{"output_mode":"broken"}}}"#;
    fs::write(&path, original).unwrap();

    assert!(load_path(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(!directory.join(runtime_v2_backup).exists());

    fs::remove_file(path).unwrap();
    fs::remove_dir(directory).unwrap();

}

#[test]
fn legacy_fury_flood_rate_loads_as_the_smooth_default() {

    let directory = test_directory("fury-rate");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("settings.json");
    let mut value = serde_json::to_value(AppSettings::default()).unwrap();
    value["auto_spam"].as_object_mut().unwrap().remove("slashes_fury_kps");
    value["auto_spam"]["slashes_fury_rps"] = serde_json::json!(1_000);
    fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();

    let (settings, _) = load_path(&path).unwrap();

    assert_eq!(settings.auto_spam.slashes_fury_rps, 500);

    fs::remove_file(path).unwrap();
    fs::remove_dir(directory).unwrap();

}
