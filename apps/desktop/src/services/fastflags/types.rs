use super::*;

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

    pub custom_applied: bool,
    pub custom_error: Option<String>,

    pub updated_at_ms: u64,
}

pub(super) trait FastFlagPort: Send {
    fn supported(&self) -> bool;

    fn has_backups(&self) -> bool;

    fn unavailable_reason(&self) -> Option<String>;

    fn apply(&mut self, process: &dyn ProcessMemory, preset: FastFlagPreset, values: &Value) -> Result<(), String>;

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

    fn apply(&mut self, _process: &dyn ProcessMemory, _preset: FastFlagPreset, _values: &Value) -> Result<(), String> {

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

        if process.version != offsets::fastflags::client_version() {
            return Err(format!(
                "FastFlag offsets target {}, attached target is {}",
                offsets::fastflags::client_version(),
                process.version
            ));
        }
        if !process.can_write() {
            return Err("target process does not grant FastFlag write access".to_string());
        }
        if offsets::fastflags::flags().is_empty() {
            return Err("FastFlag offset table is empty".to_string());
        }
        if offsets::fastflags::flags().iter().any(|(_, offset)| offset.saturating_add(4) > process.module_size) {
            return Err("FastFlag offset table exceeds the target module".to_string());
        }

        let list = process
            .read::<usize>(process.module_base + offsets::fastflags::list_pointer())
            .map_err(|error| format!("FastFlag list probe failed: {error}"))?;
        if list == 0 {
            return Err("FastFlag list probe returned a null pointer".to_string());
        }

        for name in ["DebugDisplayFPS", "DebugFRMQualityLevelOverride"] {

            let offset = find_offset(name).ok_or_else(|| format!("FastFlag probe offset is missing for {name}"))?;
            let mut value = [0u8; 4];
            process
                .read_bytes(process.module_base + offset, &mut value)
                .map_err(|error| format!("FastFlag probe failed for {name}: {error}"))?;

        }

        Ok(Self { module_base: process.module_base, originals: HashMap::new() })

    }

    fn rollback(process: &dyn ProcessMemory, changed: &[(usize, [u8; 4])]) -> Vec<String> {

        let mut failures = Vec::new();

        for (address, value) in changed.iter().rev() {

            if let Err(error) = process.write_bytes(*address, value) {

                failures.push(format!("0x{address:x}: rollback write failed: {error}"));
                continue;

            }
            let mut verified = [0u8; 4];
            if let Err(error) = process.read_bytes(*address, &mut verified) {

                failures.push(format!("0x{address:x}: rollback read-back failed: {error}"));
                continue;

            }

            if verified != *value {
                failures.push(format!("0x{address:x}: rollback read-back did not match"));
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

    fn apply(&mut self, process: &dyn ProcessMemory, preset: FastFlagPreset, values: &Value) -> Result<(), String> {

        let values = values.as_object().ok_or_else(|| "FastFlag preset must be a JSON object".to_string())?;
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
            if let std::collections::hash_map::Entry::Vacant(entry) = self.originals.entry(address) {

                entry.insert(before);
                new_originals.push(address);

            }

            changed.push((address, before));
            if let Err(error) = process.write_bytes(address, &bytes) {

                failures.push(format!("{raw_name}: write failed: {error}"));
                continue;

            }
            let mut verified = [0u8; 4];
            if let Err(error) = process.read_bytes(address, &mut verified) {

                failures.push(format!("{raw_name}: read-back failed: {error}"));
                continue;

            }
            if verified != bytes {

                failures.push(format!("{raw_name}: read-back did not match"));
                continue;

            }

            applied += 1;

        }

        let unknown = missing
            .iter()
            .filter(|name| {
                preset == FastFlagPreset::Custom || !offsets::fastflags::missing().contains(&name.as_str())
            })
            .cloned()
            .collect::<Vec<_>>();
        if !unknown.is_empty() {
            failures.push(format!(
                "FastFlag offsets are missing for {}",
                unknown.join(", ")
            ));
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

        let originals = self.originals.iter().map(|(address, value)| (*address, *value)).collect::<Vec<_>>();
        let mut restored = Vec::new();
        let mut failures = Vec::new();

        for (address, value) in originals {

            if let Err(error) = process.write_bytes(address, &value) {

                failures.push(format!("0x{address:x}: write failed: {error}"));
                continue;

            }
            let mut verified = [0u8; 4];
            if let Err(error) = process.read_bytes(address, &mut verified) {

                failures.push(format!("0x{address:x}: read-back failed: {error}"));
                continue;

            }
            if verified != value {

                failures.push(format!("0x{address:x}: read-back did not match"));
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
