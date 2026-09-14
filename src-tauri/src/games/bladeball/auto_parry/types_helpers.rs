use super::*;

impl CooldownCache {
    pub(crate) fn read(
        &mut self,
        process: &dyn ProcessIo,
        local_player: usize,
        now: Instant,
    ) -> (CooldownState, bool) {
        let stale = self.resolved_at.is_none_or(|resolved| {
            now.checked_duration_since(resolved)
                .is_some_and(|elapsed| elapsed >= __COOLDOWN_CACHE_VALIDATION)
        });
        if self.local_player != local_player || self.gradient.is_none() || stale {
            self.local_player = local_player;
            self.gradient = find_block_gradient(process, local_player);
            self.rescue_allowed = external2_q_rescue_allowed(
                find_active_ability_image(process, local_player).as_deref(),
            );
            self.resolved_at = Some(now);
        }
        let Some(gradient) = self.gradient else {
            return (CooldownState::Unknown, self.rescue_allowed);
        };
        let component = read_value::<f32>(
            process,
            gradient + offsets::ui_gradient::OFFSET + size_of::<f32>(),
        )
        .ok()
        .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value));
        let Some(component) = component else {
            self.gradient = None;
            return (CooldownState::Unknown, self.rescue_allowed);
        };
        let state = if external2_cooldown_active(component) {
            CooldownState::Active
        } else {
            CooldownState::Inactive
        };
        (state, self.rescue_allowed)
    }
}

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

pub(crate) fn external2_parry_ready(
    local_target: bool,
    source_ready: bool,
    hard_ready: bool,
    inbound_ready: bool,
    contact_ready: bool,
    conservative_tti: Option<f32>,
    preferred_lead: f32,
) -> bool {
    let source_timing_ready = conservative_tti.is_none_or(|time| {
        time.is_finite() && preferred_lead.is_finite() && time <= preferred_lead.max(0.0)
    });
    local_target
        && (contact_ready
            || (inbound_ready && (hard_ready || (source_ready && source_timing_ready))))
}

pub(crate) fn hold_external2_curve(
    rejected: bool,
    source_distance_ready: bool,
    hard_ready: bool,
) -> bool {
    rejected && source_distance_ready && !hard_ready
}

pub(crate) fn external2_q_rescue_allowed(image: Option<&str>) -> bool {
    const __VERIFIED_DEFLECT_IMAGES: &[&str] = &[];

    image.is_some_and(|image| {
        image != __EXTERNAL2_BOUNTY_IMAGE && __VERIFIED_DEFLECT_IMAGES.contains(&image.trim())
    })
}
