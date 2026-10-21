use super::*;

struct TempPresets(PathBuf);

impl TempPresets {
    fn new() -> Self {

        let path = std::env::temp_dir().join(format!("fastflag-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path)

    }
}

impl Drop for TempPresets {
    fn drop(&mut self) {

        std::fs::remove_dir_all(&self.0).unwrap();

    }
}

#[test]
fn accepts_boolean_and_integer_strings_with_existing_limits() {

    for (input, expected) in [
        ("True", 1),
        ("FALSE", 0),
        ("42", 42),
        ("-1", u32::MAX),
        ("4294967295", u32::MAX),
    ] {
        assert_eq!(flag_bytes(&Value::from(input)).unwrap(), expected.to_le_bytes());
    }
    for input in ["4294967296", "-2147483649", "1.5", "enabled", ""] {
        assert!(flag_bytes(&Value::from(input)).is_err());
    }
    assert!(parse_preset(r#"{"ImproveGraphics":"True"}"#).is_ok());
    for input in ["[]", "null", r#"{"flag":{}}"#, r#"{"flag":1.5}"#, r#"{"":true}"#] {
        assert!(parse_preset(input).is_err());
    }

}

#[test]
fn reads_latest_file_and_rejects_partial_or_oversized_json() {

    let directory = TempPresets::new();
    let asset = preset_assets[8];
    let path = directory.0.join(asset.file);
    assert_eq!(load_preset(&directory.0, asset).unwrap(), parse_preset(asset.json).unwrap());
    std::fs::write(&path, r#"{"FFlagDebugDisplayFPS":"True"}"#).unwrap();
    assert_eq!(load_preset(&directory.0, asset).unwrap()["FFlagDebugDisplayFPS"], "True");
    std::fs::write(&path, r#"{"FFlagDebugDisplayFPS":false}"#).unwrap();
    assert_eq!(load_preset(&directory.0, asset).unwrap()["FFlagDebugDisplayFPS"], false);
    std::fs::write(&path, "{").unwrap();
    assert!(load_preset(&directory.0, asset).is_err());
    std::fs::write(&path, " ".repeat(max_json_bytes as usize + 1)).unwrap();
    assert!(load_preset(&directory.0, asset).unwrap_err().contains("1 MiB"));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(load_preset(&directory.0, asset).unwrap(), parse_preset(asset.json).unwrap());

}

#[test]
fn worker_reads_only_selected_files_and_observes_replacement() {

    let directory = TempPresets::new();
    let asset = preset_assets[8];
    std::fs::write(directory.0.join(preset_assets[0].file), "invalid").unwrap();
    std::fs::write(directory.0.join(asset.file), r#"{"FFlagDebugDisplayFPS":true}"#).unwrap();
    let mut reload = PresetReload::spawn(directory.0.clone()).unwrap();
    let mut selected = [false; 10];
    selected[8] = true;
    assert!(reload.poll(selected).unwrap().is_none());
    let batch = reload.results.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(batch.len(), 1);
    assert_eq!(batch[0].1.as_ref().unwrap()["FFlagDebugDisplayFPS"], true);
    reload.pending = false;
    let replacement = directory.0.join("replacement.json");
    std::fs::write(&replacement, r#"{"FFlagDebugDisplayFPS":false}"#).unwrap();
    std::fs::remove_file(directory.0.join(asset.file)).unwrap();
    std::fs::rename(replacement, directory.0.join(asset.file)).unwrap();
    assert!(reload.poll(selected).unwrap().is_none());
    let batch = reload.results.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(batch[0].1.as_ref().unwrap()["FFlagDebugDisplayFPS"], false);

}
