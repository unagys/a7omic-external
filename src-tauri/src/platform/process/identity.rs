use std::env;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{FILETIME, HANDLE, HWND, STILL_ACTIVE};
use windows::Win32::System::Threading::{GetExitCodeProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, GetWindowThreadProcessId, IsWindow};

use super::__target_exe;
use super::discovery::process_path;

const __manifest_env: &str = "A7OMIC_TARGET_MANIFEST";
const __manifest_file: &str = "target_identity.json";

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TargetIdentityManifest {
    pub executable_path: String,
    pub sha256: String,
    pub build_id: String,
    pub window_title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ObservedTargetIdentity {
    pub executable_path: String,
    pub sha256: String,
    pub build_id: String,
    pub start_time_100ns: u64,
}

pub(super) fn load_target_manifest() -> Result<Option<TargetIdentityManifest>, String> {
    let (path, required) = manifest_path()?;
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !required => return Ok(None),
        Err(error) => {
            return Err(format!(
                "target identity manifest {}: {error}",
                path.display()
            ));
        }
    };
    let manifest = serde_json::from_slice::<TargetIdentityManifest>(&bytes)
        .map_err(|error| format!("target identity manifest is invalid: {error}"))?;
    validate_manifest(&manifest)?;
    Ok(Some(manifest))
}

pub(super) fn observe_process(handle: HANDLE) -> Result<ObservedTargetIdentity, String> {
    let executable_path =
        process_path(handle).ok_or_else(|| "target image path is unavailable".to_string())?;
    let sha256 = file_sha256(Path::new(&executable_path))?;
    let build_id = build_id(&executable_path)
        .ok_or_else(|| "target build identity is unavailable".to_string())?;
    let start_time_100ns = process_start_time(handle)?;
    Ok(ObservedTargetIdentity {
        executable_path,
        sha256,
        build_id,
        start_time_100ns,
    })
}

pub(super) fn verify_process(
    manifest: &TargetIdentityManifest,
    observed: &ObservedTargetIdentity,
) -> Result<(), String> {
    verify_observed_identity(
        manifest,
        &observed.executable_path,
        &observed.sha256,
        &observed.build_id,
    )
}

pub(super) fn verify_observed_identity(
    manifest: &TargetIdentityManifest,
    executable_path: &str,
    sha256: &str,
    build_id: &str,
) -> Result<(), String> {
    let path = normalize_path(executable_path);
    if is_rejected_roblox_location(&path) {
        return Err("third-party Roblox location is never an authorized lab target".to_string());
    }
    if !path.eq_ignore_ascii_case(&normalize_path(&manifest.executable_path)) {
        return Err("target canonical image path does not match the manifest".to_string());
    }
    if !sha256.eq_ignore_ascii_case(&manifest.sha256) {
        return Err("target SHA-256 does not match the manifest".to_string());
    }
    if build_id != manifest.build_id {
        return Err("target build identity does not match the manifest".to_string());
    }
    Ok(())
}

pub(super) fn process_identity_current(
    handle: HANDLE,
    pid: u32,
    hwnd: HWND,
    manifest: &TargetIdentityManifest,
    start_time_100ns: u64,
) -> bool {
    let mut exit_code = 0;
    if unsafe { GetExitCodeProcess(handle, &mut exit_code) }.is_err()
        || exit_code != STILL_ACTIVE.0 as u32
    {
        return false;
    }
    let mut window_pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut window_pid)) };
    if window_pid != pid
        || !unsafe { IsWindow(Some(hwnd)).as_bool() }
        || window_title(hwnd).as_deref() != Some(manifest.window_title.as_str())
    {
        return false;
    }
    let Some(path) = process_path(handle) else {
        return false;
    };
    normalize_path(&path).eq_ignore_ascii_case(&normalize_path(&manifest.executable_path))
        && build_id(&path).as_deref() == Some(manifest.build_id.as_str())
        && process_start_time(handle).ok() == Some(start_time_100ns)
}

