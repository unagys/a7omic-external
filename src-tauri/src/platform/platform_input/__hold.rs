use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, INPUT};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::release::release_input;
use super::{
    MouseButton, PhysicalKey, ReleaseCommand, WindowsInput, keyboard, mouse, physical_key,
    send_count_authorized,
};

// expiry releases abandoned input; it never paces presentation or sends repeated downs.
const __hold_expiry: Duration = Duration::from_millis(100);

#[derive(Clone, Copy)]
enum HeldKey {
    Keyboard(PhysicalKey),
    Mouse(MouseButton),
}

impl HeldKey {
    fn input(self, released: bool) -> INPUT {
        match self {
            Self::Keyboard(key) => keyboard::keyboard_input(key, released),
            Self::Mouse(button) => mouse::button_input(button, released),
        }
    }

    fn is_mouse(self) -> bool {
        matches!(self, Self::Mouse(_))
    }
}

#[derive(Clone, Copy)]
struct Hold {
    token: u64,
    virtual_key: u16,
    key: HeldKey,
    target: usize,
    expires: Instant,
    releasing: bool,
    movement: bool,
}

#[derive(Clone, Default)]
pub(super) struct HeldInput(Arc<Mutex<Option<Hold>>>);

impl HeldInput {
    pub(super) fn action_pending(&self) -> bool {
        self.0.try_lock().map_or(true, |hold| {
            hold.is_some_and(|hold| !hold.movement || hold.releasing)
        })
    }

    pub(super) fn token(&self) -> Option<u64> {
        self.0
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .as_ref()
            .map(|hold| hold.token)
    }

    pub(super) fn owns_key(&self, key: PhysicalKey) -> bool {
        self.0
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .is_some_and(|hold| matches!(hold.key, HeldKey::Keyboard(owned) if owned == key))
    }

    pub(super) fn owns_button(&self, button: MouseButton) -> bool {
        self.0
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .is_some_and(|hold| matches!(hold.key, HeldKey::Mouse(owned) if owned == button))
    }

    pub(super) fn release(
        &self,
        token: u64,
        force: bool,
        error: &Mutex<Option<String>>,
    ) -> Option<Instant> {
        let hold = {
            let mut slot = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
            let hold = slot.as_mut().filter(|hold| hold.token == token)?;
            let now = Instant::now();
            if hold.releasing {
                return Some(now + super::__keyboard_release_retry);
            }
            if !force
                && hold.expires > now
                && unsafe { GetForegroundWindow() }.0 as usize == hold.target
            {
                return Some(hold.expires);
            }
            hold.releasing = true;
            *hold
        };
        let released = release_input(hold.key.input(true), error);
        let mut slot = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        if slot.is_some_and(|current| current.token == token) {
            if released {
                *slot = None;
            } else if let Some(current) = slot.as_mut() {
                current.releasing = false;
                current.expires = Instant::now();
            }
        }
        (!released).then(|| Instant::now() + super::__keyboard_release_retry)
    }

    fn expire_kind(&self, mouse: bool) -> Option<u64> {
        let mut slot = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        let hold = slot.as_mut().filter(|hold| hold.key.is_mouse() == mouse)?;
        hold.expires = Instant::now();
        Some(hold.token)
    }
}

impl WindowsInput {
    pub(crate) fn begin_game_hold(
        &mut self,
        key: u16,
        target: usize,
    ) -> Result<Option<u64>, String> {
        self.release_game_movement()?;
        self.begin_hold(key, target, false)
    }

    pub(crate) fn begin_game_movement_hold(
        &mut self,
        key: u16,
        target: usize,
    ) -> Result<Option<u64>, String> {
        if self.keyboard_release.current().is_some()
            || self.button_release.current().is_some()
            || self
                .mouse_pressed
                .load(std::sync::atomic::Ordering::Acquire)
        {
            return Ok(None);
        }
        self.begin_hold(key, target, true)
    }

    pub(crate) fn release_game_movement(&mut self) -> Result<(), String> {
        let token = self
            .held_input
            .0
            .lock()
            .map_err(|_| "input hold lock failed")?
            .as_ref()
            .filter(|hold| hold.movement)
            .map(|hold| hold.token);
        if let Some(token) = token {
            self.end_game_hold(token)?;
        }
        Ok(())
    }

