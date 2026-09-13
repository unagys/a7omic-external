use std::path::Path;
use std::sync::{LazyLock, Mutex};

use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};

use super::__account::{self, AccountReader, AccountTarget};
use super::discovery::{find_module, find_processes, find_window};
use super::identity::{
    ObservedTargetIdentity, TargetIdentityManifest, load_target_manifest, observe_process,
    process_identity_current, verify_process,
};
use super::{__target_exe, ProcessError};

static __target_cache: LazyLock<Mutex<Option<CachedTarget>>> = LazyLock::new(|| Mutex::new(None));

pub(super) struct AuthorizedTarget {
    pub(super) account: Option<AccountTarget>,
    pub pid: u32,
    pub hwnd: HWND,
    pub identity: ObservedTargetIdentity,
    pub manifest: TargetIdentityManifest,
    pub(super) mode: IdentityMode,
}

#[derive(Clone)]
struct CachedTarget {
    account: Option<AccountTarget>,
    pid: u32,
    hwnd: usize,
    identity: ObservedTargetIdentity,
    manifest: TargetIdentityManifest,
    mode: IdentityMode,
}

impl CachedTarget {
    fn from_target(target: AuthorizedTarget) -> Self {
        Self {
            account: target.account,
            pid: target.pid,
            hwnd: target.hwnd.0 as usize,
            identity: target.identity,
            manifest: target.manifest,
            mode: target.mode,
        }
    }

    fn into_target(self) -> AuthorizedTarget {
        AuthorizedTarget {
            account: self.account,
            pid: self.pid,
            hwnd: HWND(self.hwnd as *mut _),
            identity: self.identity,
            manifest: self.manifest,
            mode: self.mode,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum IdentityMode {
    Manifest,
    DevPinned,
}

impl IdentityMode {
    pub(super) fn verify_observed(
        self,
        manifest: &TargetIdentityManifest,
        start_time_100ns: u64,
        observed: &ObservedTargetIdentity,
    ) -> Result<(), String> {
        match self {
            IdentityMode::Manifest => verify_process(manifest, observed),
            IdentityMode::DevPinned
                if cfg!(debug_assertions)
                    && observed.executable_path == manifest.executable_path
                    && observed.sha256 == manifest.sha256
                    && observed.build_id == manifest.build_id
                    && observed.start_time_100ns == start_time_100ns =>
            {
                Ok(())
            }
            IdentityMode::DevPinned => {
                Err("development target identity changed during attachment".to_string())
            }
        }
    }
}

impl AuthorizedTarget {
    pub(super) fn verify_observed(&self, observed: &ObservedTargetIdentity) -> Result<(), String> {
        self.mode
            .verify_observed(&self.manifest, self.identity.start_time_100ns, observed)
    }
}

pub(super) fn select_authorized_target() -> Result<AuthorizedTarget, ProcessError> {
    let mut cache = __target_cache
        .lock()
        .unwrap_or_else(|error| error.into_inner());

    select_cached(&mut cache, cached_target_current, || {
        select_target().map(CachedTarget::from_target)
    })
    .map(CachedTarget::into_target)
}

pub(crate) fn clear_target_cache() {
    *__target_cache
        .lock()
        .unwrap_or_else(|error| error.into_inner()) = None;
}

fn select_target() -> Result<AuthorizedTarget, ProcessError> {
    let account = __account::configured()?;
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
    let pids = find_processes(__target_exe)?;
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
            let account = account
                .map(|account| {
                    if identity.build_id != crate::offsets::__client_version {
                        return Err(
                            "target account offsets do not match the client build".to_string()
                        );
                    }
                    let (base, _) =
                        find_module(pid, __target_exe).map_err(|error| error.to_string())?;
                    __account::observe(&AccountReader(handle.0 as usize), base, account)
                        .map_err(|error| error.to_string())
                })
                .transpose()?;
            Ok((identity, identity_manifest, mode, account))
        });
        unsafe {
            let _ = CloseHandle(handle);
        }
        match observed {
            Ok((identity, identity_manifest, mode, account)) => {
                verified.push((pid, hwnd, identity, identity_manifest, mode, account));
            }
            Err(error) => rejected = Some(error),
        }
    }

