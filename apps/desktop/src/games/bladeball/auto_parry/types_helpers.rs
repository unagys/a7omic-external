#![allow(non_upper_case_globals)]

use super::*;

const cooldown_motion_window: Duration = Duration::from_millis(50);

impl CooldownCache {
    pub(crate) fn read(&mut self, process: &dyn ProcessIo, local_player: usize, now: Instant) -> (CooldownState, bool) {

        self.component = None;
        self.ability_component = None;
        let stale = self.resolved_at.is_none_or(|resolved| {
            now.checked_duration_since(resolved).is_some_and(|elapsed| elapsed >= cooldown_cache_validation)
        });
        if self.local_player != local_player {

            self.block_sample = None;
            self.block_progress_at = None;
            self.block_ramp = None;
            self.block_ready_at = None;

        }
        if self.local_player != local_player || stale {

            self.local_player = local_player;
            let player_gui = self.player_gui.resolve(process, local_player, "PlayerGui", now);
            let hotbar = self.hotbar.resolve(process, player_gui.map_or(0, |gui| gui.address), "Hotbar", now);
            let block = hotbar.and_then(|hotbar| hotbar.find_child("Block").ok().flatten());
            let ability = hotbar.and_then(|hotbar| hotbar.find_child("Ability").ok().flatten());
            self.gradient = block.and_then(find_gradient);
            self.ability_gradient = ability.and_then(find_gradient);
            self.ability_key_label = ability.and_then(find_ability_key_label);
            self.ability_name =
                crate::games::bladeball::ability_esp::read_equipped_ability(Instance::new(process, local_player));
            self.rescue_supported = external2_q_rescue_supported(
                ability.and_then(|ability| find_active_ability_image(process, ability)).as_deref(),
            );
            self.resolved_at = Some(now);

        }
        self.ability_component = self.ability_gradient.and_then(|gradient| read_gradient_component(process, gradient));
        if self.ability_gradient.is_some() && self.ability_component.is_none() {
            self.ability_gradient = None;
        }
        self.rescue_key = self.ability_key_label.and_then(|label| {
            read_string(process, label + offsets::gui_object::text())
                .ok()
                .and_then(|value| parse_ability_key(&value))
        });
        if self.ability_key_label.is_some() && self.rescue_key.is_none() {
            self.ability_key_label = None;
        }
        self.rescue_allowed =
            self.rescue_key.is_some() && external2_q_rescue_allowed(self.rescue_supported, self.ability_component);
        let Some(gradient) = self.gradient else {

            self.observe_block_gradient(None, None, now);
            return (CooldownState::Unknown, false);

        };
        let component = read_gradient_component(process, gradient);
        let progressing = self.observe_block_gradient(Some(gradient), component, now);
        self.rescue_allowed &= progressing;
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

    fn observe_block_gradient(&mut self, gradient: Option<usize>, component: Option<f32>, now: Instant) -> bool {

        let Some((gradient, component)) = gradient
            .zip(component)
            .filter(|(_, component)| {
                component.is_finite() && (-0.5..external2_cooldown_threshold).contains(component)
            })
        else {

            self.block_sample = None;
            self.block_progress_at = None;
            self.block_ramp = None;
            self.block_ready_at = None;
            return false;

        };
        let previous = self.block_sample.filter(|(address, _, at)| {
            *address == gradient && now.checked_duration_since(*at).is_some_and(|age| age <= cooldown_motion_window)
        });
        match previous {

            Some((_, value, _)) if component - value > 0.00001 => {

                self.block_progress_at = Some(now);
                if let Some((start_value, started)) = self.block_ramp
                    && let Some(elapsed) = now.checked_duration_since(started)
                    && elapsed >= cooldown_motion_window
                    && component > start_value
                {

                    let remaining =
                        (external2_cooldown_threshold - component) * elapsed.as_secs_f32() / (component - start_value);
                    self.block_ready_at =
                        Duration::try_from_secs_f32(remaining).ok().and_then(|duration| now.checked_add(duration));

                }

            }
            Some((_, value, _)) if component >= value => {
                if self.block_progress_age_ms(now).is_none() {

                    self.block_ramp = Some((component, now));
                    self.block_ready_at = None;

                }
            }
            _ => {

                self.block_progress_at = None;
                self.block_ramp = Some((component, now));
                self.block_ready_at = None;

            }

        }
        self.block_sample = Some((gradient, component, now));
        // a static dark frame cannot prove that a cooldown is running.
        self.block_progress_age_ms(now).is_some()

    }

    pub(crate) fn block_progress_age_ms(&self, now: Instant) -> Option<f32> {

        self.block_progress_at
            .and_then(|at| now.checked_duration_since(at))
            .filter(|age| *age <= cooldown_motion_window)
            .map(|age| age.as_secs_f32() * 1_000.0)

    }

    pub(crate) fn block_remaining_ms(&self, now: Instant) -> Option<f32> {

        self.block_progress_age_ms(now)?;
        self.block_ready_at.map(|ready| ready.saturating_duration_since(now).as_secs_f32() * 1_000.0)

    }

    pub(crate) fn refresh_ability_name(&mut self, process: &dyn ProcessIo, local_player: usize) {

        self.ability_name =
            crate::games::bladeball::ability_esp::read_equipped_ability(Instance::new(process, local_player));

    }
}

fn find_gradient(button: Instance<'_>) -> Option<usize> {

    button.find_class("UIGradient").ok().flatten().map(|gradient| gradient.address)

}

fn find_ability_key_label(ability: Instance<'_>) -> Option<usize> {

    let hotkey = ability.find_child("HotkeyFrame").ok().flatten()?;
    hotkey.find_child("Q").ok().flatten().map(|label| label.address)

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

    read_value::<f32>(process, gradient + offsets::ui_gradient::offset() + size_of::<f32>())
        .ok()
        .filter(|value| value.is_finite() && (-1.0..=1.0).contains(value))

}

fn find_active_ability_image(process: &dyn ProcessIo, ability: Instance<'_>) -> Option<String> {

    let visible = read_value::<u8>(process, ability.address + offsets::gui_object::visible()).ok()?;
    if visible == 0 {
        return None;
    }
    let vector = ability.find_child("Vector").ok().flatten()?;
    read_string(process, vector.address + offsets::gui_object::image()).ok()

}

pub(crate) fn external2_cooldown_active(component: f32) -> bool {

    component.is_finite() && component < external2_cooldown_threshold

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

    const min_deadline: f32 = 0.040;

    let multiplier = if accuracy_multiplier.is_finite() {
        accuracy_multiplier.clamp(0.0, 2.0)
    } else {
        1.0
    };
    if multiplier <= f32::EPSILON {
        timing.preferred_lead.max(timing.fast_safety_lead)
    } else {

        // accuracy may spend extra headroom, never the measured input budget.
        let floor = timing.hard_lead.max(min_deadline);
        let baseline = (timing.hard_lead / multiplier).clamp(floor, timing.preferred_lead.max(floor));
        (baseline + timing.humanizer_cushion).min(timing.preferred_lead.max(min_deadline))

    }

}

pub(crate) fn fury_return_deadline(deadline: f32, hard_lead: f32, physical_speed: f32) -> f32 {

    let speed = if physical_speed.is_finite() {
        physical_speed.max(0.0)
    } else {
        0.0
    };
    let factor = ((speed - 550.0) / 350.0).clamp(0.0, 1.0);
    let factor = factor * factor * (3.0 - 2.0 * factor);
    let extra = (deadline - hard_lead).max(0.0);
    deadline.min(hard_lead + extra * (1.0 - factor) + slashes_fury_return_extra_lead * factor)

}

/**BEGIN normal deadline */
pub(crate) fn normal_deadline(timing: TimingEnvelope) -> f32 {

    (timing.hard_lead + timing.humanizer_cushion).min(timing.preferred_lead)

}

pub(crate) fn multiplier_deadline(timing: TimingEnvelope, multiplier: f32) -> f32 {

    let fraction = ((multiplier.clamp(0.5, 2.0) - 0.5) / 1.5).clamp(0.0, 1.0);
    timing.hard_lead + (timing.acceptance_lead - timing.hard_lead).max(0.0) * fraction

}

pub(crate) fn humanizer_deadline(timing: TimingEnvelope, multiplier: f32, distance: f32, closing_speed: f32) -> f32 {

    if !distance.is_finite() || !closing_speed.is_finite() || closing_speed <= 0.0 {
        return multiplier_deadline(timing, multiplier);
    }
    let slack = (timing.acceptance_lead - timing.hard_lead).max(0.0);
    // reserve room for variation instead of flattening every large offset against the cap.
    let advance = (distance.max(0.0) / closing_speed.max(1.0)).min(slack * 0.5);
    let fraction = ((multiplier.clamp(0.5, 2.0) - 0.5) / 1.5).clamp(0.0, 1.0);
    timing.hard_lead + advance + (slack - advance) * fraction

}

pub(crate) fn external2_timing_ready(
    conservative_tti: Option<f32>,
    timing: TimingEnvelope,
    accuracy_multiplier: f32,
) -> bool {

    let deadline = accuracy_deadline(timing, accuracy_multiplier);
    conservative_tti
        .is_some_and(|time| {
        time.is_finite() && time >= 0.0 && deadline.is_finite() && time <= deadline.max(0.0)
    })

}

pub(crate) fn humanizer_source_ready(
    source_ready: bool,
    _humanizer_active: bool,
    timing_available: bool,
    deadline_ready: bool,
) -> bool {

    source_ready && (!timing_available || deadline_ready)

}

pub(crate) fn external2_q_rescue_supported(image: Option<&str>) -> bool {

    image.is_some_and(|value| !value.trim().is_empty())

}

pub(crate) fn external2_q_rescue_allowed(supported: bool, ability_component: Option<f32>) -> bool {

    // the gradient must finish before the ability is available.
    supported && ability_component.is_some_and(|component| component.is_finite() && component >= 0.5)

}

#[cfg(test)]
#[path = "../../../../tests/unit/games/bladeball/auto_parry/types_helpers/inline_cooldown_tests.rs"]
mod cooldown_tests;