fn manifest_path() -> Result<(PathBuf, bool), String> {
    if let Some(path) = env::var_os(__manifest_env) {
        if path.is_empty() {
            return Err(format!("{__manifest_env} is empty"));
        }
        return Ok((PathBuf::from(path), true));
    }
    let local = env::var_os("LOCALAPPDATA")
        .ok_or_else(|| "LOCALAPPDATA is unavailable for target identity manifest".to_string())?;
    Ok((
        PathBuf::from(local).join("A7OMIC").join(__manifest_file),
        false,
    ))
}

fn validate_manifest(manifest: &TargetIdentityManifest) -> Result<(), String> {
    let path = Path::new(&manifest.executable_path);
    if !path.is_absolute()
        || path
            .file_name()
            .is_none_or(|name| !name.to_string_lossy().eq_ignore_ascii_case(__target_exe))
    {
        return Err(format!(
            "target executable_path must be an absolute {__target_exe} path"
        ));
    }
    if is_rejected_roblox_location(&normalize_path(&manifest.executable_path)) {
        return Err("third-party Roblox location cannot be authorized".to_string());
    }
    if manifest.sha256.len() != 64 || !manifest.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("target sha256 must contain exactly 64 hexadecimal characters".to_string());
    }
    if manifest.build_id.trim().is_empty() || manifest.window_title.trim().is_empty() {
        return Err("target build_id and window_title are required".to_string());
    }
    Ok(())
}

fn process_start_time(handle: HANDLE) -> Result<u64, String> {
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) }
        .map_err(|error| format!("target process start time is unavailable: {error}"))?;
    Ok((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

fn file_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|error| format!("target image {} cannot be hashed: {error}", path.display()))?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("target image hash failed: {error}"))?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn build_id(path: &str) -> Option<String> {
    Path::new(path)
        .parent()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
}

fn window_title(hwnd: HWND) -> Option<String> {
    let mut title = [0u16; 256];
    let length = unsafe { GetWindowTextW(hwnd, &mut title) };
    (length > 0).then(|| String::from_utf16_lossy(&title[..length as usize]))
}

fn normalize_path(path: &str) -> String {
    path.trim_start_matches(r"\\?\").replace('/', "\\")
}

fn is_rejected_roblox_location(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains(r"\fishstrap\") || lower.contains(r"\roblox\versions\")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> TargetIdentityManifest {
        TargetIdentityManifest {
            executable_path: r"D:\lab\target\RobloxPlayerBeta.exe".to_string(),
            sha256: "a".repeat(64),
            build_id: "target".to_string(),
            window_title: "Roblox".to_string(),
        }
    }

    #[test]
    fn exact_manifest_identity_is_accepted_case_insensitively() {
        assert!(
            verify_observed_identity(
                &manifest(),
                r"d:\LAB\target\RobloxPlayerBeta.exe",
                &"A".repeat(64),
                "target",
            )
            .is_ok()
        );
    }

    #[test]
    fn fishstrap_and_official_version_locations_are_always_rejected() {
        let result = verify_observed_identity(
            &manifest(),
            r"C:\Users\tester\AppData\Local\Fishstrap\Versions\version-x\RobloxPlayerBeta.exe",
            &"a".repeat(64),
            "target",
        );

        assert!(result.unwrap_err().contains("third-party Roblox location"));
    }

    #[test]
    fn same_executable_name_with_another_hash_is_rejected() {
        let result = verify_observed_identity(
            &manifest(),
            r"D:\lab\target\RobloxPlayerBeta.exe",
            &"b".repeat(64),
            "target",
        );

        assert!(result.unwrap_err().contains("SHA-256"));
    }

    #[test]
    fn official_versions_location_is_rejected_too() {
        let result = verify_observed_identity(
            &manifest(),
            r"C:\Users\tester\AppData\Local\Roblox\Versions\version-x\RobloxPlayerBeta.exe",
            &"a".repeat(64),
            "target",
        );

        assert!(result.unwrap_err().contains("third-party Roblox location"));
    }
}
