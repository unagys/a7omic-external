use super::*;

impl CooldownCache {
    pub(crate) fn read(
        &mut self,
        process: &dyn ProcessIo,
        local_player: usize,
        now: Instant,
    ) -> (CooldownState, bool) {
        self.component = None;
        self.ability_component = None;
        let stale = self.resolved_at.is_none_or(|resolved| {
            now.checked_duration_since(resolved)
                .is_some_and(|elapsed| elapsed >= __COOLDOWN_CACHE_VALIDATION)
        });
        if self.local_player != local_player || self.gradient.is_none() || stale {
            self.local_player = local_player;
            self.gradient = find_block_gradient(process, local_player);
            self.ability_gradient = find_ability_gradient(process, local_player);
            self.ability_key_label = find_ability_key_label(process, local_player);
            self.ability_name = crate::games::bladeball::ability_esp::read_equipped_ability(
                Instance::new(process, local_player),
            );
            self.rescue_supported = external2_q_rescue_supported(
                find_active_ability_image(process, local_player).as_deref(),
            );
            self.resolved_at = Some(now);
        }
        self.ability_component = self
            .ability_gradient
            .and_then(|gradient| read_gradient_component(process, gradient));
        if self.ability_gradient.is_some() && self.ability_component.is_none() {
            self.ability_gradient = None;
        }
        self.rescue_key = self.ability_key_label.and_then(|label| {
            read_string(process, label + offsets::gui_object::TEXT)
                .ok()
                .and_then(|value| parse_ability_key(&value))
        });
        if self.ability_key_label.is_some() && self.rescue_key.is_none() {
            self.ability_key_label = None;
        }
        self.rescue_allowed = self.rescue_key.is_some()
            && external2_q_rescue_allowed(self.rescue_supported, self.ability_component);
        let Some(gradient) = self.gradient else {
            return (CooldownState::Unknown, false);
        };
        let component = read_gradient_component(process, gradient);
        let Some(component) = component else {
            self.gradient = None;
            return (CooldownState::Unknown, false);
        };
        self.component = Some(component);
        let state = if external2_cooldown_active(component) {
            CooldownState::Active
        } else {
            CooldownState::Inactive
        };
        (state, self.rescue_allowed)
    }

    pub(crate) fn refresh_ability_name(&mut self, process: &dyn ProcessIo, local_player: usize) {
        self.ability_name = crate::games::bladeball::ability_esp::read_equipped_ability(
            Instance::new(process, local_player),
        );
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

pub(crate) fn find_ability_gradient(process: &dyn ProcessIo, local_player: usize) -> Option<usize> {
    let hotbar = find_hotbar(process, local_player)?;
    let ability = hotbar.find_child("Ability").ok().flatten()?;
    ability
        .find_class("UIGradient")
        .ok()
        .flatten()
        .map(|gradient| gradient.address)
}

pub(crate) fn find_ability_key_label(
    process: &dyn ProcessIo,
    local_player: usize,
) -> Option<usize> {
    let hotbar = find_hotbar(process, local_player)?;
    let ability = hotbar.find_child("Ability").ok().flatten()?;
    let hotkey = ability.find_child("HotkeyFrame").ok().flatten()?;
    hotkey
        .find_child("Q")
        .ok()
        .flatten()
        .map(|label| label.address)
}

pub(crate) fn parse_ability_key(value: &str) -> Option<u16> {
    let mut chars = value.trim().chars();
    let key = chars.next()?;
    if chars.next().is_some() || !key.is_ascii_alphanumeric() {
        return None;
    }
    Some(key.to_ascii_uppercase() as u16)
}

pub(crate) fn slashes_fury_ability(value: &str) -> bool {
    value
        .chars()
        .filter(|value| value.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .eq("slashesoffury".chars())
}

pub(crate) fn read_gradient_component(process: &dyn ProcessIo, gradient: usize) -> Option<f32> {
    read_value::<f32>(
        process,
        gradient + offsets::ui_gradient::OFFSET + size_of::<f32>(),
    )
    .ok()
    .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value))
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
    deadline_ready: bool,
    inbound_ready: bool,
    contact_ready: bool,
) -> bool {
    local_target && (contact_ready || (inbound_ready && deadline_ready))
}

pub(crate) fn accuracy_deadline(timing: TimingEnvelope, accuracy_multiplier: f32) -> f32 {
    const __MIN_DEADLINE: f32 = 0.040;

    let multiplier = if accuracy_multiplier.is_finite() {
        accuracy_multiplier.clamp(0.0, 2.0)
    } else {
        1.0
    };
    if multiplier <= f32::EPSILON {
        return timing.preferred_lead;
    }
    (timing.hard_lead / multiplier).clamp(__MIN_DEADLINE, timing.preferred_lead.max(__MIN_DEADLINE))
}

pub(crate) fn external2_timing_ready(
    conservative_tti: Option<f32>,
    timing: TimingEnvelope,
    accuracy_multiplier: f32,
) -> bool {
    let deadline = accuracy_deadline(timing, accuracy_multiplier);
    conservative_tti.is_some_and(|time| {
        time.is_finite() && time >= 0.0 && deadline.is_finite() && time <= deadline.max(0.0)
    })
}

pub(crate) fn humanizer_source_ready(
    source_ready: bool,
    humanizer_active: bool,
    timing_available: bool,
    deadline_ready: bool,
) -> bool {
    source_ready && (!humanizer_active || !timing_available || deadline_ready)
}

pub(crate) fn hold_external2_curve(
    rejected: bool,
    source_distance_ready: bool,
    hard_ready: bool,
) -> bool {
    rejected && !source_distance_ready && !hard_ready
}

pub(crate) fn external2_q_rescue_supported(image: Option<&str>) -> bool {
    image.is_some_and(|value| !value.trim().is_empty())
}

pub(crate) fn external2_q_rescue_allowed(supported: bool, ability_component: Option<f32>) -> bool {
    supported && ability_component.is_some_and(|component| !external2_cooldown_active(component))
}
