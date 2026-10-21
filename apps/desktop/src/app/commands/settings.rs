use tauri::Emitter;

use crate::auth_services::AuthControl;
use crate::settings::{AppSettings, SettingsPatch};
use crate::state::{AppStateDto, SharedState};

#[tauri::command]
pub(crate) fn update_settings(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    patch: SettingsPatch,
) -> Result<AppStateDto, String> {

    auth.require_active()?;

    let ((streamproof_changed, stealth_changed), revision) = state.edit_settings(|settings, _, _| {

        let streamproof = settings.application.security.stream_proof;
        let stealth = settings.application.security.stealth_mode;
        settings.apply(patch)?;
        Ok((
            streamproof != settings.application.security.stream_proof,
            stealth != settings.application.security.stealth_mode,
        ))

    })?;

    let saved = state.wait_settings_saved(revision);

    if streamproof_changed {
        crate::apply_streamproof(&app, &state);
    }
    if stealth_changed {
        crate::apply_stealth(&state);
    }

    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot).map_err(|error| error.to_string())?;
    saved?;
    Ok(snapshot)

}

#[tauri::command]
pub(crate) fn reset_settings(
    app: tauri::AppHandle,
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
) -> Result<AppStateDto, String> {

    auth.require_active()?;

    let (_, revision) = state.edit_settings(|settings, _, _| {

        *settings = AppSettings::default();
        Ok(())

    })?;

    let saved = state.wait_settings_saved(revision);
    crate::apply_streamproof(&app, &state);
    crate::apply_stealth(&state);

    let snapshot = state.snapshot();
    app.emit("app://state", &snapshot).map_err(|error| error.to_string())?;
    saved?;
    Ok(snapshot)

}
