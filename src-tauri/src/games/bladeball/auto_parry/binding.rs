use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

use crate::settings::{BoundFeatureSettings, FeatureMode};

#[derive(Debug, Default)]
pub(super) struct BindingSet {
    pub(super) auto_parry: BindingGate,
    pub(super) singularity: BindingGate,
    pub(super) cooldown: BindingGate,
    pub(super) randomized_curve: BindingGate,
    pub(super) auto_curve: BindingGate,
}

impl BindingSet {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Default)]
pub(super) struct BindingGate {
    initialized: bool,
    keybind: u16,
    mode: Option<FeatureMode>,
    previous_down: bool,
    toggle_active: bool,
    last_toggle: Option<Instant>,
}

impl BindingGate {
    pub(super) fn active_bound(&mut self, settings: &BoundFeatureSettings) -> bool {
        self.active(settings.enabled, settings.keybind, settings.mode)
    }

    pub(super) fn active(&mut self, enabled: bool, keybind: u16, mode: FeatureMode) -> bool {
        if !enabled {
            *self = Self::default();
            return false;
        }
        if keybind == 0 {
            *self = Self::default();
            return true;
        }

        let down = key_down(keybind);
        if !self.initialized || self.keybind != keybind || self.mode != Some(mode) {
            self.initialized = true;
            self.keybind = keybind;
            self.mode = Some(mode);
            self.previous_down = down;
            self.toggle_active = true;
            self.last_toggle = None;
            return match mode {
                FeatureMode::Hold => down,
                FeatureMode::Toggle => true,
            };
        }
        let pressed = down && !self.previous_down;
        self.previous_down = down;
        match mode {
            FeatureMode::Hold => down,
            FeatureMode::Toggle => self.update_toggle(pressed, Instant::now()),
        }
    }

    pub(super) fn update_toggle(&mut self, pressed: bool, now: Instant) -> bool {
        if pressed
            && self.last_toggle.is_none_or(|last| {
                now.saturating_duration_since(last) >= Duration::from_millis(150)
            })
        {
            self.toggle_active = !self.toggle_active;
            self.last_toggle = Some(now);
        }
        self.toggle_active
    }
}

fn key_down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }
}