    fn begin_hold(
        &mut self,
        key: u16,
        target: usize,
        movement: bool,
    ) -> Result<Option<u64>, String> {
        if key == 0 || target == 0 {
            return Err("action input binding is unavailable".into());
        }
        self.require_keyboard_release_worker()?;
        let native = match MouseButton::from_key(key) {
            Some(button) => HeldKey::Mouse(button),
            None => HeldKey::Keyboard(physical_key(key)?),
        };
        let queued = match native {
            HeldKey::Keyboard(key) => self
                .keyboard_release
                .current()
                .is_some_and(|claim| claim.key == key),
            HeldKey::Mouse(MouseButton::Left) => self
                .mouse_pressed
                .load(std::sync::atomic::Ordering::Acquire),
            HeldKey::Mouse(button) => self
                .button_release
                .current()
                .is_some_and(|claim| claim.button == button),
        };
        // these calls only inspect the current foreground window and key state.
        if self.held_input.token().is_some()
            || queued
            || unsafe { GetForegroundWindow() }.0 as usize != target
            || unsafe { GetAsyncKeyState(i32::from(key)) } < 0
        {
            return Ok(None);
        }
        let permit = self.permit()?;
        if send_count_authorized(&[native.input(false)], &permit)? != 1 {
            return Err("SendInput transferred 0/1 action down events".into());
        }
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let token = self.sequence;
        let deadline = Instant::now() + __hold_expiry;
        *self
            .held_input
            .0
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(Hold {
            token,
            virtual_key: key,
            key: native,
            target,
            expires: deadline,
            releasing: false,
            movement,
        });
        if self
            .release_sender
            .send(ReleaseCommand::Hold { token, deadline })
            .is_err()
        {
            let _ = self.end_game_hold(token);
            return Err("action release worker is unavailable".into());
        }
        Ok(Some(token))
    }

    pub(crate) fn renew_game_hold(&mut self, token: u64, target: usize) -> Result<bool, String> {
        let _permit = self.permit()?;
        let mut slot = self
            .held_input
            .0
            .lock()
            .map_err(|_| "input hold lock failed")?;
        let Some(hold) = slot
            .as_mut()
            .filter(|hold| hold.token == token && hold.target == target)
        else {
            return Ok(false);
        };
        let now = Instant::now();
        if now >= hold.expires
            || hold.releasing
            || unsafe { GetForegroundWindow() }.0 as usize != target
            || unsafe { GetAsyncKeyState(i32::from(hold.virtual_key)) } >= 0
        {
            return Ok(false);
        }
        hold.expires = now + __hold_expiry;
        Ok(true)
    }

    pub(crate) fn end_game_hold(&mut self, token: u64) -> Result<(), String> {
        if let Some(deadline) = self.held_input.release(token, true, &self.release_error) {
            let _ = self
                .release_sender
                .send(ReleaseCommand::Hold { token, deadline });
            return Err("owned action input release is pending".into());
        }
        Ok(())
    }

    pub(super) fn cancel_game_hold_kind(&mut self, mouse: bool) {
        if let Some(token) = self.held_input.expire_kind(mouse) {
            let _ = self.end_game_hold(token);
        }
    }
}

#[cfg(test)]
#[test]
fn vd_aim_yields_to_action_holds_and_release_contention() {
    let held = HeldInput::default();
    assert!(!held.action_pending());
    let mut slot = held.0.lock().unwrap();
    assert!(held.action_pending());
    *slot = Some(Hold {
        token: 1,
        virtual_key: 0x10,
        key: HeldKey::Keyboard(PhysicalKey {
            scan_code: 42,
            extended: false,
        }),
        target: 1,
        expires: Instant::now(),
        releasing: false,
        movement: true,
    });
    drop(slot);
    assert!(!held.action_pending());
    held.0.lock().unwrap().as_mut().unwrap().movement = false;
    assert!(held.action_pending());
    let mut slot = held.0.lock().unwrap();
    slot.as_mut().unwrap().movement = true;
    slot.as_mut().unwrap().releasing = true;
    drop(slot);
    assert!(held.action_pending());
    *held.0.lock().unwrap() = None;
    assert!(!held.action_pending());
}
