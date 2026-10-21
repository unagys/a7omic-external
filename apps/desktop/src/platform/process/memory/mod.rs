use std::ffi::c_void;
use std::sync::{Arc, LazyLock, Mutex, Weak};

use bytemuck::{Pod, bytes_of, bytes_of_mut};
use thiserror::Error;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_GUARD, PAGE_NOACCESS, VirtualQueryEx,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow, GetWindowThreadProcessId, IsIconic};

use crate::auth_services::{AuthService, CoreCapability};
use crate::offsets;

use super::target_exe;
use super::discovery::find_module;
use super::identity::{TargetIdentityManifest, observe_process, process_identity_current};
use super::selection::{select_authorized_target, target_foreground_window};

pub(crate) fn is_target_foreground() -> bool {

    target_foreground_window().is_some()

}

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("target process was not found")]
    NotFound,
    #[error("multiple matching target processes were found")]
    Ambiguous,
    #[error("target build {actual} does not match expected build {expected}")]
    VersionMismatch { actual: String, expected: String },
    #[error(
        "target executable SHA-256 {sha256} has no bundled offset table (folder: {folder_version})"
    )]
    UnknownBinary { sha256: String, folder_version: String },
    #[error("Windows API failed: {0}")]
    Windows(#[from] windows::core::Error),
    #[error("Windows {operation} failed at 0x{address:x}: {source}")]
    MemoryApi {
        operation: &'static str,
        address: usize,
        source: windows::core::Error,
    },
    #[error("memory transfer at 0x{address:x} was incomplete: {actual}/{expected} bytes")]
    PartialTransfer {
        address: usize,
        actual: usize,
        expected: usize,
    },
    #[error("target process does not grant memory write access")]
    WriteUnavailable,
    #[error("target identity rejected: {0}")]
    Identity(String),
    #[error("privileged memory write was denied")]
    Authorization,
    #[error("remote string is invalid")]
    InvalidString,
    #[error("remote address 0x{base:x} + 0x{offset:x} overflowed")]
    AddressOverflow { base: usize, offset: usize },
}

pub trait ProcessIo: Send + Sync {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError>;

    fn target_foreground(&self) -> Option<bool> {

        None

    }
}

pub trait ProcessWrite: Send + Sync {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError>;
}

pub trait ProcessMemory: ProcessIo + ProcessWrite {}

impl<T> ProcessMemory for T where T: ProcessIo + ProcessWrite {}

pub struct TargetProcess {
    auth: AuthService,
    handle: HANDLE,
    write_handle: Option<HANDLE>,
    pub pid: u32,
    pub hwnd: HWND,
    pub module_base: usize,
    pub module_size: usize,
    pub version: String,
    pub executable_path: String,
    identity_manifest: TargetIdentityManifest,
    process_start_time_100ns: u64,
    _offset_lease: Arc<OffsetLease>,
}

struct OffsetLease {
    version: String,
}

#[allow(non_upper_case_globals)]
static offset_lease_slot: LazyLock<Mutex<Weak<OffsetLease>>> = LazyLock::new(|| Mutex::new(Weak::new()));

fn lease_offsets(version: &str) -> Result<Arc<OffsetLease>, ProcessError> {

    let mut lease = offset_lease_slot.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(active) = lease.upgrade() {

        if active.version != version {
            return Err(ProcessError::VersionMismatch {
                actual: version.to_string(),
                expected: active.version.clone(),
            });
        }
        return Ok(active);

    }

    let index = offsets::version_index(version).ok_or_else(|| ProcessError::VersionMismatch {
        actual: version.to_string(),
        expected: offsets::SUPPORTED_VERSIONS.join(", "),
    })?;
    offsets::activate_version(index);
    let active = Arc::new(OffsetLease { version: version.to_string() });
    *lease = Arc::downgrade(&active);
    Ok(active)

}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MemoryRegion {
    pub(crate) base: usize,
    pub(crate) size: usize,
}

mod access;
mod target;
mod pages;

mod io;
pub(crate) use io::CleanupProcess;
use io::close_handle;
pub use io::{WindowBounds, read_value, write_value};
