use crate::auth_services::{AuthControl, AuthService, AuthStateDto};
use crate::runtime::RuntimeControl;
use crate::state::SharedState;

#[tauri::command]
pub(crate) fn get_auth_state(auth: tauri::State<'_, AuthControl>) -> AuthStateDto {

    auth.snapshot()

}

#[tauri::command]
pub(crate) async fn get_profile_state(
    auth: tauri::State<'_, AuthControl>,
    service: tauri::State<'_, AuthService>,
    state: tauri::State<'_, SharedState>,
) -> Result<super::super::profile::ProfileStateDto, String> {

    let permit = auth.permit().ok_or_else(|| "authentication is required".to_string())?;

    let hidden = state.read(|current| {

        let security = &current.settings.application.security;
        security.streamer_mode || security.hide_account_details

    });

    let license_key = if hidden {
        None
    } else {

        let service = service.inner().clone();
        tauri::async_runtime::spawn_blocking(move || service.profile_license())
            .await
            .map_err(|_| "Profile worker failed.".to_string())?

    };

    let profile = auth.profile_for_epoch(permit.epoch())?;
    let session_since_s = auth.session_since_s();
    let security = state.read(|current| current.settings.application.security.clone());

    if !permit.is_valid() {
        return Err("authentication is required".to_string());
    }

    Ok(super::super::profile::profile_state(session_since_s, license_key, profile.as_ref(), &security))

}

#[tauri::command]
pub(crate) fn sign_out(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    service: tauri::State<'_, AuthService>,
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<AuthStateDto, String> {

    let snapshot = service.sign_out(&app);
    let _ = runtime.eject_game();

    let snapshot = snapshot?;
    debug_assert_eq!(snapshot, auth.snapshot());
    Ok(snapshot)

}

#[tauri::command]
pub(crate) fn clear_saved_login(auth: tauri::State<'_, AuthControl>) -> Result<(), String> {

    auth.require_active()?;
    crate::saved_license::clear()

}

#[tauri::command]
pub(crate) fn clear_private_data(auth: tauri::State<'_, AuthControl>) -> Result<(), String> {

    auth.require_active()?;
    crate::saved_license::clear()?;

    let root = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())?
        .join("Fatomic")
        .join("diagnostics");

    if root.is_dir() {
        for entry in std::fs::read_dir(&root).map_err(|error| error.to_string())? {

            let path = entry.map_err(|error| error.to_string())?.path();
            if path.is_file() {
                std::fs::remove_file(path).map_err(|error| error.to_string())?;
            }

        }
    }

    Ok(())

}

#[tauri::command]
pub(crate) async fn restore_saved_login(
    app: tauri::AppHandle,
    service: tauri::State<'_, AuthService>,
) -> Result<AuthStateDto, String> {

    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.restore(&app))
        .await
        .map_err(|_| "Authentication worker failed.".to_string())?

}

#[tauri::command]
pub(crate) async fn login_with_license(
    app: tauri::AppHandle,
    service: tauri::State<'_, AuthService>,
    license: String,
) -> Result<AuthStateDto, String> {

    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.login(&app, license))
        .await
        .map_err(|_| "Authentication worker failed.".to_string())?

}
