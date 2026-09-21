use std::os::windows::io::{FromRawHandle, IntoRawHandle, OwnedHandle};

use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE, HWND};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
};

use crate::auth_services::AuthService;

use super::super::identity::{TargetIdentityManifest, observe_process, process_identity_current};
use super::super::selection::IdentityMode;
use super::{ProcessError, TargetProcess, close_handle};

pub(crate) struct ProcessStart {
    account: Option<super::super::__account::AccountTarget>,
    auth: AuthService,
    write_handle: Option<OwnedHandle>,
    pid: u32,
    hwnd: usize,
    module_base: usize,
    module_size: usize,
    version: String,
    executable_path: String,
    identity_manifest: TargetIdentityManifest,
    identity_mode: IdentityMode,
    process_start_time_100ns: u64,
}

struct ReaderIdentityEvidence<'a> {
    path: &'a str,
    sha256: &'a str,
    build: &'a str,
    start_time_100ns: u64,
}

fn verify_cloned_reader_identity(
    expected: ReaderIdentityEvidence<'_>,
    observed: ReaderIdentityEvidence<'_>,
) -> Result<(), String> {
    if !expected.path.eq_ignore_ascii_case(observed.path) {
        return Err("cloned reader executable path changed".to_string());
    }
    if !expected.sha256.eq_ignore_ascii_case(observed.sha256) {
        return Err("cloned reader SHA-256 changed".to_string());
    }
    if expected.build != observed.build {
        return Err("cloned reader build identity changed".to_string());
    }
    if expected.start_time_100ns != observed.start_time_100ns {
        return Err("cloned reader process start time changed".to_string());
    }
    Ok(())
}

impl TargetProcess {
    pub(crate) fn try_clone(&self, writable: bool) -> Result<Self, ProcessError> {
        if !self.identity_current() {
            return Err(ProcessError::Identity(
                "process target identity changed before cloning".to_string(),
            ));
        }
        let handle = duplicate_handle(self.handle)?;
        let start = self.prepare_clone(writable)?;
        let process = Self {
            account: start.account,
            auth: start.auth,
            handle: HANDLE(handle.into_raw_handle()),
            write_handle: start
                .write_handle
                .map(|write| HANDLE(write.into_raw_handle())),
            pid: start.pid,
            hwnd: HWND(start.hwnd as *mut _),
            module_base: start.module_base,
            module_size: start.module_size,
            version: start.version,
            executable_path: start.executable_path,
            identity_manifest: start.identity_manifest,
            identity_mode: start.identity_mode,
            process_start_time_100ns: start.process_start_time_100ns,
        };
        if !process.identity_current() {
            return Err(ProcessError::Identity(
                "cloned process target identity is no longer current".to_string(),
            ));
        }
        Ok(process)
    }

    pub(crate) fn prepare_clone(&self, writable: bool) -> Result<ProcessStart, ProcessError> {
        let write_handle = self
            .write_handle
            .filter(|_| writable)
            .map(duplicate_handle)
            .transpose()?;
        Ok(ProcessStart {
            account: self.account,
            auth: self.auth.clone(),
            write_handle,
            pid: self.pid,
            hwnd: self.hwnd.0 as usize,
            module_base: self.module_base,
            module_size: self.module_size,
            version: self.version.clone(),
            executable_path: self.executable_path.clone(),
            identity_manifest: self.identity_manifest.clone(),
            identity_mode: self.identity_mode,
            process_start_time_100ns: self.process_start_time_100ns,
        })
    }
}

fn duplicate_handle(source: HANDLE) -> Result<OwnedHandle, ProcessError> {
    let mut duplicate = HANDLE::default();
    // the duplicate keeps the verified process object, even if its pid is reused.
    unsafe {
        let current = GetCurrentProcess();
        DuplicateHandle(
            current,
            source,
            current,
            &mut duplicate,
            0,
            false,
            DUPLICATE_SAME_ACCESS,
        )?;
        // only the successful duplicate is transferred into owned storage.
        Ok(OwnedHandle::from_raw_handle(duplicate.0))
    }
}

