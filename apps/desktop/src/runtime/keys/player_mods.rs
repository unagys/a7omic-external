use super::*;

pub(super) fn player_mods_active(
    current: &mut AppSettings,
    keys: &mut FeatureKeys,
    notices: &mut Vec<FeatureNoticeDto>,
    state_changed: &mut bool,
) -> PlayerModsSettings {

    let walkspeed = current.player_bindings.walkspeed.clone();
    let jump_power = current.player_bindings.jump_power.clone();
    let camera_fov = current.player_bindings.camera_fov.clone();
    let noclip = current.player_bindings.noclip.clone();
    let fly = current.player_bindings.fly.clone();
    let spinbot = current.player_bindings.spinbot.clone();

    let walkspeed_active = keyed_feature_active(
        &mut current.player_mods.walkspeed_enabled,
        walkspeed.keybind,
        walkspeed.mode,
        &mut keys.blade_walkspeed,
        walkspeed.notify,
        "Blade Ball Walkspeed",
        notices,
        state_changed,
    );
    let jump_power_active = keyed_feature_active(
        &mut current.player_mods.jump_power_enabled,
        jump_power.keybind,
        jump_power.mode,
        &mut keys.blade_jump_power,
        jump_power.notify,
        "Blade Ball Jump Power",
        notices,
        state_changed,
    );
    let camera_fov_active = keyed_feature_active(
        &mut current.player_mods.camera_fov_enabled,
        camera_fov.keybind,
        camera_fov.mode,
        &mut keys.blade_camera_fov,
        camera_fov.notify,
        "Blade Ball Camera FOV",
        notices,
        state_changed,
    );
    let noclip_active = keyed_feature_active(
        &mut current.player_mods.noclip_enabled,
        noclip.keybind,
        noclip.mode,
        &mut keys.blade_noclip,
        noclip.notify,
        "Blade Ball Noclip",
        notices,
        state_changed,
    );
    let fly_active = keyed_feature_active(
        &mut current.player_mods.fly_enabled,
        fly.keybind,
        fly.mode,
        &mut keys.blade_fly,
        fly.notify,
        "Blade Ball Fly",
        notices,
        state_changed,
    );
    let spinbot_active = keyed_feature_active(
        &mut current.player_mods.spinbot_enabled,
        spinbot.keybind,
        spinbot.mode,
        &mut keys.blade_spinbot,
        spinbot.notify,
        "Blade Ball Spinbot",
        notices,
        state_changed,
    );

    let mut settings = current.player_mods.clone();

    settings.walkspeed_enabled = walkspeed_active;
    settings.jump_power_enabled = jump_power_active;
    settings.camera_fov_enabled = camera_fov_active;
    settings.noclip_enabled = noclip_active;
    settings.fly_enabled = fly_active;
    settings.spinbot_enabled = spinbot_active;

    settings

}
