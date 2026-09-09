use std::fs;
use std::io;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, IPersistFile,
};
use windows::Win32::System::Threading::{
    CreateProcessW, OpenProcess, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_SYNCHRONIZE,
    STARTUPINFOW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
};
use windows::core::Interface;
use windows::core::{PCWSTR, PWSTR};

use crate::install::{BootstrapperPointer, ExecutableVerifier, InstallStore};
use crate::trust::AuthenticodeVerifier;

const __canonical: &str = "A7omicBootstrapper.exe";
const __next: &str = "A7omicBootstrapper.next.exe";
const __swap: &str = "A7omicBootstrapper.swap.exe";
const __previous: &str = "A7omicBootstrapper.previous.exe";
const __swap_arg: &str = "--a7omic-bootstrap-swap=";

pub fn handle_swap_mode() -> Result<bool, String> {
    let args = std::env::args().collect::<Vec<_>>();
    let Some(raw_pid) = args.get(1).and_then(|arg| arg.strip_prefix(__swap_arg)) else {
        return Ok(false);
    };
    if args.len() != 2
        || raw_pid.is_empty()
        || (raw_pid.len() > 1 && raw_pid.starts_with('0'))
        || !raw_pid.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("self-update swap arguments are invalid".to_string());
    }
    let parent_pid: u32 = raw_pid
        .parse()
        .ok()
        .filter(|pid| *pid != 0)
        .ok_or_else(|| "self-update parent PID is invalid".to_string())?;
    let current = std::env::current_exe()
        .map_err(|error| format!("self-update executable path failed: {error}"))?;
    if current.file_name().and_then(|name| name.to_str()) != Some(__swap) {
        return Err("self-update helper path is invalid".to_string());
    }
    let root = current
        .parent()
        .ok_or_else(|| "self-update directory is invalid".to_string())?;
    let next = root.join(__next);
    let canonical = root.join(__canonical);
    let previous = root.join(__previous);
    let store = InstallStore::for_current_user()
        .map_err(|_| "self-update state is unavailable".to_string())?;
    if store.bootstrapper_root() != root {
        return Err("self-update root is invalid".to_string());
    }
    store
        .check_bootstrapper_path(&current, false)
        .and_then(|_| store.check_bootstrapper_path(&next, false))
        .and_then(|_| store.check_bootstrapper_path(&canonical, true))
        .and_then(|_| store.check_bootstrapper_path(&previous, true))
        .map_err(|_| "self-update paths are unsafe".to_string())?;
    let state = store
        .inspect()
        .map_err(|_| "self-update state is invalid".to_string())?;
    let pending = state
        .bootstrapper_pending()
        .cloned()
        .ok_or_else(|| "self-update pending identity is missing".to_string())?;
    let plan = crate::bootstrap_runtime::verify_bootstrapper_pointer_compiled(&pending)?;
    if let Some(current_pointer) = state.bootstrapper_current() {
        let current_plan = crate::bootstrap_runtime::verify_bootstrapper_pointer_compiled(current_pointer)?;
        store
            .verify_bootstrapper_file(
                &canonical,
                current_pointer,
                &current_plan,
                &AuthenticodeVerifier,
            )
            .map_err(|_| "current bootstrapper is invalid".to_string())?;
    } else {
        verify_initial_publisher(&canonical)?;
    }
    store
        .verify_bootstrapper_file(&next, &pending, &plan, &AuthenticodeVerifier)
        .map_err(|_| "self-update staged executable is invalid".to_string())?;
    let parent = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, parent_pid) }
        .map_err(|error| format!("self-update parent open failed: {error}"))?;
    let parent = OwnedHandle(parent);
    let wait = unsafe { WaitForSingleObject(parent.0, 30_000) };
    if wait != windows::Win32::Foundation::WAIT_OBJECT_0 {
        return Err("self-update parent did not exit cleanly".to_string());
    }
    store
        .remove_bootstrapper_file(&previous)
        .map_err(|_| "self-update previous cleanup failed".to_string())?;
    if canonical.exists() {
        store
            .copy_bootstrapper_new(&canonical, &previous)
            .map_err(|_| "self-update previous copy failed".to_string())?;
    }
    move_replace(&next, &canonical)?;
    let child = spawn_waitable(&canonical, None)?;
    if wait_for_health(&store, &pending, &child)? {
        return Ok(true);
    }
    unsafe {
        let _ = TerminateProcess(child.0, 1);
        let _ = WaitForSingleObject(child.0, 5_000);
    }
    store
        .fail_bootstrapper_swap(&pending)
        .map_err(|_| "self-update rollback state failed".to_string())?;
    store
        .check_bootstrapper_path(&previous, false)
        .map_err(|_| "self-update previous executable is invalid".to_string())?;
    move_replace(&previous, &canonical)?;
    spawn(&canonical, None)?;
    Ok(true)
}