    let empty = rejected.map_or(ProcessError::NotFound, ProcessError::Identity);
    let selected = if verified.len() > 1
        && let Some(index) = unique_latest_index(&verified, |entry| {
            entry.5.is_some().then_some(entry.2.start_time_100ns)
        }) {
        Ok(verified.swap_remove(index))
    } else {
        select_single(verified, empty)
    };
    let (pid, hwnd, identity, manifest, mode, account) = selected?;
    Ok(AuthorizedTarget {
        account,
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
    ) && target
        .account
        .is_none_or(|account| account.current(&AccountReader(handle.0 as usize)));
    unsafe {
        let _ = CloseHandle(handle);
    }
    current
}

fn cached_foreground_target(foreground_pid: u32, foreground: HWND) -> Option<HWND> {
    // input polling cannot wait on target hashing or account inspection.
    let cache = __target_cache.try_lock().ok()?;
    cache
        .as_ref()
        .is_some_and(|target| target.pid == foreground_pid && target.hwnd == foreground.0 as usize)
        .then_some(foreground)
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
        .is_none_or(|name| !name.to_string_lossy().eq_ignore_ascii_case(__target_exe))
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
    select_authorized_target()
        .ok()
        .map(|target| target.identity.build_id)
}

pub(crate) fn target_foreground_window() -> Option<HWND> {
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.0.is_null()
        || unsafe { !IsWindowVisible(foreground).as_bool() || IsIconic(foreground).as_bool() }
    {
        return None;
    }
    let mut foreground_pid = 0;
    unsafe { GetWindowThreadProcessId(foreground, Some(&mut foreground_pid)) };
    cached_foreground_target(foreground_pid, foreground)
}

fn select_single<T>(mut values: Vec<T>, empty: ProcessError) -> Result<T, ProcessError> {
    match values.len() {
        0 => Err(empty),
        1 => Ok(values.pop().unwrap()),
        _ => Err(ProcessError::Ambiguous),
    }
}

fn unique_latest_index<T>(values: &[T], key: impl Fn(&T) -> Option<u64>) -> Option<usize> {
    let mut latest = None;
    for (index, value) in values.iter().enumerate() {
        let current = key(value)?;
        match latest {
            None => latest = Some((index, current, true)),
            Some((_, latest_value, _)) if current > latest_value => {
                latest = Some((index, current, true));
            }
            Some((latest_index, latest_value, _)) if current == latest_value => {
                latest = Some((latest_index, latest_value, false));
            }
            _ => {}
        }
    }
    latest.and_then(|(index, _, unique)| unique.then_some(index))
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
    fn cloned_dev_target_requires_every_original_identity_field() {
        let observed = observed_fishstrap_target();
        let (manifest, mode) = authorize_identity(None, &observed, "Roblox", true).unwrap();
        let verify = |identity: &ObservedTargetIdentity| {
            mode.verify_observed(&manifest, observed.start_time_100ns, identity)
        };
        assert!(verify(&observed).is_ok());
        let mut changed = observed.clone();
        changed.executable_path = r"D:\Other\RobloxPlayerBeta.exe".to_string();
        assert!(verify(&changed).is_err());
        let mut changed = observed.clone();
        changed.sha256 = "b".repeat(64);
        assert!(verify(&changed).is_err());
        let mut changed = observed.clone();
        changed.build_id = "version-other".to_string();
        assert!(verify(&changed).is_err());
        let mut changed = observed.clone();
        changed.start_time_100ns += 1;
        assert!(verify(&changed).is_err());
    }

    #[test]
    fn manifest_target_never_inherits_development_authorization() {
        let observed = observed_fishstrap_target();
        let (manifest, _) = authorize_identity(None, &observed, "Roblox", true).unwrap();
        assert!(
            IdentityMode::Manifest
                .verify_observed(&manifest, observed.start_time_100ns, &observed)
                .is_err()
        );
        assert!(authorize_identity(Some(&manifest), &observed, "Roblox", true).is_err());
        assert!(authorize_identity(None, &observed, "Roblox", false).is_err());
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

    #[test]
    fn account_scoped_selection_uses_the_unique_latest_process() {
        assert_eq!(
            unique_latest_index(&[10, 30, 20], |value| Some(*value)),
            Some(1)
        );
        assert_eq!(unique_latest_index(&[30, 30], |value| Some(*value)), None);
        assert_eq!(
            unique_latest_index(&[10, 30], |value| (*value < 20).then_some(*value)),
            None
        );
    }
}
