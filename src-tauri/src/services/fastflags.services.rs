use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::offsets;
#[cfg(test)]
use crate::process::ProcessWrite;
use crate::process::{ProcessIo, ProcessMemory, TargetProcess};
use crate::settings::FastFlagSettings;
use crate::shared::time::unix_ms;

mod catalog {
    use super::*;

    pub(super) const __refresh: Duration = Duration::from_secs(5);
    pub(super) const __prefixes: [&str; 8] = [
        "DFString", "DFFlag", "DFInt", "DFLog", "FString", "FFlag", "FInt", "FLog",
    ];

    #[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
    #[serde(rename_all = "snake_case")]
    pub enum FastFlagPreset {
        FpsBoost,
        GraySky,
        ForceRegion,
        LagBall,
        DisableShadows,
        HideGui,
        PingBoost,
        LowQuality,
        DisplayRobloxFps,
        FpsPingBoostStreamable,
        Custom,
    }

    #[derive(Clone, Copy)]
    pub(super) struct PresetAsset {
        pub(super) preset: FastFlagPreset,
        pub(super) key: &'static str,
        pub(super) name: &'static str,
        pub(super) file: &'static str,
        pub(super) json: &'static str,
    }

    pub(super) const __assets: [PresetAsset; 10] = [
        PresetAsset {
            preset: FastFlagPreset::FpsBoost,
            key: "fps_boost",
            name: "FPS Boost",
            file: "634254000804198810917876.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/634254000804198810917876.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::GraySky,
            key: "gray_sky",
            name: "Gray Sky",
            file: "636719027936782966247187.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/636719027936782966247187.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::ForceRegion,
            key: "force_region",
            name: "Force Region",
            file: "678875633489948221172553.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/678875633489948221172553.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::LagBall,
            key: "lag_ball",
            name: "Lag Ball",
            file: "732429440023819447020646.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/732429440023819447020646.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::DisableShadows,
            key: "disable_shadows",
            name: "Disable Shadows",
            file: "563786467313602421288465.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/563786467313602421288465.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::HideGui,
            key: "hide_gui",
            name: "Hide GUI",
            file: "652318366011244913909529.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/652318366011244913909529.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::PingBoost,
            key: "ping_boost",
            name: "Ping Boost",
            file: "381162015910971298949184.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/381162015910971298949184.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::LowQuality,
            key: "low_quality",
            name: "Low Quality",
            file: "662370811378561686844123.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/662370811378561686844123.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::DisplayRobloxFps,
            key: "display_roblox_fps",
            name: "Display Roblox FPS",
            file: "465844584151582874002705.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/465844584151582874002705.json"
            )),
        },
        PresetAsset {
            preset: FastFlagPreset::FpsPingBoostStreamable,
            key: "fps_ping_boost_streamable",
            name: "FPS + Ping Boost Streamable",
            file: "996366255996290782240246.json",
            json: include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/fastflags/996366255996290782240246.json"
            )),
        },
    ];

    pub(super) fn apply_dynamic_values(
        asset: PresetAsset,
        value: &mut Value,
        dynamic: [i32; 2],
    ) -> Result<(), String> {
        let values = value
            .as_object_mut()
            .ok_or_else(|| format!("{} must contain a JSON object", asset.file))?;

        match asset.preset {
            FastFlagPreset::DisableShadows => {
                values.insert(
                    "FIntDebugFRMQualityLevelOverride".to_string(),
                    Value::from(dynamic[0]),
                );
            }
            FastFlagPreset::LowQuality => {
                values.insert(
                    "FIntDebugTextureManagerSkipMips".to_string(),
                    Value::from(dynamic[1]),
                );
            }
            _ => {}
        }

        Ok(())
    }

    pub(super) fn asset_values(index: usize, dynamic: [i32; 2]) -> Result<Value, String> {
        let asset = *__assets
            .get(index)
            .ok_or_else(|| format!("FastFlag preset index {index} is unavailable"))?;
        let mut value =
            serde_json::from_str::<Value>(asset.json).map_err(|error| error.to_string())?;

        apply_dynamic_values(asset, &mut value, dynamic)?;

        Ok(value)
    }

    pub(crate) fn configured_values(
        settings: &FastFlagSettings,
    ) -> Result<Map<String, Value>, String> {
        let active = enabled(settings);
        let dynamic = [settings.disable_shadows_value, settings.low_quality_value];
        let mut output = Map::new();

        for (index, enabled) in active.into_iter().enumerate() {
            if !enabled {
                continue;
            }
            let value = asset_values(index, dynamic)?;
            let values = value
                .as_object()
                .ok_or_else(|| format!("{} must contain a JSON object", __assets[index].file))?;

            output.extend(values.clone());
        }

        output.extend(settings.custom_values.clone());
        output.retain(|name, _| !settings.excluded_flags.contains(name));

        Ok(output)
    }
}

