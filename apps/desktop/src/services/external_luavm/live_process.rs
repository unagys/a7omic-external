use super::{AuthControl, LuaVmProcess, ProcessError, ProcessIo, SharedState, TargetProcess, Vec2, WindowBounds, offsets};
use crate::process::ProcessWrite;

pub(super) struct LiveLuaVmProcess {
    pub(super) process: TargetProcess,
    pub(super) auth: AuthControl,
    pub(super) state: SharedState,
    pub(super) generation: String,
}

impl LiveLuaVmProcess {
    fn require_target_current(&self) -> Result<(), String> {

        if self.state.read(|state| state.target_generation.as_deref() != Some(self.generation.as_str())) {
            return Err("external LuaVM target changed; submit a new run".to_string());
        }
        if !self.process.is_alive() {
            return Err("external LuaVM target identity is no longer current".to_string());
        }

        Ok(())

    }
}

impl ProcessIo for LiveLuaVmProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.process.read_bytes(address, buffer)

    }
}

impl LuaVmProcess for LiveLuaVmProcess {
    fn require_current(&self) -> Result<(), String> {

        self.auth.require_active()?;
        self.require_target_current()

    }

    fn module_base(&self) -> usize {

        self.process.module_base

    }

    fn module_size(&self) -> usize {

        self.process.module_size

    }

    fn client_bounds(&self) -> Option<WindowBounds> {

        self.process.client_bounds()

    }

    fn client_size(&self) -> Option<(u32, u32)> {

        self.process.client_size()

    }

    fn foreground(&self) -> bool {

        self.process.should_show_overlay()

    }

    fn target_hwnd(&self) -> usize {

        self.process.hwnd.0 as usize

    }

    fn cursor_position(&self) -> Option<Vec2> {

        crate::services::input::output::cursor_position(self.process.hwnd)

    }

    fn client_version(&self) -> &str {

        &self.process.version

    }

    fn executable_sha256(&self) -> &str {

        self.process.identity_sha256()

    }

    fn device_id(&self) -> Option<String> {

        self.auth.snapshot().device_id

    }

    fn check_private_data(&self, address: usize, count: usize, writable: bool) -> Result<(), String> {

        self.process.check_private_data(address, count, writable)

    }

    fn write_private_data(&self, address: usize, bytes: &[u8]) -> Result<(), String> {

        self.require_current()?;
        self.process.write_private_data(address, bytes, || self.require_target_current())

    }

    fn write_fastflag(&self, offset: usize, bytes: &[u8; 4]) -> Result<(), String> {

        self.require_current()?;
        self.auth.require_active()?;
        if self.process.version != offsets::fastflags::client_version() {
            return Err(format!(
                "FastFlag offsets target {}, attached target is {}",
                offsets::fastflags::client_version(),
                self.process.version
            ));
        }
        if offset.saturating_add(bytes.len()) > self.process.module_size {
            return Err("FastFlag offset exceeds the target module".to_string());
        }
        let address = self
            .process
            .module_base
            .checked_add(offset)
            .ok_or_else(|| "FastFlag address overflow".to_string())?;
        self.process
            .write_bytes(address, bytes)
            .map_err(|error| format!("FastFlag write failed: {error}"))?;
        self.require_current()

    }

    fn can_write(&self) -> bool {

        self.process.can_write()

    }
}
