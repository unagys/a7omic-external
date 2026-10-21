use crate::auth_services::AuthControl;

#[tauri::command]
pub(crate) fn get_esp_preview_avatar(
    auth: tauri::State<'_, AuthControl>,
) -> Result<Option<crate::shared::avatar_cache::AvatarPreviewDto>, String> {

    auth.require_active()?;
    Ok(crate::shared::avatar_cache::preview())

}

#[tauri::command]
pub(crate) fn get_esp_preview_scene(
    auth: tauri::State<'_, AuthControl>,
) -> Result<Option<crate::shared::esp_preview_scene::EspPreviewSceneDto>, String> {

    auth.require_active()?;
    Ok(crate::shared::esp_preview_scene::preview())

}