mod fastflag_engine {
    use super::*;

    pub struct FastFlagEngine {
        target_version: String,
        current: [bool; 10],
        previous: [bool; 10],
        custom_values: Map<String, Value>,
        custom_applied: bool,
        custom_error: Option<String>,
        excluded_flags: Vec<String>,
        pub(super) values: [i32; 2],
        applied: [bool; 10],
        errors: [Option<String>; 10],
        last_refresh: Option<Instant>,
        pub(super) parsed: Vec<Result<Value, String>>,
        port: Box<dyn FastFlagPort>,
        pub(super) state: FastFlagStateDto,
    }

    impl FastFlagEngine {
        pub fn new(process: &TargetProcess) -> Self {
            let port: Box<dyn FastFlagPort> = match OffsetPort::new(process) {
                Ok(port) => Box::new(port),
                Err(reason) => Box::new(UnsupportedPort { reason }),
            };
            Self::with_port(process.version.clone(), port)
        }

        pub(super) fn with_port(target_version: String, port: Box<dyn FastFlagPort>) -> Self {
            let parsed = __assets
                .iter()
                .map(|asset| serde_json::from_str(asset.json).map_err(|error| error.to_string()))
                .collect();
            Self {
                port,
                target_version,
                current: [false; 10],
                previous: [false; 10],
                custom_values: Map::new(),
                custom_applied: false,
                custom_error: None,
                excluded_flags: Vec::new(),
                values: [1, 44],
                applied: [false; 10],
                errors: std::array::from_fn(|_| None),
                last_refresh: None,
                parsed,
                state: FastFlagStateDto::default(),
            }
        }

