use super::*;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use crate::process::ProcessError;

    use super::*;

    #[derive(Default)]
    struct FakeMemory {
        bytes: Mutex<HashMap<usize, u8>>,
        fail_once_at: Mutex<Option<usize>>,
    }

    impl FakeMemory {
        fn set(&self, address: usize, value: [u8; 4]) {

            let mut bytes = self.bytes.lock().unwrap();
            for (index, byte) in value.into_iter().enumerate() {
                bytes.insert(address + index, byte);
            }

        }

        fn get(&self, address: usize) -> [u8; 4] {

            let bytes = self.bytes.lock().unwrap();
            std::array::from_fn(|index| *bytes.get(&(address + index)).unwrap_or(&0))

        }

        fn fail_once_at(&self, address: usize) {

            *self.fail_once_at.lock().unwrap() = Some(address);

        }
    }

    impl ProcessIo for FakeMemory {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

            let bytes = self.bytes.lock().unwrap();
            for (index, byte) in buffer.iter_mut().enumerate() {
                *byte = *bytes.get(&(address + index)).unwrap_or(&0);
            }
            Ok(())

        }
    }

    impl ProcessWrite for FakeMemory {
        fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

            let mut fail_once_at = self.fail_once_at.lock().unwrap();
            if *fail_once_at == Some(address) {

                *fail_once_at = None;
                return Err(ProcessError::WriteUnavailable);

            }
            drop(fail_once_at);
            let mut bytes = self.bytes.lock().unwrap();
            for (index, byte) in buffer.iter().enumerate() {
                bytes.insert(address + index, *byte);
            }
            Ok(())

        }
    }

    #[derive(Default)]
    struct FakePort {
        calls: Arc<Mutex<Vec<String>>>,
        backed_up: bool,
    }

    struct FailingPort;

    impl FastFlagPort for FailingPort {
        fn supported(&self) -> bool {

            true

        }

        fn has_backups(&self) -> bool {

            false

        }

        fn unavailable_reason(&self) -> Option<String> {

            None

        }

        fn apply(
            &mut self,
            _process: &dyn ProcessMemory,
            _preset: FastFlagPreset,
            _values: &Value,
        ) -> Result<(), String> {

            Err("write failed".to_string())

        }

        fn restore(&mut self, _process: &dyn ProcessMemory) -> Result<(), String> {

            Ok(())

        }
    }

    impl FastFlagPort for FakePort {
        fn supported(&self) -> bool {

            true

        }

        fn has_backups(&self) -> bool {

            self.backed_up

        }

        fn unavailable_reason(&self) -> Option<String> {

            None

        }

        fn apply(
            &mut self,
            _process: &dyn ProcessMemory,
            preset: FastFlagPreset,
            _values: &Value,
        ) -> Result<(), String> {

            self.calls.lock().unwrap().push(format!("apply:{preset:?}"));
            self.backed_up = true;
            Ok(())

        }

        fn restore(&mut self, _process: &dyn ProcessMemory) -> Result<(), String> {

            self.calls.lock().unwrap().push("restore".to_string());
            self.backed_up = false;
            Ok(())

        }
    }

    fn fake_engine(calls: Arc<Mutex<Vec<String>>>) -> FastFlagEngine {

        FastFlagEngine::with_port("test".to_string(), Box::new(FakePort { calls, backed_up: false }))

    }

    #[test]
    fn parses_all_recovered_assets() {

        let engine =
            FastFlagEngine::with_port("test".to_string(), Box::new(UnsupportedPort { reason: "test".to_string() }));

        assert_eq!(engine.parsed.len(), 10);
        assert!(engine.parsed.iter().all(Result::is_ok));

    }

    #[test]
    fn current_offsets_cover_every_recovered_value_except_removed_flags() {

        let mut recovered = preset_assets
            .iter()
            .flat_map(|asset| {
                serde_json::from_str::<Value>(asset.json)
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(|name| flag_name(name).to_string())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        recovered.extend(
            serde_json::from_str::<Value>(include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/__universal_network_controls.json"
            )))
            .unwrap()
            .as_object()
            .unwrap()
            .keys()
            .map(|name| flag_name(name).to_string()),
        );
        recovered.sort();
        recovered.dedup();

        let missing = recovered.iter().filter(|name| find_offset(name).is_none()).cloned().collect::<Vec<_>>();
        let mut covered = offsets::fastflags::flags().iter().map(|(name, _)| name.to_string()).collect::<Vec<_>>();
        covered.sort();
        covered.dedup();
        let expected = recovered.into_iter().filter(|name| !missing.contains(name)).collect::<Vec<_>>();

        assert_eq!(missing, offsets::fastflags::missing());
        assert_eq!(covered.len(), offsets::fastflags::flags().len());
        assert_eq!(covered, expected);

    }

    #[test]
    fn direct_offset_port_writes_verifies_and_restores_originals() {

        let memory = FakeMemory::default();
        let module_base = 0x1000;
        let offset = find_offset("DebugDisplayFPS").unwrap();
        let address = module_base + offset;
        memory.set(address, 7_u32.to_le_bytes());
        let mut port = OffsetPort { module_base, originals: HashMap::new() };
        let values = serde_json::json!({
            "FFlagDebugDisplayFPS": true,
            "FFlagDisablePostFx": true,
        });

        port.apply(&memory, FastFlagPreset::DisplayRobloxFps, &values).unwrap();
        assert_eq!(memory.get(address), 1_u32.to_le_bytes());

        port.restore(&memory).unwrap();
        assert_eq!(memory.get(address), 7_u32.to_le_bytes());
        assert!(port.originals.is_empty());

    }

    #[test]
    fn direct_offset_port_rolls_back_a_partial_batch() {

        let memory = FakeMemory::default();
        let module_base = 0x1000;
        let display_address = module_base + find_offset("DebugDisplayFPS").unwrap();
        let quality_address = module_base + find_offset("DebugFRMQualityLevelOverride").unwrap();
        memory.set(display_address, 7_u32.to_le_bytes());
        memory.set(quality_address, 21_i32.to_le_bytes());
        memory.fail_once_at(quality_address);
        let mut port = OffsetPort { module_base, originals: HashMap::new() };
        let values = serde_json::json!({
            "FFlagDebugDisplayFPS": true,
            "FIntDebugFRMQualityLevelOverride": 1,
        });

        let result = port.apply(&memory, FastFlagPreset::FpsBoost, &values);

        assert!(result.is_err());
        assert_eq!(memory.get(display_address), 7_u32.to_le_bytes());
        assert_eq!(memory.get(quality_address), 21_i32.to_le_bytes());
        assert!(port.originals.is_empty());

    }

    #[test]
    fn follows_apply_restore_reapply_and_refresh_edges() {

        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut engine = fake_engine(calls.clone());
        let memory = FakeMemory::default();
        let now = Instant::now();
        let mut settings = FastFlagSettings { fps_boost: true, gray_sky: true, ..Default::default() };

        engine.tick(&memory, &settings, now);
        settings.fps_boost = false;
        engine.tick(&memory, &settings, now + Duration::from_secs(1));
        engine.tick(&memory, &settings, now + Duration::from_secs(6));

        assert_eq!(
            *calls.lock().unwrap(),
            [
                "apply:FpsBoost",
                "apply:GraySky",
                "restore",
                "apply:GraySky",
                "apply:GraySky",
            ]
        );
        let state = engine.state.clone();
        assert!(!state.presets[0].applied);
        assert!(state.presets[1].applied);

    }

    #[test]
    fn never_reports_failed_write_as_applied() {

        let mut engine = FastFlagEngine::with_port("test".to_string(), Box::new(FailingPort));
        let memory = FakeMemory::default();
        let settings = FastFlagSettings { fps_boost: true, ..Default::default() };

        let state = engine.tick(&memory, &settings, Instant::now());

        assert_eq!(state.status, "failed");
        assert!(!state.presets[0].applied);
        assert_eq!(state.presets[0].error.as_deref(), Some("write failed"));

    }

    #[test]
    fn skips_rollback_when_nothing_was_applied() {

        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut engine = fake_engine(calls.clone());
        let memory = FakeMemory::default();

        let state = engine.restore_enabled(&memory);

        assert_eq!(state.status, "restored");
        assert_eq!(state.rollback_status, "not_needed");
        assert!(calls.lock().unwrap().is_empty());

    }

    #[test]
    fn recovered_numeric_values_override_the_embedded_presets() {

        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut engine = fake_engine(calls);
        engine.values = [7, 61];

        let shadows = engine.preset_values(4).unwrap();
        let quality = engine.preset_values(7).unwrap();

        assert_eq!(shadows["FIntDebugFRMQualityLevelOverride"], 7);
        assert_eq!(quality["FIntDebugTextureManagerSkipMips"], 61);

    }

    #[test]
    fn continuous_reapply_can_be_disabled() {

        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut engine = fake_engine(calls.clone());
        let memory = FakeMemory::default();
        let settings = FastFlagSettings {
            continuously_set_fastflags: false,
            gray_sky: true,
            ..Default::default()
        };
        let now = Instant::now();

        engine.tick(&memory, &settings, now);
        engine.tick(&memory, &settings, now + Duration::from_secs(6));

        assert_eq!(*calls.lock().unwrap(), ["apply:GraySky"]);

    }

    #[test]
    fn resolves_enabled_assets_then_custom_values_and_exclusions() {

        let settings = FastFlagSettings {
            display_roblox_fps: true,
            custom_values: serde_json::json!({
                "FFlagDebugDisplayFPS": false,
                "DFIntS2PhysicsSenderRate": 333,
            })
            .as_object()
            .unwrap()
            .clone(),
            excluded_flags: vec!["DFIntS2PhysicsSenderRate".to_string()],
            ..Default::default()
        };

        let values = configured_values(&settings).unwrap();

        assert_eq!(
            values.get("FFlagDebugDisplayFPS"),
            Some(&Value::Bool(false))
        );
        assert!(!values.contains_key("DFIntS2PhysicsSenderRate"));

    }

    #[test]
    fn rejects_invalid_names_and_out_of_range_values() {

        assert!(configured::valid_flag_name("DFIntS2PhysicsSenderRate"));
        assert!(!configured::valid_flag_name("DFInt"));
        assert!(!configured::valid_flag_name("FFlagInvalid-Name"));
        assert!(flag_bytes(&Value::from(-2_147_483_648_i64)).is_ok());
        assert!(flag_bytes(&Value::from(4_294_967_295_u64)).is_ok());
        assert!(flag_bytes(&Value::from(4_294_967_296_u64)).is_err());
        assert!(flag_bytes(&Value::from(-2_147_483_649_i64)).is_err());

        let mut settings = crate::settings::UniversalFastFlagSettings::default();
        let patch = crate::settings::UniversalFastFlagPatch {
            custom_values: Some(serde_json::json!({ "FFlagBad!": true }).as_object().unwrap().clone()),
            ..Default::default()
        };
        assert!(settings.apply(patch).is_err());
        assert!(settings.custom_values.is_empty());

    }

    #[test]
    fn custom_flags_follow_apply_and_restore_edges() {

        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut engine = fake_engine(calls.clone());
        let memory = FakeMemory::default();
        let now = Instant::now();
        let mut settings = FastFlagSettings {
            custom_values: serde_json::json!({ "FFlagDebugDisplayFPS": true }).as_object().unwrap().clone(),
            ..Default::default()
        };

        let applied = engine.tick(&memory, &settings, now);
        assert_eq!(applied.status, "applied");
        assert!(applied.custom_applied);

        settings.custom_values.clear();
        let restored = engine.tick(&memory, &settings, now + Duration::from_secs(1));
        assert_eq!(restored.status, "idle");
        assert!(!restored.custom_applied);
        assert_eq!(*calls.lock().unwrap(), ["apply:Custom", "restore"]);

    }

    #[test]
    fn unsupported_port_never_reports_custom_as_applied() {

        let mut engine = FastFlagEngine::with_port(
            "unsupported".to_string(),
            Box::new(UnsupportedPort { reason: "version mismatch".to_string() }),
        );
        let settings = FastFlagSettings {
            custom_values: serde_json::json!({ "FFlagDebugDisplayFPS": true }).as_object().unwrap().clone(),
            ..Default::default()
        };

        let state = engine.tick(&FakeMemory::default(), &settings, Instant::now());

        assert_eq!(state.status, "unsupported_version");
        assert!(!state.custom_applied);
        assert_eq!(state.custom_error.as_deref(), Some("version mismatch"));

    }

    #[test]
    fn missing_custom_offset_rolls_back_the_batch() {

        let memory = FakeMemory::default();
        let module_base = 0x1000;
        let address = module_base + find_offset("DebugDisplayFPS").unwrap();
        memory.set(address, 7_u32.to_le_bytes());
        let mut port = OffsetPort { module_base, originals: HashMap::new() };
        let values = serde_json::json!({
            "FFlagDebugDisplayFPS": true,
            "DFIntDefinitelyAbsent": 3,
        });

        let result = port.apply(&memory, FastFlagPreset::Custom, &values);

        assert!(result.is_err());
        assert_eq!(memory.get(address), 7_u32.to_le_bytes());
        assert!(port.originals.is_empty());

    }

    #[test]
    fn unknown_preset_flag_rolls_back_instead_of_silently_skipping() {

        let memory = FakeMemory::default();
        let module_base = 0x1000;
        let address = module_base + find_offset("DebugDisplayFPS").unwrap();
        memory.set(address, 7_u32.to_le_bytes());
        let mut port = OffsetPort { module_base, originals: HashMap::new() };
        let values = serde_json::json!({ "FFlagDebugDisplayFPS": "True", "ImproveGraphics": "True" });
        assert!(port.apply(&memory, FastFlagPreset::DisplayRobloxFps, &values).is_err());
        assert_eq!(memory.get(address), 7_u32.to_le_bytes());
        assert!(port.originals.is_empty());

    }

    fn wait_for_reload(engine: &mut FastFlagEngine, settings: &FastFlagSettings, expected: &str) -> FastFlagStateDto {

        let deadline = Instant::now() + Duration::from_secs(2);
        loop {

            let state = engine.tick(&FakeMemory::default(), settings, Instant::now());
            if state.status == expected {
                return state;
            }
            assert!(Instant::now() < deadline, "expected {expected}, got {state:?}");
            std::thread::yield_now();

        }

    }

    #[test]
    fn json_reload_applies_without_continuous_mode_and_recovers_after_invalid_json() {

        let directory = std::env::temp_dir().join(format!("fastflag-reload-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join(preset_assets[8].file);
        std::fs::write(&path, r#"{"FFlagDebugDisplayFPS":"True"}"#).unwrap();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut engine = FastFlagEngine::with_directory(
            Box::new(FakePort { calls: calls.clone(), backed_up: false }),
            directory.clone(),
        );
        let mut settings = FastFlagSettings {
            display_roblox_fps: true,
            continuously_set_fastflags: false,
            ..Default::default()
        };
        wait_for_reload(&mut engine, &settings, "applied");
        assert_eq!(*calls.lock().unwrap(), ["apply:DisplayRobloxFps"]);

        std::fs::write(&path, "{").unwrap();
        let state = wait_for_reload(&mut engine, &settings, "assets_error");
        assert!(state.presets[8].error.is_some());
        assert_eq!(*calls.lock().unwrap(), ["apply:DisplayRobloxFps"]);

        std::fs::write(&path, r#"{"FFlagDebugDisplayFPS":false}"#).unwrap();
        wait_for_reload(&mut engine, &settings, "applied");
        assert_eq!(*calls.lock().unwrap(), ["apply:DisplayRobloxFps", "restore", "apply:DisplayRobloxFps"]);
        let state = engine.tick(&FakeMemory::default(), &settings, Instant::now());
        assert!(state.actions.is_empty());

        std::fs::write(&path, "{}").unwrap();
        wait_for_reload(&mut engine, &settings, "idle");
        assert_eq!(calls.lock().unwrap().last().unwrap(), "restore");
        settings.display_roblox_fps = false;
        engine.tick(&FakeMemory::default(), &settings, Instant::now());
        drop(engine);
        std::fs::remove_dir_all(directory).unwrap();

    }
}
