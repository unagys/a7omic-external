use super::*;

pub(crate) fn find_block_gradient(process: &dyn ProcessIo, local_player: usize) -> Option<usize> {
    let hotbar = find_hotbar(process, local_player)?;
    let block = hotbar.find_child("Block").ok().flatten()?;
    block
        .find_class("UIGradient")
        .ok()
        .flatten()
        .map(|gradient| gradient.address)
}

pub(crate) fn find_active_ability_image(
    process: &dyn ProcessIo,
    local_player: usize,
) -> Option<String> {
    let hotbar = find_hotbar(process, local_player)?;
    let ability = hotbar.find_child("Ability").ok().flatten()?;
    let visible = read_value::<u8>(process, ability.address + offsets::gui_object::VISIBLE).ok()?;
    if visible == 0 {
        return None;
    }
    let vector = ability.find_child("Vector").ok().flatten()?;
    read_string(process, vector.address + offsets::gui_object::IMAGE).ok()
}

pub(crate) fn find_hotbar(process: &dyn ProcessIo, local_player: usize) -> Option<Instance<'_>> {
    let player = Instance::new(process, local_player);
    let player_gui = player.find_child("PlayerGui").ok().flatten()?;
    player_gui.find_child("Hotbar").ok().flatten()
}

pub(crate) fn external2_cooldown_active(component: f32) -> bool {
    component.is_finite() && component < __EXTERNAL2_COOLDOWN_THRESHOLD
}

pub(crate) fn hold_source_curve(dot_protection: bool, curved: bool, source_ready: bool) -> bool {
    dot_protection && curved && !source_ready
}

pub(crate) fn hold_external2_curve(rejected: bool, source_distance_ready: bool) -> bool {
    rejected && source_distance_ready
}

pub(crate) fn external2_q_rescue_allowed(image: Option<&str>) -> bool {
    image.is_some_and(|image| !image.is_empty() && image != __EXTERNAL2_BOUNTY_IMAGE)
}