        pub fn tick(
            &mut self,
            process: &dyn ProcessMemory,
            settings: &FastFlagSettings,
            now: Instant,
        ) -> FastFlagStateDto {
            self.current = enabled(settings);
            let next_values = [settings.disable_shadows_value, settings.low_quality_value];
            let profile_changed = self.custom_values != settings.custom_values
                || self.excluded_flags != settings.excluded_flags;
            let values_changed = self.values != next_values;
            self.values = next_values;
            self.custom_values = settings.custom_values.clone();
            self.excluded_flags = settings.excluded_flags.clone();
            self.state = FastFlagStateDto {
                status: "idle".to_string(),
                assets_ready: self.parsed.iter().all(Result::is_ok),
                live_supported: self.port.supported(),
                target_version: self.target_version.clone(),
                rollback_status: "idle".to_string(),
                presets: self.preset_states(),
                last_error: self
                    .errors
                    .iter()
                    .enumerate()
                    .find_map(|(index, error)| self.current[index].then(|| error.clone()).flatten())
                    .or_else(|| self.custom_error.clone()),
                updated_at_ms: unix_ms(),
                ..Default::default()
            };
            if !self.state.assets_ready {
                self.state.status = "assets_error".to_string();
                self.state.last_error = self
                    .parsed
                    .iter()
                    .find_map(|value| value.as_ref().err().cloned());
                return self.state.clone();
            }

            let dynamic_active =
                self.current[4] || self.previous[4] || self.current[7] || self.previous[7];
            let mut edge_seen = values_changed && dynamic_active;
            if values_changed || profile_changed {
                if self.port.has_backups() || self.applied.iter().any(|applied| *applied) {
                    self.restore_all(process, "restore_changed_values");
                }
                for index in 0..__assets.len() {
                    if self.current[index] {
                        self.apply_one(process, index, "reapply_changed_values");
                    }
                }
                edge_seen = true;
            } else {
                for index in 0..__assets.len() {
                    if self.current[index] == self.previous[index] {
                        continue;
                    }
                    edge_seen = true;
                    if self.current[index] {
                        self.apply_one(process, index, "apply_enabled");
                        continue;
                    }
                    self.restore_all(process, "restore_originals");
                    for remaining in 0..__assets.len() {
                        if self.current[remaining] {
                            self.apply_one(process, remaining, "reapply_remaining");
                        }
                    }
                }
            }
            if edge_seen {
                self.apply_custom(process, "apply_custom_values");
            }
            self.previous = self.current;
            if edge_seen {
                self.last_refresh = Some(now);
            } else if settings.continuously_set_fastflags
                && self
                    .last_refresh
                    .is_none_or(|last| now.saturating_duration_since(last) >= __refresh)
            {
                for index in 0..__assets.len() {
                    if self.current[index] {
                        self.apply_one(process, index, "periodic_reapply");
                    }
                }
                self.apply_custom(process, "periodic_reapply_custom");
                self.last_refresh = Some(now);
            }

            self.state.presets = self.preset_states();
            let any_custom = self
                .custom_values
                .keys()
                .any(|name| !self.excluded_flags.contains(name));
            let any_enabled = self.current.iter().any(|enabled| *enabled) || any_custom;
            let missing_apply = self
                .current
                .iter()
                .enumerate()
                .any(|(index, enabled)| *enabled && !self.applied[index])
                || (any_custom && !self.custom_applied);
            if any_enabled && !self.state.live_supported {
                self.state.status = "unsupported_version".to_string();
                self.state.last_error = self.port.unavailable_reason();
            } else if self.state.actions.iter().any(|action| !action.success) || missing_apply {
                self.state.status = "failed".to_string();
            } else if any_enabled {
                self.state.status = "applied".to_string();
            }
            self.state.clone()
        }

        pub fn restore_enabled(&mut self, process: &dyn ProcessMemory) -> FastFlagStateDto {
            self.state = FastFlagStateDto {
                status: "restoring".to_string(),
                assets_ready: self.parsed.iter().all(Result::is_ok),
                live_supported: self.port.supported(),
                target_version: self.target_version.clone(),
                rollback_status: "running".to_string(),
                presets: self.preset_states(),
                updated_at_ms: unix_ms(),
                ..Default::default()
            };
            if self.port.has_backups() || self.applied.iter().any(|applied| *applied) {
                self.restore_all(process, "shutdown_restore");
            } else {
                self.state.rollback_status = "not_needed".to_string();
            }
            self.current = [false; 10];
            self.previous = [false; 10];
            self.custom_applied = false;
            self.custom_error = None;
            self.last_refresh = None;
            self.state.presets = self.preset_states();
            self.state.status = if self.state.actions.iter().all(|action| action.success) {
                "restored".to_string()
            } else if self.state.live_supported {
                "failed".to_string()
            } else {
                "unsupported_version".to_string()
            };
            self.state.clone()
        }

        fn apply_one(&mut self, process: &dyn ProcessMemory, index: usize, action: &str) {
            let asset = __assets[index];
            let result = self.preset_values(index).and_then(|value| {
                if value.as_object().is_some_and(Map::is_empty) {
                    Ok(())
                } else {
                    self.port.apply(process, asset.preset, &value)
                }
            });
            match &result {
                Ok(()) => {
                    self.applied[index] = true;
                    self.errors[index] = None;
                }
                Err(error) => {
                    self.applied[index] = false;
                    self.errors[index] = Some(error.clone());
                }
            }
            self.push_action(action, Some(asset.preset), result);
        }

