use super::*;

pub(in crate::runtime) fn avatar_target(
    app: &AppHandle,
    state: &SharedState,
    auth: &AuthControl,
    session: Option<&EngineSession>,
    generation: String,
) -> Result<crate::games::universal::avatar::AvatarTarget, String> {

    auth.require_active()?;
    if state.is_cancelled()
        || !state.read(|current| {
            !generation.is_empty()
                && current.target_generation.as_deref() == Some(generation.as_str())
                && current.connection == ConnectionStatus::Attached
                && current.target_identity_verified
                && current.profile_status == ProfileStatus::Active
                && current.selected_game.is_some()
                && !current.panic_stopped
        })
    {
        return Err("Avatar apply requires the current attached active profile".into());
    }
    let active = session.ok_or("Game is not attached")?;
    require_session_target(app, state, active)?;
    if active.target_generation() != generation
        || active.addresses.data_model == 0
        || active.addresses.workspace == 0
        || active.addresses.local_player == 0
    {
        return Err("Avatar target roots are unavailable; reattach Roblox".into());
    }
    let process = active.process.try_clone(true).map_err(|error| error.to_string())?;
    Ok(crate::games::universal::avatar::AvatarTarget::live(
        process,
        active.addresses.clone(),
        auth.clone(),
        app.state::<AuthService>().inner().clone(),
        state.clone(),
        generation,
    ))

}

pub(in crate::runtime) fn luavm_target(
    app: &AppHandle,
    state: &SharedState,
    auth: &AuthControl,
    session: Option<&EngineSession>,
    generation: String,
) -> Result<crate::services::external_luavm::ExternalLuaVmTarget, String> {

    auth.require_active()?;
    if state.is_cancelled()
        || !state.read(|current| {
            !generation.is_empty()
                && current.target_generation.as_deref() == Some(generation.as_str())
                && current.connection == ConnectionStatus::Attached
                && current.target_identity_verified
                && current.profile_status == ProfileStatus::Active
                && current.selected_game.is_some()
                && !current.panic_stopped
        })
    {
        return Err("external LuaVM requires the current attached active profile".to_string());
    }
    let active = session.ok_or("game is not attached")?;
    require_session_target(app, state, active)?;
    if active.target_generation() != generation || active.addresses.data_model == 0 || active.addresses.workspace == 0 {
        return Err("external LuaVM target roots are unavailable; reattach Roblox".to_string());
    }

    let process = active.process.try_clone(true).map_err(|error| error.to_string())?;
    Ok(crate::services::external_luavm::ExternalLuaVmTarget::live(
        process,
        active.addresses.clone(),
        auth.clone(),
        app.state::<AuthService>().inner().clone(),
        state.clone(),
        app.clone(),
        generation,
    ))

}

pub(in crate::runtime) fn require_session_target(
    app: &AppHandle,
    state: &SharedState,
    session: &EngineSession,
) -> Result<(), String> {

    state.read(|current| {

        require_target(current.target_generation.as_deref(), session.target_generation())

    })?;

    if let Err(error) = session.require_current_target() {

        let changed = state.update(|current| {
            if current.target_generation.as_deref() == Some(session.target_generation()) {
                publish_game_identity(current, None)
            } else {
                false
            }
        });
        if changed {
            emit(app, state);
        }

        return Err(error);

    }

    Ok(())

}

pub(in crate::runtime) fn require_target(published: Option<&str>, expected: &str) -> Result<(), String> {

    if expected.is_empty() || published != Some(expected) {
        return Err("player list belongs to an old Roblox session".to_string());
    }

    Ok(())

}

pub(in crate::runtime) fn restore_universal_input(app: &AppHandle, state: &SharedState, active: &mut EngineSession) {

    if let Err(error) = active.clear_universal_input() {

        state.update(|current| {

            current.profile_status = ProfileStatus::Error;
            current.profile_error = Some(error);

        });

        let _ = app.emit("app://universal-state", &active.universal.state);
        emit(app, state);

    }

}

#[cfg(test)]
#[path = "../../../tests/unit/runtime/requests/home_target.rs"]
mod home_target_tests;