pub fn ensure_canonical() -> Result<bool, String> {
    let current =
        std::env::current_exe().map_err(|error| format!("bootstrapper path failed: {error}"))?;
    let store = InstallStore::for_current_user()
        .map_err(|_| "bootstrapper install root is unavailable".to_string())?;
    let bootstrapper_root = store.bootstrapper_root();
    let canonical = bootstrapper_root.join(__canonical);
    store
        .check_bootstrapper_path(&canonical, true)
        .map_err(|_| "canonical bootstrapper path is unsafe".to_string())?;
    if same_path(&current, &canonical) {
        cleanup_swap(&store);
        ensure_shortcut(&canonical)?;
        return Ok(false);
    }
    if current.file_name().and_then(|name| name.to_str()) == Some(__swap) {
        return Err("self-update helper was started without its swap context".to_string());
    }
    if canonical.exists() {
        let state = store
            .inspect()
            .map_err(|_| "bootstrapper state is invalid".to_string())?;
        let pointer = state
            .bootstrapper_current()
            .ok_or_else(|| "existing canonical bootstrapper has no signed identity".to_string())?;
        let plan = crate::bootstrap_runtime::verify_bootstrapper_pointer_compiled(pointer)?;
        store
            .verify_bootstrapper_file(&canonical, pointer, &plan, &AuthenticodeVerifier)
            .map_err(|_| "existing canonical bootstrapper is invalid".to_string())?;
        spawn(&canonical, None)?;
        return Ok(true);
    }
    let temporary = bootstrapper_root.join(format!(
        ".a7omic-bootstrapper-{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    verify_initial_publisher(&current)?;
    store
        .copy_bootstrapper_new(&current, &temporary)
        .map_err(|_| "bootstrapper initial copy failed".to_string())?;
    if let Err(error) = move_new(&temporary, &canonical) {
        let _ = store.remove_bootstrapper_file(&temporary);
        return Err(error);
    }
    ensure_shortcut(&canonical)?;
    spawn(&canonical, None)?;
    Ok(true)
}

pub fn begin_swap(
    store: &InstallStore,
    pointer: &BootstrapperPointer,
    plan: &a7mc_client::release::VerifiedBootstrapperPlan,
    next: &Path,
) -> Result<(), String> {
    let root = store.bootstrapper_root();
    if next != root.join(__next) {
        return Err("self-update staged path is invalid".to_string());
    }
    store
        .check_bootstrapper_path(next, false)
        .map_err(|_| "self-update staged path is unsafe".to_string())?;
    store
        .verify_bootstrapper_file(next, pointer, plan, &AuthenticodeVerifier)
        .map_err(|_| "self-update staged executable is invalid".to_string())?;
    let swap = root.join(__swap);
    store
        .check_bootstrapper_path(&swap, true)
        .map_err(|_| "self-update helper path is unsafe".to_string())?;
    store
        .remove_bootstrapper_file(&swap)
        .map_err(|_| "self-update helper cleanup failed".to_string())?;
    store
        .copy_bootstrapper_new(next, &swap)
        .map_err(|_| "self-update helper copy failed".to_string())?;
    store
        .verify_bootstrapper_file(&swap, pointer, plan, &AuthenticodeVerifier)
        .map_err(|_| "self-update helper copy is invalid".to_string())?;
    spawn(&swap, Some(&format!("{__swap_arg}{}", std::process::id())))?;
    Ok(())
}

pub fn next_path(store: &InstallStore) -> PathBuf {
    store.bootstrapper_root().join(__next)
}

pub fn finish_healthy(store: &InstallStore) -> Result<(), String> {
    let previous = store.bootstrapper_root().join(__previous);
    store
        .check_bootstrapper_path(&previous, true)
        .map_err(|_| "self-update previous path is unsafe".to_string())?;
    store
        .remove_bootstrapper_file(&previous)
        .map_err(|_| "self-update previous cleanup failed".to_string())
}

fn move_replace(source: &Path, destination: &Path) -> Result<(), String> {
    let source = wide(source.as_os_str().to_string_lossy().as_ref());
    let destination = wide(destination.as_os_str().to_string_lossy().as_ref());
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(destination.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|error| format!("bootstrapper swap failed: {error}"))
    }
}

fn move_new(source: &Path, destination: &Path) -> Result<(), String> {
    if destination.exists() {
        return Err("bootstrapper canonical path already exists".to_string());
    }
    let source = wide(source.as_os_str().to_string_lossy().as_ref());
    let destination = wide(destination.as_os_str().to_string_lossy().as_ref());
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(destination.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|error| format!("bootstrapper install failed: {error}"))
    }
}

fn spawn(path: &Path, argument: Option<&str>) -> Result<(), String> {
    let process = spawn_waitable(path, argument)?;
    drop(process);
    Ok(())
}