        fn apply_custom(&mut self, process: &dyn ProcessMemory, action: &str) {
            let mut values = self.custom_values.clone();

            values.retain(|name, _| !self.excluded_flags.contains(name));
            if values.is_empty() {
                self.custom_applied = false;
                self.custom_error = None;
                return;
            }

            let result = self
                .port
                .apply(process, FastFlagPreset::Custom, &Value::Object(values));
            self.custom_applied = result.is_ok();
            self.custom_error = result.as_ref().err().cloned();
            self.push_action(action, Some(FastFlagPreset::Custom), result);
        }

        pub(super) fn preset_values(&self, index: usize) -> Result<Value, String> {
            let asset = __assets[index];
            let mut value = self
                .parsed
                .get(index)
                .and_then(|value| value.as_ref().ok())
                .cloned()
                .ok_or_else(|| format!("{} could not be parsed", asset.file))?;

            apply_dynamic_values(asset, &mut value, self.values)?;

            let values = value
                .as_object_mut()
                .ok_or_else(|| format!("{} must contain a JSON object", asset.file))?;
            values.retain(|name, _| !self.excluded_flags.contains(name));

            Ok(value)
        }

        fn restore_all(&mut self, process: &dyn ProcessMemory, action: &str) {
            let result = self.port.restore(process);
            self.state.rollback_status = if result.is_ok() {
                "restored".to_string()
            } else {
                "failed".to_string()
            };
            if result.is_ok() {
                self.applied = [false; 10];
                self.errors = std::array::from_fn(|_| None);
                self.custom_applied = false;
                self.custom_error = None;
            }
            self.push_action(action, None, result);
        }

        fn push_action(
            &mut self,
            action: &str,
            preset: Option<FastFlagPreset>,
            result: Result<(), String>,
        ) {
            let error = result.err();
            if self.state.last_error.is_none() {
                self.state.last_error = error.clone();
            }
            self.state.actions.push(FastFlagActionDto {
                action: action.to_string(),
                preset,
                success: error.is_none(),
                error,
            });
        }

        fn preset_states(&self) -> Vec<FastFlagPresetStateDto> {
            __assets
                .iter()
                .enumerate()
                .map(|(index, asset)| {
                    let enabled = self.current[index];
                    FastFlagPresetStateDto {
                        preset: asset.preset,
                        key: asset.key.to_string(),
                        name: asset.name.to_string(),
                        file: asset.file.to_string(),
                        enabled,
                        applied: self.applied[index],
                        error: self.errors[index].clone().or_else(|| {
                            (enabled && !self.port.supported()).then(|| {
                                self.port.unavailable_reason().unwrap_or_else(|| {
                                    format!("FastFlags are unavailable for {}", self.target_version)
                                })
                            })
                        }),
                    }
                })
                .collect()
        }
    }
}

mod fastflag_lookup {
    use super::*;

    pub(super) fn find_offset(name: &str) -> Option<usize> {
        offsets::fastflags::__flags
            .binary_search_by_key(&name, |(flag, _)| *flag)
            .ok()
            .map(|index| offsets::fastflags::__flags[index].1)
    }

    pub(super) fn flag_name(name: &str) -> &str {
        __prefixes
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix))
            .unwrap_or(name)
    }

    pub(super) fn flag_bytes(value: &Value) -> Result<[u8; 4], String> {
        if let Some(value) = value.as_bool() {
            return Ok(u32::from(value).to_le_bytes());
        }
        if let Some(value) = value.as_i64() {
            return Ok((value as i32).to_le_bytes());
        }
        if let Some(value) = value.as_u64() {
            return Ok((value as u32).to_le_bytes());
        }
        Err("only boolean and integer live FastFlags are supported".to_string())
    }

    pub(super) fn enabled(settings: &FastFlagSettings) -> [bool; 10] {
        [
            settings.fps_boost,
            settings.gray_sky,
            settings.force_region,
            settings.lag_ball,
            settings.disable_shadows,
            settings.hide_gui,
            settings.ping_boost,
            settings.low_quality,
            settings.display_roblox_fps,
            settings.fps_ping_boost_streamable,
        ]
    }
}

