use crate::settings::{PlayerModsSettings, ViolenceDistrictSettings};

pub(crate) fn settings(value: &ViolenceDistrictSettings) -> PlayerModsSettings {

    let value = &value.player_mods;

    PlayerModsSettings {
        walkspeed_enabled: value.walkspeed.binding.enabled,
        walkspeed: value.walkspeed.value,
        jump_power_enabled: value.jump_power.binding.enabled,
        jump_power: value.jump_power.value,
        camera_fov_enabled: value.camera_fov.binding.enabled,
        camera_fov_degrees: value.camera_fov.value,
        noclip_enabled: value.noclip.enabled,
        fly_enabled: value.fly.binding.enabled,
        fly_speed: value.fly.value,
        spinbot_enabled: value.spinbot.binding.enabled,
        spinbot_speed: value.spinbot.value,
    }

}
