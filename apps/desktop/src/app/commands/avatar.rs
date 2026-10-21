use crate::auth_services::AuthControl;
use crate::games::universal::avatar::{
    AssetBinding, AssetProxyState, AvatarControl, AvatarEdit, AvatarNativeState, AvatarSource, AvatarState,
    AvatarSessionInput, AvatarSessionState,
};
use crate::runtime::RuntimeControl;

#[tauri::command]
pub(crate) fn start_avatar_session(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    input: AvatarSessionInput,
) -> Result<AvatarSessionState, String> {

    auth.require_active()?;
    let owner = auth.inner().clone();
    avatar.start_session(input, std::sync::Arc::new(move || owner.require_active()))

}

#[tauri::command]
pub(crate) fn get_avatar_session_state(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
) -> Result<Option<AvatarSessionState>, String> {

    auth.require_active()?;
    avatar.session_state()

}

#[tauri::command]
pub(crate) fn stop_avatar_session(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    expected_revision: String,
) -> Result<AvatarSessionState, String> {

    auth.require_active()?;
    avatar.stop_session(&expected_revision)

}

#[tauri::command]
pub(crate) fn set_avatar_session_appearance(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    expected_revision: String,
    target: bool,
) -> Result<AvatarSessionState, String> {

    auth.require_active()?;
    avatar.set_session_appearance(&expected_revision, target)

}

#[tauri::command]
pub(crate) async fn start_avatar_asset_proxy(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    target_generation: String,
    directory: std::path::PathBuf,
    user_id: u64,
    bindings: Vec<AssetBinding>,
) -> Result<AssetProxyState, String> {

    auth.require_active()?;
    let target = runtime.avatar_target(target_generation).await?;
    auth.require_active()?;
    avatar.start_asset_proxy(target, directory, user_id, bindings).await

}

#[tauri::command]
pub(crate) fn get_avatar_asset_proxy_state(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
) -> Result<Option<AssetProxyState>, String> {

    auth.require_active()?;
    avatar.asset_proxy_state()

}

#[tauri::command]
pub(crate) async fn stop_avatar_asset_proxy(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    expected_revision: String,
) -> Result<(), String> {

    auth.require_active()?;
    avatar.stop_asset_proxy(&expected_revision).await

}

#[tauri::command]
pub(crate) fn get_avatar_native_state(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
) -> Result<AvatarNativeState, String> {

    auth.require_active()?;
    avatar.native_state()

}

#[tauri::command]
pub(crate) async fn apply_avatar_cache(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    target_generation: String,
    directory: std::path::PathBuf,
    user_id: u64,
) -> Result<AvatarNativeState, String> {

    auth.require_active()?;
    let target = runtime.avatar_target(target_generation).await?;
    auth.require_active()?;
    avatar.apply_cache(target, directory, user_id)

}

#[tauri::command]
pub(crate) fn restore_avatar(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    expected_revision: String,
) -> Result<AvatarNativeState, String> {

    auth.require_active()?;
    avatar.restore(&expected_revision)

}

#[tauri::command]
pub(crate) fn get_avatar_state(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
) -> Result<AvatarState, String> {

    auth.require_active()?;
    avatar.state()

}

#[tauri::command]
pub(crate) async fn load_avatar(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    source: AvatarSource,
) -> Result<AvatarState, String> {

    auth.require_active()?;
    let state = avatar.load(source).await?;
    auth.require_active()?;
    Ok(state)

}

#[tauri::command]
pub(crate) async fn edit_avatar(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    expected_revision: String,
    edit: AvatarEdit,
) -> Result<AvatarState, String> {

    auth.require_active()?;
    let state = avatar.edit(expected_revision, edit).await?;
    auth.require_active()?;
    Ok(state)

}

#[tauri::command]
pub(crate) fn cancel_avatar_load(
    auth: tauri::State<'_, AuthControl>,
    avatar: tauri::State<'_, AvatarControl>,
    expected_revision: String,
) -> Result<AvatarState, String> {

    auth.require_active()?;
    avatar.cancel(&expected_revision)

}
