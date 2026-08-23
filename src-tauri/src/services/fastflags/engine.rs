use super::*;

pub struct FastFlagEngine {
    target_version: String,
    current: [bool; 10],
    previous: [bool; 10],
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
        let parsed = __ASSETS
            .iter()
            .map(|asset| serde_json::from_str(asset.json).map_err(|error| error.to_string()))
            .collect();
        Self {
            port,
            target_version,
            current: [false; 10],
            previous: [false; 10],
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
        let values_changed = self.values != next_values;
        self.values = next_values;
        self.state =
            FastFlagStateDto {
                status: "idle".to_string(),
                assets_ready: self.parsed.iter().all(Result::is_ok),
                live_supported: self.port.supported(),
                target_version: self.target_version.clone(),
                rollback_status: "idle".to_string(),
                presets: self.preset_states(),
                last_error: self.errors.iter().enumerate().find_map(|(index, error)| {
                    self.current[index].then(|| error.clone()).flatten()
                }),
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
        if edge_seen {
            if self.port.has_backups() || self.applied.iter().any(|applied| *applied) {
                self.restore_all(process, "restore_changed_values");
            }
            for index in 0..__ASSETS.len() {
                if self.current[index] {
                    self.apply_one(process, index, "reapply_changed_values");
                }
            }
        } else {
            for index in 0..__ASSETS.len() {
                if self.current[index] == self.previous[index] {
                    continue;
                }
                edge_seen = true;
                if self.current[index] {
                    self.apply_one(process, index, "apply_enabled");
                    continue;
                }
                self.restore_all(process, "restore_originals");
                for remaining in 0..__ASSETS.len() {
                    if self.current[remaining] {
                        self.apply_one(process, remaining, "reapply_remaining");
                    }
                }
            }
        }
        self.previous = self.current;
        if edge_seen {
            self.last_refresh = Some(now);
        } else if settings.continuously_set_fastflags
            && self
                .last_refresh
                .is_none_or(|last| now.saturating_duration_since(last) >= __REFRESH)
        {
            for index in 0..__ASSETS.len() {
                if self.current[index] {
                    self.apply_one(process, index, "periodic_reapply");
                }
            }
            self.last_refresh = Some(now);
        }

        self.state.presets = self.preset_states();
        let any_enabled = self.current.iter().any(|enabled| *enabled);
        let missing_apply = self
            .current
            .iter()
            .enumerate()
            .any(|(index, enabled)| *enabled && !self.applied[index]);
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
        let asset = __ASSETS[index];
        let result = self
            .preset_values(index)
            .and_then(|value| self.port.apply(process, asset.preset, &value));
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

    pub(super) fn preset_values(&self, index: usize) -> Result<Value, String> {
        let asset = __ASSETS[index];
        let mut value = self
            .parsed
            .get(index)
            .and_then(|value| value.as_ref().ok())
            .cloned()
            .ok_or_else(|| format!("{} could not be parsed", asset.file))?;
        let Some(values) = value.as_object_mut() else {
            return Err(format!("{} must contain a JSON object", asset.file));
        };
        match asset.preset {
            FastFlagPreset::DisableShadows => {
                values.insert(
                    "FIntDebugFRMQualityLevelOverride".to_string(),
                    Value::from(self.values[0]),
                );
            }
            FastFlagPreset::LowQuality => {
                values.insert(
                    "FIntDebugTextureManagerSkipMips".to_string(),
                    Value::from(self.values[1]),
                );
            }
            _ => {}
        }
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
        __ASSETS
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