impl ProcessStart {
    pub(crate) fn matches_reader(&self, reader: &TargetProcess) -> bool {
        self.pid == reader.pid
            && self.hwnd == reader.hwnd.0 as usize
            && self.process_start_time_100ns == reader.process_start_time_100ns
            && self.module_base == reader.module_base
            && self.module_size == reader.module_size
            && self.version == reader.version
            && self
                .executable_path
                .eq_ignore_ascii_case(&reader.executable_path)
            && self.identity_manifest == reader.identity_manifest
            && self.identity_mode == reader.identity_mode
            && self.account == reader.account
    }

    pub(crate) fn open(mut self) -> Result<TargetProcess, ProcessError> {
        let mut reader = self.open_reader()?;
        if let Some(write) = self.write_handle.take() {
            reader.write_handle = Some(HANDLE(write.into_raw_handle()));
        }
        if !reader.identity_current() {
            return Err(ProcessError::Identity(
                "cloned process target identity is no longer current".to_string(),
            ));
        }
        Ok(reader)
    }

    pub(crate) fn open_reader(&self) -> Result<TargetProcess, ProcessError> {
        let hwnd = HWND(self.hwnd as *mut _);
        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, self.pid)? };
        let observed = match observe_process(handle).and_then(|observed| {
            self.identity_mode.verify_observed(
                &self.identity_manifest,
                self.process_start_time_100ns,
                &observed,
            )?;
            verify_cloned_reader_identity(
                ReaderIdentityEvidence {
                    path: &self.executable_path,
                    sha256: &self.identity_manifest.sha256,
                    build: &self.version,
                    start_time_100ns: self.process_start_time_100ns,
                },
                ReaderIdentityEvidence {
                    path: &observed.executable_path,
                    sha256: &observed.sha256,
                    build: &observed.build_id,
                    start_time_100ns: observed.start_time_100ns,
                },
            )?;
            if !process_identity_current(
                handle,
                self.pid,
                hwnd,
                &self.identity_manifest,
                self.process_start_time_100ns,
            ) {
                return Err("cloned reader target identity is no longer current".to_string());
            }
            Ok(observed)
        }) {
            Ok(observed) => observed,
            Err(error) => {
                close_handle(handle);
                return Err(ProcessError::Identity(error));
            }
        };
        Ok(TargetProcess {
            account: self.account,
            auth: self.auth.clone(),
            handle,
            write_handle: None,
            pid: self.pid,
            hwnd,
            module_base: self.module_base,
            module_size: self.module_size,
            version: observed.build_id,
            executable_path: observed.executable_path,
            identity_manifest: self.identity_manifest.clone(),
            identity_mode: self.identity_mode,
            process_start_time_100ns: self.process_start_time_100ns,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::System::Threading::{GetCurrentProcessId, GetProcessId};

    #[test]
    fn duplicate_keeps_the_same_process_after_the_original_closes() {
        let source = duplicate_handle(unsafe { GetCurrentProcess() }).unwrap();
        let duplicate = duplicate_handle(HANDLE(source.as_raw_handle())).unwrap();
        let expected = unsafe { GetCurrentProcessId() };
        drop(source);
        assert_eq!(
            unsafe { GetProcessId(HANDLE(duplicate.as_raw_handle())) },
            expected
        );
    }

    #[test]
    fn duplicate_rejects_a_null_handle() {
        assert!(duplicate_handle(HANDLE::default()).is_err());
    }

    #[test]
    fn cloned_reader_rejects_mismatched_cached_identity() {
        let path = r"D:\Lab\RobloxPlayerBeta.exe";
        let sha256 = "a".repeat(64);
        let mismatches = [
            (
                r"D:\Other\RobloxPlayerBeta.exe",
                sha256.as_str(),
                "version-test",
                42,
            ),
            (path, "bbbb", "version-test", 42),
            (path, sha256.as_str(), "version-other", 42),
            (path, sha256.as_str(), "version-test", 84),
        ];

        for (observed_path, observed_sha256, observed_build, observed_start) in mismatches {
            assert!(
                verify_cloned_reader_identity(
                    ReaderIdentityEvidence {
                        path,
                        sha256: &sha256,
                        build: "version-test",
                        start_time_100ns: 42,
                    },
                    ReaderIdentityEvidence {
                        path: observed_path,
                        sha256: observed_sha256,
                        build: observed_build,
                        start_time_100ns: observed_start,
                    },
                )
                .is_err()
            );
        }
    }
}
