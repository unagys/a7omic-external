use super::*;

pub(super) fn observer_start(
    state: &SharedState,
    auth: &AuthControl,
    session: &EngineSession,
    profile: GameProfile,
    request: GameObserverStartDto,
) -> Result<crate::games::game_observer::GameObserverStart, String> {

    let current = state.snapshot();
    let process = &session.process_session.process;
    let target_matches = current.connection == ConnectionStatus::Attached
        && current.target_identity_verified
        && current.target_pid == Some(process.pid)
        && current.target_version.as_deref() == Some(process.version.as_str())
        && current
            .target_path
            .as_deref()
            .is_some_and(|path| path.eq_ignore_ascii_case(&process.executable_path))
        && current.selected_game == Some(profile)
        && process.is_alive();
    if !target_matches {
        return Err("game observer target provenance is unavailable".to_string());
    }
    let (universe_id, place_id) = session.game_identity();
    if current.target_universe_id != universe_id || current.target_place_id != place_id {
        return Err("game observer target provenance is stale".to_string());
    }
    let target_path = std::path::Path::new(&process.executable_path);
    let target_executable = target_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "game observer target executable is unavailable".to_string())?
        .to_string();
    let target_sha256 = process.identity_sha256().to_string();
    if !process.is_alive() {
        return Err("game observer target changed during provenance capture".to_string());
    }
    let auth = auth.snapshot();
    if auth.status != crate::auth::AuthStatus::Active {
        return Err("authentication is required".to_string());
    }
    let auth_build_id = auth
        .build_id
        .ok_or_else(|| "game observer authentication provenance is unavailable".to_string())?;
    let auth_generation = auth
        .generation
        .ok_or_else(|| "game observer authentication provenance is unavailable".to_string())?;
    let workspace_root = std::env::current_dir()
        .map_err(|_| "game observer workspace is unavailable".to_string())?;
    Ok(crate::games::game_observer::GameObserverStart {
        request,
        workspace_root,
        target_path: target_path.to_path_buf(),
        provenance: crate::games::game_observer::GameObserverProvenance {
            captured_at_unix_ms: crate::shared::time::unix_ms(),
            target_pid: process.pid,
            target_version: process.version.clone(),
            target_executable,
            target_sha256,
            target_identity_verified: true,
            universe_id,
            place_id,
            auth_active: true,
            auth_build_id,
            auth_generation,
        },
    })

}
