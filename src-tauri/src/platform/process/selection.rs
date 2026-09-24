use std::path::Path;
use std::sync::{LazyLock, Mutex};

use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::offsets;

use super::discovery::{find_processes, find_window};
use super::identity::{
    ObservedTargetIdentity, TargetIdentityManifest, load_target_manifest, observe_process,
    process_identity_current, verify_process,
};
use super::{ProcessError, TARGET_EXE};

static __TARGET_CACHE: LazyLock<Mutex<Option<CachedTarget>>> = LazyLock::new(|| Mutex::new(None));

pub(super) struct AuthorizedTarget {
    pub pid: u32,
    pub hwnd: HWND,
    pub identity: ObservedTargetIdentity,
    pub manifest: TargetIdentityManifest,
    mode: IdentityMode,
}

#[derive(Clone)]
struct CachedTarget {
    pid: u32,
    hwnd: usize,
    identity: ObservedTargetIdentity,
    manifest: TargetIdentityManifest,
    mode: IdentityMode,
}

impl CachedTarget {
    fn from_target(target: AuthorizedTarget) -> Self {
        Self {
            pid: target.pid,
            hwnd: target.hwnd.0 as usize,
            identity: target.identity,
            manifest: target.manifest,
            mode: target.mode,
        }
    }

    fn into_target(self) -> AuthorizedTarget {
        AuthorizedTarget {
            pid: self.pid,
            hwnd: HWND(self.hwnd as *mut _),
            identity: self.identity,
            manifest: self.manifest,
            mode: self.mode,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum IdentityMode {
    Manifest,
    DevPinned,
}

impl AuthorizedTarget {
    pub(super) fn verify_observed(&self, observed: &ObservedTargetIdentity) -> Result<(), String> {
        match self.mode {
            IdentityMode::Manifest => verify_process(&self.manifest, observed),
            IdentityMode::DevPinned if observed == &self.identity => Ok(()),
            IdentityMode::DevPinned => {
                Err("development target identity changed during attachment".to_string())
            }
        }
    }
}

pub(super) fn select_authorized_target() -> Result<AuthorizedTarget, ProcessError> {
    let mut cache = __TARGET_CACHE
        .lock()
        .unwrap_or_else(|error| error.into_inner());

    select_cached(&mut cache, cached_target_current, || {
        select_target().map(CachedTarget::from_target)
    })
    .map(CachedTarget::into_target)
}

fn select_target() -> Result<AuthorizedTarget, ProcessError> {
    let manifest = load_target_manifest().map_err(ProcessError::Identity)?;
    let allow_dev = cfg!(debug_assertions) && manifest.is_none();
    if manifest.is_none() && !allow_dev {
        return Err(ProcessError::Identity(
            "target identity manifest is required for release builds".to_string(),
        ));
    }
    let window_title = manifest
        .as_ref()
        .map(|manifest| manifest.window_title.as_str())
        .unwrap_or("Roblox");
    let pids = find_processes(TARGET_EXE)?;
    let mut verified = Vec::new();
    let mut rejected = None;

    for pid in pids {
        let Some(hwnd) = find_window(pid, window_title) else {
            continue;
        };
        let handle =
            match unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) } {
                Ok(handle) => handle,
                Err(error) => {
                    rejected = Some(format!("target process {pid} cannot be inspected: {error}"));
                    continue;
                }
            };
        let observed = observe_process(handle).and_then(|identity| {
            let (identity_manifest, mode) =
                authorize_identity(manifest.as_ref(), &identity, window_title, allow_dev)?;
            Ok((identity, identity_manifest, mode))
        });
        unsafe {
            let _ = CloseHandle(handle);
        }
        match observed {
            Ok((identity, identity_manifest, mode)) => {
                verified.push((pid, hwnd, identity, identity_manifest, mode));
            }
            Err(error) => rejected = Some(error),
        }
    }

    let empty = rejected.map_or(ProcessError::NotFound, ProcessError::Identity);
    let (pid, hwnd, identity, manifest, mode) = select_single(verified, empty)?;
    Ok(AuthorizedTarget {
        pid,
        hwnd,
        identity,
        manifest,
        mode,
    })
}

fn select_cached<T: Clone, E>(
    cache: &mut Option<T>,
    is_current: impl FnOnce(&T) -> bool,
    select: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    if cache.as_ref().is_some_and(is_current) {
        return Ok(cache.as_ref().expect("verified cache entry").clone());
    }

    *cache = None;
    let selected = select()?;
    *cache = Some(selected.clone());
    Ok(selected)
}

fn cached_target_current(target: &CachedTarget) -> bool {
    let Ok(handle) = (unsafe {
        OpenProcess(
            PROCESS_QUERY_INFORMATION | PROCESS_VM_READ,
            false,
            target.pid,
        )
    }) else {
        return false;
    };
    let current = process_identity_current(
        handle,
        target.pid,
        HWND(target.hwnd as *mut _),
        &target.manifest,
        target.identity.start_time_100ns,
    );
    unsafe {
        let _ = CloseHandle(handle);
    }
    current
}

fn cached_foreground_target(foreground_pid: u32, foreground: HWND) -> Option<Option<HWND>> {
    let cache = __TARGET_CACHE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    cache.as_ref().map(|target| {
        (target.pid == foreground_pid && target.hwnd == foreground.0 as usize).then_some(foreground)
    })
}

fn authorize_identity(
    manifest: Option<&TargetIdentityManifest>,
    observed: &ObservedTargetIdentity,
    window_title: &str,
    allow_dev: bool,
) -> Result<(TargetIdentityManifest, IdentityMode), String> {
    if let Some(manifest) = manifest {
        verify_process(manifest, observed)?;
        return Ok((manifest.clone(), IdentityMode::Manifest));
    }
    if !allow_dev {
        return Err("target identity manifest is required".to_string());
    }
    if Path::new(&observed.executable_path)
        .file_name()
        .is_none_or(|name| !name.to_string_lossy().eq_ignore_ascii_case(TARGET_EXE))
        || window_title.trim().is_empty()
    {
        return Err("development target metadata is invalid".to_string());
    }
    Ok((
        TargetIdentityManifest {
            executable_path: observed.executable_path.clone(),
            sha256: observed.sha256.clone(),
            build_id: observed.build_id.clone(),
            window_title: window_title.to_string(),
        },
        IdentityMode::DevPinned,
    ))
}

pub(crate) fn target_version() -> Option<String> {
    select_authorized_target().ok().and_then(|target| {
        offsets::version_for_binary_sha256(&target.identity.sha256).map(str::to_string)
    })
}

pub(crate) fn target_foreground_window() -> Option<HWND> {
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.0.is_null() {
        return None;
    }
    let mut foreground_pid = 0;
    unsafe { GetWindowThreadProcessId(foreground, Some(&mut foreground_pid)) };
    if let Some(cached) = cached_foreground_target(foreground_pid, foreground) {
        return cached;
    }
    if !find_processes(TARGET_EXE).ok()?.contains(&foreground_pid) {
        return None;
    }
    let target = select_authorized_target().ok()?;
    (target.pid == foreground_pid && target.hwnd == foreground).then_some(foreground)
}

fn select_single<T>(mut values: Vec<T>, empty: ProcessError) -> Result<T, ProcessError> {
    match values.len() {
        0 => Err(empty),
        1 => Ok(values.pop().unwrap()),
        _ => Err(ProcessError::Ambiguous),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed_fishstrap_target() -> ObservedTargetIdentity {
        ObservedTargetIdentity {
            executable_path: r"C:\Users\tester\AppData\Local\Fishstrap\Versions\version-test\RobloxPlayerBeta.exe"
                .to_string(),
            sha256: "a".repeat(64),
            build_id: "version-test".to_string(),
            start_time_100ns: 42,
        }
    }

    #[test]
    fn debug_target_without_manifest_pins_the_exact_observed_identity() {
        let observed = observed_fishstrap_target();

        let (manifest, mode) = authorize_identity(None, &observed, "Roblox", true).unwrap();

        assert_eq!(mode, IdentityMode::DevPinned);
        assert_eq!(manifest.executable_path, observed.executable_path);
        assert_eq!(manifest.sha256, observed.sha256);
        assert_eq!(manifest.build_id, observed.build_id);
        assert_eq!(manifest.window_title, "Roblox");
    }

    #[test]
    fn repeated_selection_reuses_the_verified_target() {
        let mut cache = None;
        let mut selections = 0;

        let first = select_cached(
            &mut cache,
            |_| true,
            || {
                selections += 1;
                Ok::<_, ()>(42)
            },
        )
        .unwrap();
        let second = select_cached(
            &mut cache,
            |_| true,
            || {
                selections += 1;
                Ok::<_, ()>(84)
            },
        )
        .unwrap();

        assert_eq!((first, second), (42, 42));
        assert_eq!(selections, 1);
    }

    #[test]
    fn exact_identity_selection_rejects_ambiguity() {
        assert!(matches!(
            select_single::<u32>(Vec::new(), ProcessError::NotFound),
            Err(ProcessError::NotFound)
        ));
        assert_eq!(select_single(vec![42], ProcessError::NotFound).unwrap(), 42);
        assert!(matches!(
            select_single(vec![42, 84], ProcessError::NotFound),
            Err(ProcessError::Ambiguous)
        ));
    }
}