fn spawn_waitable(path: &Path, argument: Option<&str>) -> Result<OwnedHandle, String> {
    let application = wide(path.as_os_str().to_string_lossy().as_ref());
    let mut command = wide(&match argument {
        Some(argument) => format!("\"{}\" {argument}", path.display()),
        None => format!("\"{}\"", path.display()),
    });
    let current = wide(
        path.parent()
            .ok_or_else(|| "bootstrapper working directory is invalid".to_string())?
            .as_os_str()
            .to_string_lossy()
            .as_ref(),
    );
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR(application.as_ptr()),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(0),
            None,
            PCWSTR(current.as_ptr()),
            &startup,
            &mut process,
        )
        .map_err(|error| format!("bootstrapper restart failed: {error}"))?;
        let _ = CloseHandle(process.hThread);
    }
    Ok(OwnedHandle(process.hProcess))
}

fn wait_for_health(
    store: &InstallStore,
    pending: &BootstrapperPointer,
    child: &OwnedHandle,
) -> Result<bool, String> {
    for _ in 0..120 {
        let wait = unsafe { WaitForSingleObject(child.0, 250) };
        let state = store
            .inspect()
            .map_err(|_| "self-update health state is invalid".to_string())?;
        if state.bootstrapper_pending().is_none()
            && state.bootstrapper_current().is_some_and(|current| {
                current.deployment_id() == pending.deployment_id()
                    && current.deployment_sequence() == pending.deployment_sequence()
                    && current.release_id() == pending.release_id()
                    && current.build_id() == pending.build_id()
            })
        {
            return Ok(true);
        }
        match wait {
            WAIT_OBJECT_0 => return Ok(false),
            WAIT_TIMEOUT => {}
            _ => return Err("self-update child wait failed".to_string()),
        }
    }
    Ok(false)
}

fn cleanup_swap(store: &InstallStore) {
    let swap = store.bootstrapper_root().join(__swap);
    for _ in 0..20 {
        if store.remove_bootstrapper_file(&swap).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn ensure_shortcut(canonical: &Path) -> Result<(), String> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }
        .map_err(|error| format!("shortcut COM initialization failed: {error}"))?;
    let _com = ComGuard;
    let programs = unsafe { SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None) }
        .map_err(|error| format!("Start Menu path failed: {error}"))?;
    let programs_path = unsafe { programs.to_string() }
        .map(PathBuf::from)
        .map_err(|error| format!("Start Menu path is invalid: {error}"));
    unsafe {
        CoTaskMemFree(Some(programs.0.cast()));
    }
    let programs_path = programs_path?;
    let shortcut_path = programs_path.join("A7omic.lnk");
    match fs::symlink_metadata(&shortcut_path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err("Start Menu shortcut path is unsafe".to_string());
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Start Menu shortcut metadata failed: {error}")),
    }
    let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
        .map_err(|error| format!("shortcut creation failed: {error}"))?;
    let target = wide(canonical.as_os_str().to_string_lossy().as_ref());
    let working = wide(
        canonical
            .parent()
            .ok_or_else(|| "canonical bootstrapper directory is invalid".to_string())?
            .as_os_str()
            .to_string_lossy()
            .as_ref(),
    );
    let description = wide("Launch A7OMIC");
    unsafe {
        link.SetPath(PCWSTR(target.as_ptr()))
            .and_then(|_| link.SetWorkingDirectory(PCWSTR(working.as_ptr())))
            .and_then(|_| link.SetDescription(PCWSTR(description.as_ptr())))
    }
    .map_err(|error| format!("shortcut configuration failed: {error}"))?;
    let persist: IPersistFile = link
        .cast()
        .map_err(|error| format!("shortcut persistence failed: {error}"))?;
    let shortcut = wide(shortcut_path.as_os_str().to_string_lossy().as_ref());
    unsafe { persist.Save(PCWSTR(shortcut.as_ptr()), true) }
        .map_err(|error| format!("shortcut save failed: {error}"))
}

fn same_path(left: &Path, right: &Path) -> bool {
    left.as_os_str()
        .to_string_lossy()
        .eq_ignore_ascii_case(&right.as_os_str().to_string_lossy())
}

fn verify_initial_publisher(path: &Path) -> Result<(), String> {
    match option_env!("A7MC_BOOTSTRAPPER_PUBLISHER_POLICY") {
        Some("free") if option_env!("A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64").is_none() => Ok(()),
        Some("trusted_publisher") => {
            let raw = option_env!("A7MC_BOOTSTRAPPER_SIGNER_SPKI_SHA256_B64")
                .ok_or_else(|| "bootstrapper signer is not configured".to_string())?;
            let decoded =
                base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, raw)
                    .map_err(|_| "bootstrapper signer is invalid".to_string())?;
            if base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, &decoded)
                != raw
            {
                return Err("bootstrapper signer is not canonical".to_string());
            }
            let signer: [u8; 32] = decoded
                .try_into()
                .map_err(|_| "bootstrapper signer length is invalid".to_string())?;
            AuthenticodeVerifier
                .verify(path, &signer)
                .map_err(|_| "initial bootstrapper signature is invalid".to_string())
        }
        _ => Err("bootstrapper publisher policy is not configured".to_string()),
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