#[path = "fastflags.tests.rs"]
#[cfg(test)]
mod fastflag_tests;

mod fastflag_types {
    #[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
    pub struct FastFlagPresetStateDto {
        pub preset: FastFlagPreset,
        pub key: String,
        pub name: String,
        pub file: String,
        pub enabled: bool,
        pub applied: bool,
        pub error: Option<String>,
    }

    #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
    pub struct FastFlagActionDto {
        pub action: String,
        pub preset: Option<FastFlagPreset>,
        pub success: bool,
        pub error: Option<String>,
    }

    #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
    pub struct FastFlagStateDto {
        pub status: String,
        pub assets_ready: bool,
        pub live_supported: bool,
        pub target_version: String,
        pub rollback_status: String,
        pub presets: Vec<FastFlagPresetStateDto>,
        pub actions: Vec<FastFlagActionDto>,
        pub last_error: Option<String>,
        pub updated_at_ms: u64,
    }

    pub(super) trait FastFlagPort: Send {
        fn supported(&self) -> bool;
        fn has_backups(&self) -> bool;
        fn unavailable_reason(&self) -> Option<String>;
        fn apply(
            &mut self,
            process: &dyn ProcessMemory,
            preset: FastFlagPreset,
            values: &Value,
        ) -> Result<(), String>;
        fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String>;
    }

    pub(super) struct UnsupportedPort {
        pub(super) reason: String,
    }

    impl FastFlagPort for UnsupportedPort {
        fn supported(&self) -> bool {
            false
        }

        fn has_backups(&self) -> bool {
            false
        }

        fn unavailable_reason(&self) -> Option<String> {
            Some(self.reason.clone())
        }

        fn apply(
            &mut self,
            _process: &dyn ProcessMemory,
            _preset: FastFlagPreset,
            _values: &Value,
        ) -> Result<(), String> {
            Err(self.reason.clone())
        }

        fn restore(&mut self, _process: &dyn ProcessMemory) -> Result<(), String> {
            Err(self.reason.clone())
        }
    }

    pub(super) struct OffsetPort {
        pub(super) module_base: usize,
        pub(super) originals: HashMap<usize, [u8; 4]>,
    }

    impl OffsetPort {
        pub(super) fn new(process: &TargetProcess) -> Result<Self, String> {
            if process.version != offsets::fastflags::__client_version {
                return Err(format!(
                    "FastFlag offsets target {}, attached target is {}",
                    offsets::fastflags::__client_version,
                    process.version
                ));
            }
            if !process.can_write() {
                return Err("target process does not grant FastFlag write access".to_string());
            }
            if offsets::fastflags::__flags.is_empty() {
                return Err("FastFlag offset table is empty".to_string());
            }
            if offsets::fastflags::__flags
                .iter()
                .any(|(_, offset)| offset.saturating_add(4) > process.module_size)
            {
                return Err("FastFlag offset table exceeds the target module".to_string());
            }

            let list = process
                .read::<usize>(process.module_base + offsets::fastflags::__list_pointer)
                .map_err(|error| format!("FastFlag list probe failed: {error}"))?;
            if list == 0 {
                return Err("FastFlag list probe returned a null pointer".to_string());
            }

            for name in ["DebugDisplayFPS", "DebugFRMQualityLevelOverride"] {
                let offset = find_offset(name)
                    .ok_or_else(|| format!("FastFlag probe offset is missing for {name}"))?;
                let mut value = [0u8; 4];
                process
                    .read_bytes(process.module_base + offset, &mut value)
                    .map_err(|error| format!("FastFlag probe failed for {name}: {error}"))?;
            }

            Ok(Self {
                module_base: process.module_base,
                originals: HashMap::new(),
            })
        }

