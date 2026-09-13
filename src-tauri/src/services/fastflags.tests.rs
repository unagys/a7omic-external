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
        FastFlagEngine::with_port(
            "test".to_string(),
            Box::new(FakePort {
                calls,
                backed_up: false,
            }),
        )
    }

    #[test]
    fn parses_all_recovered_assets() {
        let engine = FastFlagEngine::with_port(
            "test".to_string(),
            Box::new(UnsupportedPort {
                reason: "test".to_string(),
            }),
        );

        assert_eq!(engine.parsed.len(), 9);
        assert!(engine.parsed.iter().all(Result::is_ok));
    }

    #[test]
    fn current_offsets_cover_every_recovered_value_except_removed_flags() {
        let mut required = __assets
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
        required.extend(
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
        required.sort();
        required.dedup();
        let missing = required
            .iter()
            .filter(|name| find_offset(name).is_none())
            .cloned()
            .collect::<Vec<_>>();

        assert_eq!(missing, offsets::fastflags::__missing);
        assert_eq!(
            offsets::fastflags::__flags.len() + offsets::fastflags::__missing.len(),
            required.len()
        );
    }

    #[test]
    fn direct_offset_port_writes_verifies_and_restores_originals() {
        let memory = FakeMemory::default();
        let module_base = 0x1000;
        let offset = find_offset("DebugDisplayFPS").unwrap();
        let address = module_base + offset;
        memory.set(address, 7_u32.to_le_bytes());
        let mut port = OffsetPort {
            module_base,
            originals: HashMap::new(),
        };
        let values = serde_json::json!({
            "FFlagDebugDisplayFPS": true,
            "FFlagDisablePostFx": true,
        });

        port.apply(&memory, FastFlagPreset::DisplayRobloxFps, &values)
            .unwrap();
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
        let mut port = OffsetPort {
            module_base,
            originals: HashMap::new(),
        };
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
        let mut settings = FastFlagSettings {
            fps_boost: true,
            gray_sky: true,
            ..Default::default()
        };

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
        let settings = FastFlagSettings {
            fps_boost: true,
            ..Default::default()
        };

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

        let shadows = engine.preset_values(3).unwrap();
        let quality = engine.preset_values(6).unwrap();

        assert_eq!(shadows["FIntDebugFRMQualityLevelOverride"], 7);
        assert_eq!(quality["FIntDebugTextureManagerSkipMips"], 61);
    }

    #[test]
    fn configured_values_resolve_enabled_presets_and_dynamic_numbers() {
        let mut settings = FastFlagSettings {
            fps_boost: true,
            low_quality: true,
            low_quality_value: 61,
            ..Default::default()
        };
        settings.custom_values.insert(
            "DFIntClientPacketMaxFrameMicroseconds".to_string(),
            Value::from(333),
        );
        settings
            .custom_values
            .insert("DFFlagDebugImported".to_string(), Value::from(true));
        settings
            .excluded_flags
            .push("FFlagDebugGraphicsPreferD3D11".to_string());

        let values = configured_values(&settings).unwrap();

        assert!(!values.contains_key("FFlagDebugGraphicsPreferD3D11"));
        assert_eq!(values["DFIntClientPacketMaxFrameMicroseconds"], 333);
        assert_eq!(values["DFFlagDebugImported"], true);
        assert_eq!(values["FIntDebugTextureManagerSkipMips"], 61);
        assert!(!values.contains_key("DFFlagDebugRenderForceTechnologyVoxel"));
    }

    #[test]
    fn restores_and_reapplies_custom_values_after_an_edit() {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut engine = fake_engine(calls.clone());
        let memory = FakeMemory::default();
        let now = Instant::now();
        let mut settings = FastFlagSettings::default();

        settings.custom_values.insert(
            "DFIntClientPacketMaxFrameMicroseconds".to_string(),
            Value::from(200),
        );
        engine.tick(&memory, &settings, now);
        settings.custom_values.insert(
            "DFIntClientPacketMaxFrameMicroseconds".to_string(),
            Value::from(333),
        );
        engine.tick(&memory, &settings, now + Duration::from_secs(1));

        assert_eq!(
            *calls.lock().unwrap(),
            ["apply:Custom", "restore", "apply:Custom"]
        );
        assert_eq!(engine.state.status, "applied");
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
}
