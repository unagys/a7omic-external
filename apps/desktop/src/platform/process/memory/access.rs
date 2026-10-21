use super::*;

impl std::fmt::Debug for TargetProcess {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {

        formatter
            .debug_struct("TargetProcess")
            .field("pid", &self.pid)
            .field("module_base", &self.module_base)
            .field("module_size", &self.module_size)
            .field("version", &self.version)
            .field("executable_path", &self.executable_path)
            .finish_non_exhaustive()

    }
}

// safety: owned process handles are usable across threads and only closed by exclusive drop.
// hwnd is borrowed, never dereferenced or destroyed here, and the remaining fields are send/sync.
unsafe impl Send for TargetProcess {}
// safety: shared calls keep handles immutable and use caller-owned buffers for kernel memory io.
unsafe impl Sync for TargetProcess {}

impl Drop for TargetProcess {
    fn drop(&mut self) {

        unsafe {

            let _ = CloseHandle(self.handle);
            if let Some(handle) = self.write_handle.take() {
                let _ = CloseHandle(handle);
            }

        }

    }
}

impl ProcessIo for TargetProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let mut transferred = 0;
        if let Err(source) = unsafe {
            ReadProcessMemory(
                self.handle,
                address as *const c_void,
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                Some(&mut transferred),
            )
        } {
            return Err(ProcessError::MemoryApi { operation: "read", address, source });
        }

        if transferred != buffer.len() {
            return Err(ProcessError::PartialTransfer { address, actual: transferred, expected: buffer.len() });
        }

        Ok(())

    }

    fn target_foreground(&self) -> Option<bool> {

        Some(self.should_show_overlay())

    }
}

impl ProcessWrite for TargetProcess {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        if !self.identity_current() {
            return Err(ProcessError::Identity("target identity changed before memory write".to_string()));
        }

        let permit = self.auth.authorize(CoreCapability::MemoryWrite).map_err(|_| ProcessError::Authorization)?;
        permit
            .run_if_valid(CoreCapability::MemoryWrite, || self.raw_write_bytes(address, buffer))
            .ok_or(ProcessError::Authorization)?

    }
}