        fn write_verified(
            process: &dyn ProcessMemory,
            address: usize,
            value: &[u8; 4],
        ) -> Result<(), String> {
            process
                .write_bytes(address, value)
                .map_err(|error| format!("write failed: {error}"))?;
            let mut verified = [0u8; 4];
            process
                .read_bytes(address, &mut verified)
                .map_err(|error| format!("read-back failed: {error}"))?;
            if verified != *value {
                return Err("read-back did not match".to_string());
            }
            Ok(())
        }

        fn rollback(process: &dyn ProcessMemory, changed: &[(usize, [u8; 4])]) -> Vec<String> {
            let mut failures = Vec::new();
            for (address, value) in changed.iter().rev() {
                if let Err(error) = Self::write_verified(process, *address, value) {
                    failures.push(format!("0x{address:x}: rollback {error}"));
                }
            }
            failures
        }
    }

    impl FastFlagPort for OffsetPort {
        fn supported(&self) -> bool {
            true
        }

        fn has_backups(&self) -> bool {
            !self.originals.is_empty()
        }

        fn unavailable_reason(&self) -> Option<String> {
            None
        }

        fn apply(
            &mut self,
            process: &dyn ProcessMemory,
            _preset: FastFlagPreset,
            values: &Value,
        ) -> Result<(), String> {
            let values = values
                .as_object()
                .ok_or_else(|| "FastFlag preset must be a JSON object".to_string())?;
            let mut applied = 0usize;
            let mut missing = Vec::new();
            let mut failures = Vec::new();
            let mut changed = Vec::new();
            let mut new_originals = Vec::new();

            for (raw_name, value) in values {
                let name = flag_name(raw_name);
                let Some(offset) = find_offset(name) else {
                    missing.push(name.to_string());
                    continue;
                };
                let bytes = match flag_bytes(value) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        failures.push(format!("{raw_name}: {error}"));
                        continue;
                    }
                };
                let Some(address) = self.module_base.checked_add(offset) else {
                    failures.push(format!("{raw_name}: address overflow"));
                    continue;
                };

                let mut before = [0u8; 4];
                if let Err(error) = process.read_bytes(address, &mut before) {
                    failures.push(format!("{raw_name}: backup failed: {error}"));
                    continue;
                }
                if let std::collections::hash_map::Entry::Vacant(entry) =
                    self.originals.entry(address)
                {
                    entry.insert(before);
                    new_originals.push(address);
                }

                changed.push((address, before));
                if let Err(error) = Self::write_verified(process, address, &bytes) {
                    failures.push(format!("{raw_name}: {error}"));
                    continue;
                }
                applied += 1;
            }

            if applied == 0 {
                failures.push(if missing.is_empty() {
                    "FastFlag preset did not contain writable values".to_string()
                } else {
                    format!("FastFlag offsets are missing for {}", missing.join(", "))
                });
            }
            if !failures.is_empty() {
                let rollback_failures = Self::rollback(process, &changed);
                if rollback_failures.is_empty() {
                    for address in new_originals {
                        self.originals.remove(&address);
                    }
                } else {
                    failures.extend(rollback_failures);
                }
                return Err(failures.join("; "));
            }
            Ok(())
        }

        fn restore(&mut self, process: &dyn ProcessMemory) -> Result<(), String> {
            let originals = self
                .originals
                .iter()
                .map(|(address, value)| (*address, *value))
                .collect::<Vec<_>>();
            let mut restored = Vec::new();
            let mut failures = Vec::new();

            for (address, value) in originals {
                if let Err(error) = Self::write_verified(process, address, &value) {
                    failures.push(format!("0x{address:x}: {error}"));
                    continue;
                }
                restored.push(address);
            }
            for address in restored {
                self.originals.remove(&address);
            }

            if failures.is_empty() {
                Ok(())
            } else {
                Err(failures.join("; "))
            }
        }
    }
    use super::*;
}

pub(crate) use catalog::*;
use catalog::{__assets, __prefixes, __refresh};
pub(crate) use fastflag_engine::*;
use fastflag_lookup::*;
pub(crate) use fastflag_types::*;
