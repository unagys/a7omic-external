use std::time::Instant;

use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use crate::settings::{BladeBallTriggerSettings, BoundFeatureSettings, FeatureMode};
use crate::shared::shared_math::Vec3;

use super::combat_types::{CombatReceipt, CombatStatus};
use super::reader::{BallGeneration, BallSource};

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TriggerParryState {
    initialized: bool,
    keybind: u16,
    mode: Option<FeatureMode>,
    previous_down: bool,
    toggle_active: bool,
    previous_enabled: bool,
    restore: bool,
}

impl TriggerParryState {
    pub(crate) fn observe_binding(
        &mut self,
        binding: &BoundFeatureSettings,
        auto_turn_off: bool,
        allowed: bool,
        parry: &mut bool,
    ) -> bool {
        if !allowed {
            return self.previous_enabled;
        }
        let active = self.binding_active(binding);
        self.observe(active, auto_turn_off, parry);
        auto_turn_off && active
    }

    pub(crate) fn observe(&mut self, enabled: bool, auto_turn_off: bool, parry: &mut bool) {
        if !auto_turn_off {
            self.previous_enabled = false;
            return;
        }
        if !enabled {
            self.previous_enabled = false;
            return;
        }
        if !self.previous_enabled {
            self.restore = *parry;
        }
        self.previous_enabled = true;
        *parry = false;
    }

    pub(crate) fn restore_auto_turn_off(&mut self, any_active: bool, parry: &mut bool) {
        if any_active || !self.restore {
            return;
        }
        *parry = true;
        self.restore = false;
    }

    pub(crate) fn reset_auto_turn_off(&mut self, parry: &mut bool) {
        if self.restore {
            *parry = true;
        }
        *self = Self::default();
    }

    fn binding_active(&mut self, binding: &BoundFeatureSettings) -> bool {
        if !binding.enabled {
            self.initialized = false;
            self.keybind = 0;
            self.mode = None;
            self.previous_down = false;
            self.toggle_active = false;
            return false;
        }
        if binding.keybind == 0 {
            self.initialized = false;
            self.keybind = 0;
            self.mode = None;
            self.previous_down = false;
            self.toggle_active = false;
            return true;
        }
        let down = unsafe { GetAsyncKeyState(binding.keybind as i32) as u16 & 0x8000 != 0 };
        if !self.initialized || self.keybind != binding.keybind || self.mode != Some(binding.mode) {
            self.initialized = true;
            self.keybind = binding.keybind;
            self.mode = Some(binding.mode);
            self.previous_down = down;
            self.toggle_active = true;
            return match binding.mode {
                FeatureMode::Hold => down,
                FeatureMode::Toggle => true,
            };
        }
        let pressed = down && !self.previous_down;
        self.previous_down = down;
        match binding.mode {
            FeatureMode::Hold => down,
            FeatureMode::Toggle => {
                if pressed {
                    self.toggle_active = !self.toggle_active;
                }
                self.toggle_active
            }
        }
    }
}

#[derive(Debug)]
struct Pending {
    ball: usize,
    source: BallSource,
    container: usize,
    started: Instant,
    delay_ms: u32,
}

#[derive(Debug, Default)]
pub(super) struct TriggerState {
    previous: Option<usize>,
    fired: bool,
    pending: Option<Pending>,
}

impl TriggerState {
    pub(super) fn cancel(&mut self) {
        self.pending = None;
    }

    pub(super) fn evaluate(
        &mut self,
        generation: Option<&BallGeneration>,
        settings: &BladeBallTriggerSettings,
        singularity_check: bool,
        now: Instant,
        mut random: impl FnMut() -> Result<u16, String>,
    ) -> CombatReceipt {
        let mut receipt = CombatReceipt {
            status: CombatStatus::SignalUnavailable,
            singularity_active: generation.and_then(|generation| generation.singularity_active),
            ..Default::default()
        };
        if singularity_check && receipt.singularity_active != Some(false) {
            self.cancel();
            if receipt.singularity_active == Some(true) {
                receipt.status = CombatStatus::SingularityBlocked;
            }
            return receipt;
        }
        if let Some(pending) = self.pending.as_ref() {
            receipt.ball = Some(pending.ball);
            receipt.source = Some(pending.source);
            receipt.container = Some(pending.container);
            receipt.local_target = true;
            receipt.delay_ms = Some(pending.delay_ms);
            receipt.status = CombatStatus::Waiting;
            if now.saturating_duration_since(pending.started).as_millis()
                >= u128::from(pending.delay_ms)
            {
                self.pending = None;
                receipt.status = CombatStatus::Ready;
            }
            return receipt;
        }
        let selected = generation.and_then(|generation| generation.trigger_ball.as_ref());
        let ball = selected.map(|ball| ball.ball);
        if ball != self.previous {
            self.previous = ball;
            self.fired = false;
        }
        let Some(ball) = selected else {
            self.fired = false;
            receipt.status = CombatStatus::NoValidBall;
            return receipt;
        };
        receipt.ball = Some(ball.ball);
        receipt.source = Some(ball.source);
        receipt.container = Some(ball.container);
        receipt.local_target = true;
        receipt.speed = Some(ball.ball_velocity.distance(Vec3::default()));
        if self.fired {
            receipt.status = CombatStatus::Latched;
            return receipt;
        }
        if settings.no_click_on_spawn
            && receipt
                .speed
                .is_none_or(|speed| !speed.is_finite() || speed < settings.minimum_speed)
        {
            receipt.status = CombatStatus::Tracking;
            return receipt;
        }
        let delay = if settings.randomized_reaction {
            let sample = match random() {
                Ok(sample) => sample,
                Err(error) => {
                    receipt.error = Some(error);
                    return receipt;
                }
            };
            reaction_delay(settings, sample)
        } else {
            settings.reaction_ms.trunc() as u32
        };
        receipt.delay_ms = Some(delay);
        self.fired = true;
        receipt.status = if delay == 0 {
            CombatStatus::Ready
        } else {
            self.pending = Some(Pending {
                ball: ball.ball,
                source: ball.source,
                container: ball.container,
                started: now,
                delay_ms: delay,
            });
            CombatStatus::Waiting
        };
        receipt
    }
}

fn reaction_delay(settings: &BladeBallTriggerSettings, sample: u16) -> u32 {
    let lo = settings.min_reaction_ms.min(settings.max_reaction_ms);
    let hi = settings.min_reaction_ms.max(settings.max_reaction_ms);
    (f32::from(sample & 0x7fff) / (32767.0 / (hi - lo)) + lo).trunc() as u32
}

#[cfg(test)]
#[path = "__trigger_tests.rs"]
mod tests;
