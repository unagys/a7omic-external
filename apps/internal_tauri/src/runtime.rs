use std::path::Path;

use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("{operation}: {source}")]
    Io {
        operation: &'static str,
        source: std::io::Error,
    },
    #[error("Missing runtime export: {0}")]
    MissingExport(&'static str),
    #[error("Runtime ABI {0} is unsupported")]
    Abi(u32),
    #[error("{operation} returned runtime code {code}")]
    Code { operation: &'static str, code: u32 },
    #[error("Invalid runtime status: {0}")]
    Status(&'static str),
    #[error("DLL checks require Windows")]
    Unsupported,
}

#[derive(Debug, Serialize)]
pub struct RuntimeCheck {
    pub scope: &'static str,
    pub abi_version: u32,
    pub process_id: u32,
    pub load_cycles: u32,
    pub lifecycle_passed: bool,
    pub game_features_available: bool,
}

#[cfg(not(windows))]
pub fn check_runtime(_path: &Path) -> Result<RuntimeCheck, RuntimeError> {

    Err(RuntimeError::Unsupported)

}

#[cfg(windows)]
pub use windows::check_runtime;

#[cfg(windows)]
mod windows {
    use std::{ffi::CStr, os::windows::ffi::OsStrExt, ptr};

    use a7omic_internal_protocol::{self as protocol, AbiFn, RuntimeStatus, StartFn, StatusFn, StopFn};
    use windows_sys::Win32::{
        Foundation::{FreeLibrary, HMODULE},
        System::LibraryLoader::{
            GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LoadLibraryExW,
        },
    };

    use super::*;

    struct Module(HMODULE);

    impl Module {
        fn load(path: &Path) -> Result<Self, RuntimeError> {

            let path = path.canonicalize().map_err(|source| RuntimeError::Io { operation: "Resolve DLL", source })?;
            let wide: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            // the absolute utf-16 path is terminated and remains alive during the call.
            let module = unsafe {
                LoadLibraryExW(
                    wide.as_ptr(),
                    ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
                )
            };
            if module.is_null() {
                return Err(RuntimeError::Io {
                    operation: "Load DLL",
                    source: std::io::Error::last_os_error(),
                });
            }
            Ok(Self(module))

        }

        fn export(&self, name: &'static CStr) -> Result<unsafe extern "system" fn() -> isize, RuntimeError> {

            // the owned module is still loaded and the export name is nul-terminated.
            unsafe { GetProcAddress(self.0, name.as_ptr().cast()) }
                .ok_or_else(|| RuntimeError::MissingExport(name.to_str().unwrap_or("unknown")))

        }

        fn unload(&mut self) -> Result<(), RuntimeError> {

            if self.0.is_null() {
                return Ok(());
            }
            // every api call has returned before releasing this loadlibrary reference.
            if unsafe { FreeLibrary(self.0) } == 0 {
                return Err(RuntimeError::Io {
                    operation: "Unload DLL",
                    source: std::io::Error::last_os_error(),
                });
            }
            self.0 = ptr::null_mut();
            Ok(())

        }
    }

    impl Drop for Module {
        fn drop(&mut self) {

            if let Err(error) = self.unload() {
                eprintln!("{error}");
            }

        }
    }

    struct RuntimeDll {
        module: Module,
        start: StartFn,
        status: StatusFn,
        stop: StopFn,
        session: Option<u64>,
    }

    impl RuntimeDll {
        fn load(path: &Path) -> Result<Self, RuntimeError> {

            let module = Module::load(path)?;
            // these names and system signatures are the versioned c abi contract.
            let abi = unsafe {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, AbiFn>(
                    module.export(c"a7omic_internal_abi")?,
                )
            };
            // the function pointer is called only while its owning module is loaded.
            let version = unsafe { abi() };
            if version != protocol::abi_version {
                return Err(RuntimeError::Abi(version));
            }
            // version negotiation precedes all struct-returning api calls.
            let (start, status, stop) = unsafe {
                (
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, StartFn>(
                        module.export(c"a7omic_internal_start")?,
                    ),
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, StatusFn>(
                        module.export(c"a7omic_internal_status")?,
                    ),
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, StopFn>(
                        module.export(c"a7omic_internal_stop")?,
                    ),
                )
            };
            Ok(Self { module, start, status, stop, session: None })

        }

        fn status(&self) -> Result<RuntimeStatus, RuntimeError> {

            // the negotiated export remains valid for this module's lifetime.
            let status = unsafe { (self.status)() };
            if status.abi_version != protocol::abi_version
                || status.size != std::mem::size_of::<RuntimeStatus>() as u32
                || status.process_id != std::process::id()
                || status.error != protocol::ok
                || status.game_features_available != 0
            {
                return Err(RuntimeError::Status("ABI, process, size, error, or capabilities"));
            }
            Ok(status)

        }

        fn start(&mut self) -> Result<u64, RuntimeError> {

            // the negotiated export remains valid for this module's lifetime.
            let reply = unsafe { (self.start)(protocol::abi_version) };
            if reply.code != protocol::ok {
                return Err(RuntimeError::Code { operation: "Start DLL", code: reply.code });
            }
            self.session = Some(reply.session);
            if reply.session == 0 || reply.reserved != 0 {
                return Err(RuntimeError::Status("start reply"));
            }
            let status = self.status()?;
            if status.state != protocol::running || status.session != reply.session {
                return Err(RuntimeError::Status("running session"));
            }
            Ok(reply.session)

        }

        fn stop(&mut self) -> Result<(), RuntimeError> {

            if let Some(session) = self.session {

                // only the session started by this owner may be stopped.
                let code = unsafe { (self.stop)(session) };
                if code != protocol::ok {
                    return Err(RuntimeError::Code { operation: "Stop DLL", code });
                }
                let status = self.status()?;
                if status.state != protocol::stopped || status.session != session {
                    return Err(RuntimeError::Status("stopped session"));
                }
                self.session = None;

            }
            Ok(())

        }

        fn unload(mut self) -> Result<(), RuntimeError> {

            self.stop()?;
            self.module.unload()

        }
    }

    impl Drop for RuntimeDll {
        fn drop(&mut self) {

            if let Err(error) = self.stop() {

                // pin failed shutdowns rather than unmapping potentially active code.
                self.module.0 = ptr::null_mut();
                eprintln!("Runtime remains loaded after failed shutdown: {error}");

            }

        }
    }

    pub fn check_runtime(path: &Path) -> Result<RuntimeCheck, RuntimeError> {

        for _ in 0..3 {

            let mut dll = RuntimeDll::load(path)?;
            let initial = dll.status()?;
            if initial.state != protocol::stopped || initial.session != 0 {
                return Err(RuntimeError::Status("fresh load"));
            }

            // negative calls use the same negotiated signatures and retained module.
            if unsafe { (dll.start)(0) }.code != protocol::bad_abi || dll.status()? != initial {
                return Err(RuntimeError::Status("unsupported ABI mutated state"));
            }
            let first = dll.start()?;
            if unsafe { (dll.start)(protocol::abi_version) }.code != protocol::busy || dll.status()?.session != first {
                return Err(RuntimeError::Status("duplicate start"));
            }
            dll.stop()?;
            // a repeated stop for this session is idempotent.
            if unsafe { (dll.stop)(first) } != protocol::ok {
                return Err(RuntimeError::Status("duplicate stop"));
            }
            let second = dll.start()?;
            if second <= first || unsafe { (dll.stop)(first) } != protocol::stale_session {
                return Err(RuntimeError::Status("stale session"));
            }
            let active = dll.status()?;
            if active.state != protocol::running || active.session != second {
                return Err(RuntimeError::Status("stale stop mutated state"));
            }
            dll.unload()?;

        }

        Ok(RuntimeCheck {
            scope: "host_local",
            abi_version: protocol::abi_version,
            process_id: std::process::id(),
            load_cycles: 3,
            lifecycle_passed: true,
            game_features_available: false,
        })

    }
}
