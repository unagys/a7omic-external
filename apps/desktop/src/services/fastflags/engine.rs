use super::*;

pub struct FastFlagEngine {
    target_version: String,
    current: [bool; 10],
    previous: [bool; 10],
    pub(super) values: [i32; 2],
    custom_values: serde_json::Map<String, Value>,
    excluded_flags: Vec<String>,
    custom_applied: bool,
    custom_error: Option<String>,
    restore_retry: bool,
    applied: [bool; 10],
    errors: [Option<String>; 10],
    last_refresh: Option<Instant>,
    reload: Option<PresetReload>,
    loaded: [bool; 10],
    load_error: Option<String>,
    assets_changed: bool,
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
        let mut engine = Self::with_port(process.version.clone(), port);
        match preset_directory().and_then(PresetReload::spawn) {

            Ok(reload) => {

                engine.reload = Some(reload);
                engine.loaded = [false; 10];

            }
            Err(error) => engine.load_error = Some(error),

        }
        engine

    }

    pub(super) fn with_port(target_version: String, port: Box<dyn FastFlagPort>) -> Self {

        let parsed = preset_assets
            .iter()
            .map(|asset| parse_preset(asset.json).map_err(|error| format!("{}: {error}", asset.file)))
            .collect();
        Self {
            port,
            target_version,
            current: [false; 10],
            previous: [false; 10],
            values: [1, 44],
            custom_values: serde_json::Map::new(),
            excluded_flags: Vec::new(),
            custom_applied: false,
            custom_error: None,
            restore_retry: false,
            applied: [false; 10],
            errors: std::array::from_fn(|_| None),
            last_refresh: None,
            reload: None,
            loaded: [true; 10],
            load_error: None,
            assets_changed: false,
            parsed,
            state: FastFlagStateDto::default(),
        }

    }

    #[cfg(test)]
    pub(super) fn with_directory(port: Box<dyn FastFlagPort>, directory: std::path::PathBuf) -> Self {

        let mut engine = Self::with_port("test".to_string(), port);
        engine.reload = Some(PresetReload::spawn(directory).unwrap());
        engine.loaded = [false; 10];
        engine

    }

    pub fn tick(&mut self, process: &dyn ProcessMemory, settings: &FastFlagSettings, now: Instant) -> FastFlagStateDto {

        self.current = enabled(settings);
        self.reload_assets();
        let next_values = [settings.disable_shadows_value, settings.low_quality_value];
        let values_changed = self.values != next_values;
        let custom_changed =
            self.custom_values != settings.custom_values || self.excluded_flags != settings.excluded_flags;
        self.state = FastFlagStateDto {
            status: "idle".to_string(),
            assets_ready: (self.load_error.is_none() || !self.current.iter().any(|selected| *selected))
                && self
                    .current
                    .iter()
                    .enumerate()
                    .all(|(index, selected)| !selected || (self.loaded[index] && self.parsed[index].is_ok())),
            live_supported: self.port.supported(),
            target_version: self.target_version.clone(),
            rollback_status: "idle".to_string(),
            presets: self.preset_states(),
            last_error: self
                .errors
                .iter()
                .enumerate()
                .find_map(|(index, error)| {
                    self.current[index].then(|| error.clone()).flatten()
                }),
            updated_at_ms: unix_ms(),
            custom_applied: self.custom_applied,
            custom_error: self.custom_error.clone(),
            ..Default::default()
        };
        if !self.state.assets_ready {

            self.state.last_error = self.load_error.clone().or_else(|| self.parsed.iter().enumerate()
                .find_map(|(index, value)| self.current[index].then(|| value.as_ref().err().cloned()).flatten()));
            self.state.status = if self.state.last_error.is_some() {
                "assets_error"
            } else {
                "loading_assets"
            }
            .to_string();
            return self.state.clone();

        }

        if let Err(error) = validate_values(&settings.custom_values, &settings.excluded_flags) {

            self.state.status = "invalid_config".to_string();
            self.state.last_error = Some(error);
            return self.state.clone();

        }

        self.values = next_values;
        self.custom_values = settings.custom_values.clone();
        self.excluded_flags = settings.excluded_flags.clone();
        let dynamic_active = self.current[4] || self.previous[4] || self.current[7] || self.previous[7];
        let retry_due = self.restore_retry
            && self.last_refresh.is_none_or(|last| now.saturating_duration_since(last) >= refresh_interval);
        let edge_seen = self.current != self.previous
            || custom_changed
            || (values_changed && dynamic_active)
            || retry_due
            || self.assets_changed;
        if edge_seen {

            self.state.last_error = None;
            if (self.port.has_backups() || self.applied.iter().any(|applied| *applied) || self.custom_applied)
                && !self.restore_all(process, "restore_originals")
            {

                self.restore_retry = true;
                self.assets_changed = false;
                self.previous = self.current;
                self.last_refresh = Some(now);
                self.state.status = "failed".to_string();
                self.state.presets = self.preset_states();
                return self.state.clone();

            }
            self.restore_retry = false;
            self.assets_changed = false;
            self.apply_all(process, "apply_enabled");

        }
        self.previous = self.current;
        if edge_seen {
            self.last_refresh = Some(now);
        } else if settings.continuously_set_fastflags
            && self.last_refresh.is_none_or(|last| now.saturating_duration_since(last) >= refresh_interval)
        {

            self.apply_all(process, "periodic_reapply");
            self.last_refresh = Some(now);

        }

        self.state.presets = self.preset_states();
        self.state.custom_applied = self.custom_applied;
        self.state.custom_error = self.custom_error.clone();
        if self.state.last_error.is_none() {
            self.state.last_error = self.custom_error.clone();
        }
        let any_enabled = self.current.iter().enumerate().any(|(index, enabled)| {
            *enabled
                && self
                    .preset_values(index)
                    .is_ok_and(|value| value.as_object().is_some_and(|values| !values.is_empty()))
        }) || self.custom_values.keys().any(|name| !self.excluded_flags.contains(name));
        let missing_apply = self.current.iter().enumerate().any(|(index, enabled)| {
            *enabled
                && !self.applied[index]
                && self
                    .preset_values(index)
                    .is_ok_and(|value| value.as_object().is_some_and(|values| !values.is_empty()))
        });
        if any_enabled && !self.state.live_supported {

            self.state.status = "unsupported_version".to_string();
            self.state.last_error = self.port.unavailable_reason();

        } else if self.state.actions.iter().any(|action| !action.success)
            || missing_apply
            || (self.custom_values.iter().any(|(name, _)| !self.excluded_flags.contains(name)) && !self.custom_applied)
        {
            self.state.status = "failed".to_string();
        } else if any_enabled {
            self.state.status = "applied".to_string();
        }
        self.state.clone()

    }

    fn reload_assets(&mut self) {

        let Some(reload) = self.reload.as_mut() else {
            return;
        };
        for (index, selected) in self.current.iter().enumerate() {
            if !selected {
                self.loaded[index] = false;
            }
        }
        let batch = match reload.poll(self.current) {

            Ok(Some(batch)) => batch,
            Ok(None) => return,
            Err(error) => {

                self.load_error = Some(error);
                return;

            }

        };
        for (index, value) in batch {
            if self.current[index] {

                self.assets_changed |= self.parsed[index] != value;
                self.parsed[index] = value;
                self.loaded[index] = true;

            }
        }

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
        self.custom_values.clear();
        self.excluded_flags.clear();
        self.custom_applied = false;
        self.custom_error = None;
        self.restore_retry = false;
        self.assets_changed = false;
        self.last_refresh = None;
        if self.reload.is_some() {
            self.loaded = [false; 10];
        }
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

        let asset = preset_assets[index];
        let values = self.preset_values(index);
        if values.as_ref().is_ok_and(|value| value.as_object().is_some_and(|values| values.is_empty())) {

            self.applied[index] = false;
            self.errors[index] = None;
            return;

        }
        let result = values.and_then(|value| self.port.apply(process, asset.preset, &value));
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

    fn apply_all(&mut self, process: &dyn ProcessMemory, action: &str) {

        for index in 0..preset_assets.len() {
            if self.current[index] {
                self.apply_one(process, index, action);
            }
        }
        let mut custom = self.custom_values.clone();
        for name in &self.excluded_flags {
            custom.remove(name);
        }
        if !custom.is_empty() {

            let result = self.port.apply(process, FastFlagPreset::Custom, &Value::Object(custom));
            self.custom_applied = result.is_ok();
            self.custom_error = result.as_ref().err().cloned();
            self.push_action(action, Some(FastFlagPreset::Custom), result);

        }

    }

    pub(super) fn preset_values(&self, index: usize) -> Result<Value, String> {

        let asset = preset_assets[index];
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
                values.insert("FIntDebugFRMQualityLevelOverride".to_string(), Value::from(self.values[0]));
            }
            FastFlagPreset::LowQuality => {
                values.insert("FIntDebugTextureManagerSkipMips".to_string(), Value::from(self.values[1]));
            }
            _ => {}

        }
        for name in &self.excluded_flags {
            values.remove(name);
        }
        Ok(value)

    }

    fn restore_all(&mut self, process: &dyn ProcessMemory, action: &str) -> bool {

        let result = self.port.restore(process);
        let restored = result.is_ok();
        self.state.rollback_status = if result.is_ok() {
            "restored".to_string()
        } else {
            "failed".to_string()
        };
        if restored {

            self.applied = [false; 10];
            self.errors = std::array::from_fn(|_| None);
            self.custom_applied = false;
            self.custom_error = None;

        }
        self.push_action(action, None, result);
        restored

    }

    fn push_action(&mut self, action: &str, preset: Option<FastFlagPreset>, result: Result<(), String>) {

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

        preset_assets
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
                    error: (enabled.then(|| self.parsed[index].as_ref().err().cloned()).flatten())
                        .or_else(|| self.errors[index].clone()).or_else(|| {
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
