use super::*;

impl TargetProcess {
    pub(crate) fn try_clone(&self, writable: bool) -> Result<Self, ProcessError> {

        let mut cloned = self.try_clone_reader()?;
        if writable && self.write_handle.is_some() {

            let handle = unsafe {
                OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_WRITE | PROCESS_VM_OPERATION, false, self.pid)?
            };
            if !process_identity_current(
                handle,
                self.pid,
                self.hwnd,
                &self.identity_manifest,
                self.process_start_time_100ns,
            ) {

                close_handle(handle);
                return Err(ProcessError::Identity("target identity changed before writer clone".to_string()));

            }
            cloned.write_handle = Some(handle);

        }
        Ok(cloned)

    }

    pub(crate) fn identity_sha256(&self) -> &str {

        &self.identity_manifest.sha256

    }

    pub(crate) fn client_size(&self) -> Option<(u32, u32)> {

        self.client_bounds().map(|bounds| (bounds.width, bounds.height))

    }

    pub(crate) fn check_private_data(&self, address: usize, count: usize, writable: bool) -> Result<(), String> {

        if !self.identity_current() {
            return Err("target identity changed before private data check".to_string());
        }
        super::pages::check(self.handle.0, address, count, writable)

    }

    pub(crate) fn write_private_data(
        &self,
        address: usize,
        bytes: &[u8],
        check: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {

        if !self.identity_current() {
            return Err("target identity changed before private data write".to_string());
        }
        let handle = self.write_handle.ok_or_else(|| ProcessError::WriteUnavailable.to_string())?;
        let permit = self
            .auth
            .authorize(CoreCapability::MemoryWrite)
            .map_err(|_| ProcessError::Authorization.to_string())?;
        permit
            .run_if_valid(CoreCapability::MemoryWrite, || {

                check()?;
                super::pages::write(handle.0, address, bytes)

            })
            .ok_or_else(|| ProcessError::Authorization.to_string())?

    }

    pub(crate) fn try_clone_reader(&self) -> Result<Self, ProcessError> {

        let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, self.pid)? };
        if !process_identity_current(
            handle,
            self.pid,
            self.hwnd,
            &self.identity_manifest,
            self.process_start_time_100ns,
        ) {

            close_handle(handle);
            return Err(ProcessError::Identity("target identity changed before reader clone".to_string()));

        }

        Ok(Self {
            auth: self.auth.clone(),
            handle,
            write_handle: None,
            pid: self.pid,
            hwnd: self.hwnd,
            module_base: self.module_base,
            module_size: self.module_size,
            version: self.version.clone(),
            executable_path: self.executable_path.clone(),
            identity_manifest: self.identity_manifest.clone(),
            process_start_time_100ns: self.process_start_time_100ns,
            _offset_lease: self._offset_lease.clone(),
        })

    }

    pub(crate) fn private_region(&self, address: usize) -> Option<MemoryRegion> {

        let mut info = MEMORY_BASIC_INFORMATION::default();
        let written = unsafe {
            VirtualQueryEx(
                self.handle,
                Some(address as *const c_void),
                &mut info,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };

        (written != 0
            && info.RegionSize != 0
            && info.State == MEM_COMMIT
            && info.Type == MEM_PRIVATE
            && !info.Protect.contains(PAGE_GUARD)
            && !info.Protect.contains(PAGE_NOACCESS))
        .then_some(MemoryRegion { base: info.BaseAddress as usize, size: info.RegionSize })

    }

    pub(super) fn raw_write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {

        let handle = self.write_handle.ok_or(ProcessError::WriteUnavailable)?;
        let mut transferred = 0;
        if let Err(source) = unsafe {
            WriteProcessMemory(
                handle,
                address as *const c_void,
                buffer.as_ptr().cast(),
                buffer.len(),
                Some(&mut transferred),
            )
        } {
            return Err(ProcessError::MemoryApi { operation: "write", address, source });
        }
        if transferred != buffer.len() {
            return Err(ProcessError::PartialTransfer { address, actual: transferred, expected: buffer.len() });
        }

        Ok(())

    }

    pub fn attach(auth: AuthService) -> Result<Self, ProcessError> {

        let selected = select_authorized_target()?;
        let pid = selected.pid;
        let hwnd = selected.hwnd;
        let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid)? };

        let observed = match observe_process(handle) {

            Ok(observed) => observed,
            Err(error) => {

                close_handle(handle);
                return Err(ProcessError::Identity(error));

            }

        };
        if let Err(error) = selected.verify_observed(&observed) {

            close_handle(handle);
            return Err(ProcessError::Identity(error));

        }
        if observed.start_time_100ns != selected.identity.start_time_100ns {

            close_handle(handle);
            return Err(ProcessError::Identity("target PID was reused during attachment".to_string()));

        }

        let version = match offsets::version_for_binary_sha256(&observed.sha256) {

            Some(version) => version.to_string(),
            None => {

                close_handle(handle);
                return Err(ProcessError::UnknownBinary { sha256: observed.sha256, folder_version: observed.build_id });

            }

        };
        let offset_lease = match lease_offsets(&version) {

            Ok(lease) => lease,
            Err(error) => {

                close_handle(handle);
                return Err(error);

            }

        };
        let (module_base, module_size) = match find_module(pid, target_exe) {

            Ok(module) => module,
            Err(error) => {

                close_handle(handle);
                return Err(error);

            }

        };
        if !process_identity_current(handle, pid, hwnd, &selected.manifest, observed.start_time_100ns) {

            close_handle(handle);
            return Err(ProcessError::Identity("target identity changed during attachment".to_string()));

        }
        let write_handle = unsafe {
            OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_WRITE | PROCESS_VM_OPERATION, false, pid).ok()
        };
        if let Some(write) = write_handle {

            let write_identity = observe_process(write).and_then(|identity| selected.verify_observed(&identity));
            if let Err(error) = write_identity {

                close_handle(write);
                close_handle(handle);
                return Err(ProcessError::Identity(error));

            }

        }

        Ok(Self {
            auth,
            handle,
            write_handle,
            pid,
            hwnd,
            module_base,
            module_size,
            version,
            executable_path: observed.executable_path,
            identity_manifest: selected.manifest,
            process_start_time_100ns: observed.start_time_100ns,
            _offset_lease: offset_lease,
        })

    }

    pub fn read<T: Pod>(&self, address: usize) -> Result<T, ProcessError> {

        read_value(self, address)

    }

    pub fn write<T: Pod>(&self, address: usize, value: &T) -> Result<(), ProcessError> {

        write_value(self, address, value)

    }

    pub fn is_alive(&self) -> bool {

        self.identity_current()

    }

    pub(crate) fn has_exited(&self) -> Result<bool, ProcessError> {

        use windows::Win32::Foundation::STILL_ACTIVE;
        use windows::Win32::System::Threading::GetExitCodeProcess;

        let mut code = 0;
        // this owned handle still identifies the original process after its window disappears.
        unsafe { GetExitCodeProcess(self.handle, &mut code) }?;
        Ok(code != STILL_ACTIVE.0 as u32)

    }

    pub fn can_write(&self) -> bool {

        self.write_handle.is_some() && self.identity_current()

    }

    pub(crate) fn identity_token(&self) -> u64 {

        self.process_start_time_100ns

    }

    pub(crate) fn cleanup(&self) -> CleanupProcess<'_> {

        CleanupProcess { process: self }

    }

    pub fn client_bounds(&self) -> Option<WindowBounds> {

        if !self.identity_current() {
            return None;
        }

        let mut rect = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut rect).ok()? };
        let mut origin = POINT { x: rect.left, y: rect.top };
        unsafe { ClientToScreen(self.hwnd, &mut origin).ok().ok()? };
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;

        if width <= 0 || height <= 0 {
            return None;
        }

        Some(WindowBounds {
            x: origin.x,
            y: origin.y,
            width: width as u32,
            height: height as u32,
        })

    }

    pub fn should_show_overlay(&self) -> bool {

        if !self.identity_current() {
            return false;
        }

        let foreground = unsafe { GetForegroundWindow() };
        let mut foreground_pid = 0;
        unsafe {
            GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
        }
        unsafe { !IsIconic(self.hwnd).as_bool() && foreground_pid == self.pid }

    }

    pub(super) fn identity_current(&self) -> bool {

        process_identity_current(
            self.handle,
            self.pid,
            self.hwnd,
            &self.identity_manifest,
            self.process_start_time_100ns,
        )

    }
}
