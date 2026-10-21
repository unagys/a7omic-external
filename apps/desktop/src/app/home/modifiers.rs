use crate::auth_services::AuthControl;
use crate::settings::{
    AppSettings, BoundFeaturePatch, PlayerModsPatch, PlayerModsSettings, UniversalModifierPatch,
    UniversalPlayerModsPatch,
};
use crate::state::{GameProfile, SharedState};

#[tauri::command]
pub(crate) fn update_v2_home_mods(
    auth: tauri::State<'_, AuthControl>,
    state: tauri::State<'_, SharedState>,
    patch: PlayerModsPatch,
) -> Result<PlayerModsSettings, String> {

    auth.require_active()?;

    let (player_mods, revision) = state.edit_settings(|settings, profile, _| {

        match profile {

            Some(GameProfile::Universal) => settings.universal.player_mods.apply(to_universal_mods_patch(patch))?,
            Some(GameProfile::ViolenceDistrict) => {
                settings.violence_district.player_mods.apply(to_universal_mods_patch(patch))?
            }
            Some(GameProfile::BladeBall | GameProfile::Hypershoot) | None => {
                settings.player_mods.apply(patch)?
            }

        }
        Ok(get_home_player_mods(settings, profile))

    })?;

    state.wait_settings_saved(revision)?;
    Ok(player_mods)

}

pub(super) fn get_home_player_mods(settings: &AppSettings, profile: Option<GameProfile>) -> PlayerModsSettings {

    match profile {

        Some(GameProfile::Universal) => settings.universal.player_mods.as_player_mods(),
        Some(GameProfile::ViolenceDistrict) => {
            settings.violence_district.player_mods.as_player_mods()
        }
        Some(GameProfile::BladeBall | GameProfile::Hypershoot) | None => {
            settings.player_mods.clone()
        }

    }

}

pub(super) fn to_universal_mods_patch(patch: PlayerModsPatch) -> UniversalPlayerModsPatch {

    let PlayerModsPatch {
        walkspeed_enabled,
        walkspeed,
        jump_power_enabled,
        jump_power,

        camera_fov_enabled,
        camera_fov_degrees,

        noclip_enabled,
        fly_enabled,
        fly_speed,

        spinbot_enabled,
        spinbot_speed,
    } = patch;

    UniversalPlayerModsPatch {
        walkspeed: modifier_patch(walkspeed_enabled, walkspeed),
        jump_power: modifier_patch(jump_power_enabled, jump_power),

        camera_fov: modifier_patch(camera_fov_enabled, camera_fov_degrees),

        noclip: binding_patch(noclip_enabled),
        fly: modifier_patch(fly_enabled, fly_speed),

        spinbot: modifier_patch(spinbot_enabled, spinbot_speed),
    }

}

fn modifier_patch(enabled: Option<bool>, value: Option<f32>) -> Option<UniversalModifierPatch> {

    if enabled.is_none() && value.is_none() {
        return None;
    }

    Some(UniversalModifierPatch { binding: binding_patch(enabled), value })

}

fn binding_patch(enabled: Option<bool>) -> Option<BoundFeaturePatch> {

    enabled.map(|enabled| BoundFeaturePatch { enabled: Some(enabled), ..Default::default() })

}
