#![allow(non_upper_case_globals)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, INPUT};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::primary::{PrimaryBlockClaim, PrimaryBlocker, PrimaryRelease};
use super::release::release_input;
use super::{MouseButton, PhysicalKey, ReleaseCommand, WindowsInput, keyboard, mouse, physical_key, send_count_authorized};

// expiry releases abandoned input; it never paces presentation or sends repeated downs.
const hold_expiry: Duration = Duration::from_millis(100);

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
    primary_blocker: Option<PrimaryBlockClaim>,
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

        self.0.lock().unwrap_or_else(|poison| poison.into_inner()).as_ref().map(|hold| hold.token)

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

    pub(super) fn resume_after_worker(&self, token: u64) {

        let mut slot = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        if let Some(hold) = slot.as_mut().filter(|hold| hold.token == token) {

            hold.releasing = false;
            hold.expires = Instant::now();

        }

    }

    pub(super) fn release(
        &self,
        token: u64,
        force: bool,
        error: &Mutex<Option<String>>,
        primary: &PrimaryRelease,
    ) -> Option<Instant> {

        self.release_with(token, force, primary, |input| release_input(input, error))

    }

    pub(super) fn release_with(
        &self,
        token: u64,
        force: bool,
        primary: &PrimaryRelease,
        mut release: impl FnMut(INPUT) -> bool,
    ) -> Option<Instant> {

        let hold = {

            let mut slot = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
            let hold = slot.as_mut().filter(|hold| hold.token == token)?;
            let now = Instant::now();
            if hold.releasing {
                return Some(now + super::release_retry);
            }
            if !force && hold.expires > now && unsafe { GetForegroundWindow() }.0 as usize == hold.target {
                return Some(hold.expires);
            }
            hold.releasing = true;
            *hold

        };
        if let Some(claim) = hold.primary_blocker
            && !primary.owns_blocker(claim)
        {

            primary.finish_blocker(claim);
            let mut slot = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
            if slot.is_some_and(|current| current.token == token) {
                *slot = None;
            }
            return None;

        }
        let released = release(hold.key.input(true));
        let mut slot = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        if slot.is_some_and(|current| current.token == token) {
            if released {

                if let Some(claim) = hold.primary_blocker {
                    primary.finish_blocker(claim);
                }
                *slot = None;

            } else if let Some(current) = slot.as_mut() {

                current.releasing = false;
                current.expires = Instant::now();

            }
        }
        (!released).then(|| Instant::now() + super::release_retry)

    }

    fn expire_kind(&self, mouse: bool) -> Option<u64> {

        let mut slot = self.0.lock().unwrap_or_else(|poison| poison.into_inner());
        let hold = slot.as_mut().filter(|hold| hold.key.is_mouse() == mouse)?;
        hold.expires = Instant::now();
        Some(hold.token)

    }
}

impl WindowsInput {
    pub(crate) fn begin_game_hold(&mut self, key: u16, target: usize) -> Result<Option<u64>, String> {

        self.release_game_movement()?;
        self.begin_hold(key, target, false)

    }

    pub(crate) fn begin_game_movement_hold(&mut self, key: u16, target: usize) -> Result<Option<u64>, String> {

        if self.keyboard_release.current().is_some()
            || self.button_release.current().is_some()
            || self.primary_release.busy()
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

    fn begin_hold(&mut self, key: u16, target: usize, movement: bool) -> Result<Option<u64>, String> {

        if key == 0 || target == 0 {
            return Err("action input binding is unavailable".into());
        }
        self.require_keyboard_release_worker()?;
        let native = match MouseButton::from_key(key) {

            Some(button) => HeldKey::Mouse(button),
            None => HeldKey::Keyboard(physical_key(key)?),

        };
        let queued = match native {

            HeldKey::Keyboard(key) => self.keyboard_release.current().is_some_and(|claim| claim.key == key),
            HeldKey::Mouse(MouseButton::Left) => false,
            HeldKey::Mouse(button) => self.button_release.current().is_some_and(|claim| claim.button == button),

        };
        // these calls only inspect the current foreground window and key state.
        if self.held_input.token().is_some() || queued || unsafe { GetForegroundWindow() }.0 as usize != target {
            return Ok(None);
        }
        let primary_blocker = if matches!(native, HeldKey::Mouse(MouseButton::Left)) {

            let Some(claim) = self.primary_release.claim_blocker(PrimaryBlocker::GameHold) else {
                return Ok(None);
            };
            Some(claim)

        } else {
            None
        };
        if unsafe { GetAsyncKeyState(i32::from(key)) } < 0 {

            if let Some(claim) = primary_blocker {
                self.primary_release.abandon_blocker(claim);
            }
            return Ok(None);

        }
        let permit = match self.permit() {

            Ok(permit) => permit,
            Err(error) => {

                if let Some(claim) = primary_blocker {
                    self.primary_release.abandon_blocker(claim);
                }
                return Err(error);

            }

        };
        let sent = match send_count_authorized(&[native.input(false)], &permit) {

            Ok(sent) => sent,
            Err(error) => {

                if let Some(claim) = primary_blocker {
                    self.primary_release.abandon_blocker(claim);
                }
                return Err(error);

            }

        };
        if sent != 1 {

            if let Some(claim) = primary_blocker {
                self.primary_release.abandon_blocker(claim);
            }
            return Err("SendInput transferred 0/1 action down events".into());

        }
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let token = self.sequence;
        let deadline = Instant::now() + hold_expiry;
        *self.held_input.0.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(Hold {
            token,
            virtual_key: key,
            key: native,
            target,
            expires: deadline,
            releasing: false,
            movement,
            primary_blocker,
        });
        if self.release_sender.send(ReleaseCommand::Hold { token, deadline }).is_err() {

            let _ = self.end_game_hold(token);
            return Err("action release worker is unavailable".into());

        }
        Ok(Some(token))

    }

    pub(crate) fn renew_game_hold(&mut self, token: u64, target: usize) -> Result<bool, String> {

        let _permit = self.permit()?;
        let mut slot = self.held_input.0.lock().map_err(|_| "input hold lock failed")?;
        let Some(hold) = slot.as_mut().filter(|hold| hold.token == token && hold.target == target) else {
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
        hold.expires = now + hold_expiry;
        Ok(true)

    }

    pub(crate) fn end_game_hold(&mut self, token: u64) -> Result<(), String> {

        if let Some(deadline) = self.held_input.release(token, true, &self.release_error, &self.primary_release) {

            let _ = self.release_sender.send(ReleaseCommand::Hold { token, deadline });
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
#[path = "../../../../tests/unit/services/input/output/hold/test_cases.rs"]
mod test_cases;
