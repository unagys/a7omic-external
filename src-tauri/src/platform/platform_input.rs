use std::mem::size_of;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::auth_services::{AuthControl, AuthService, CoreCapability, CorePermit};
mod cursor;
#[path = "platform_input/__hold.rs"]
mod hold;
#[path = "platform_input/__input_worker.rs"]
mod input_worker;
#[path = "platform_input/keyboard.rs"]
mod keyboard;
#[path = "platform_input/__mouse.rs"]
mod mouse;
#[path = "platform_input/__mouse_release.rs"]
mod mouse_release;
#[path = "platform_input/__primary.rs"]
mod primary;
#[path = "platform_input/pulse.rs"]
mod pulse;
#[path = "platform_input/release.rs"]
mod release;
#[path = "platform_input/__replay.rs"]
mod replay;
#[path = "platform_input/__state.rs"]
mod state;
#[path = "platform_input/types.rs"]
mod types;

pub(crate) use cursor::client_position as cursor_position;
pub(crate) use keyboard::{__synthetic_keyboard_marker, physical_key};
pub(crate) use mouse::bound_input;
use mouse_release::{MouseClaim, MouseRelease};
use primary::{
    PrimaryBlocker, PrimaryClaim, PrimaryRelease, PrimaryState, clear_primary_error, primary_error,
    record_primary_error,
};
use release::{
    KeyboardClaim, KeyboardRelease, record_error, release_input, release_keyboard_input,
};
pub(crate) use state::{input_blocked, input_idle_for, set_input_blocked};
pub(crate) use types::*;

pub(crate) const __synthetic_mouse_marker: usize = 0x4641_544F_4D49_4302;

#[derive(Clone, Copy, Debug)]
enum ReleaseCommand {
    Mouse {
        deadline: Instant,
        claim: PrimaryClaim,
    },
    Keyboard {
        claim: KeyboardClaim,
        deadline: Instant,
    },
    Button {
        claim: MouseClaim,
        deadline: Instant,
    },
    Hold {
        token: u64,
        deadline: Instant,
    },
    Stop,
}

const __keyboard_release_retry: Duration = Duration::from_millis(8);

pub(crate) struct WindowsInput {
    auth: AuthService,
    release_sender: Sender<ReleaseCommand>,
    release_worker: Option<JoinHandle<()>>,
    release_error: Arc<Mutex<Option<String>>>,
    primary_error: Arc<Mutex<Option<(PrimaryClaim, String)>>>,
    primary_release: PrimaryRelease,
    keyboard_release: KeyboardRelease,
    button_release: MouseRelease,
    held_input: hold::HeldInput,
    replay_keys: Vec<PhysicalKey>,
    replay_buttons: u8,
    sequence: u64,
}

impl Default for WindowsInput {
    fn default() -> Self {
        Self::with_auth(AuthService::new(AuthControl::default()))
    }
}

impl WindowsInput {
    pub(crate) fn camera_busy(&self) -> bool {
        self.keyboard_release.current().is_some()
            || self.button_release.current().is_some()
            || self.held_input.action_pending()
            || self.primary_release.busy()
            || !self.replay_keys.is_empty()
            || self.replay_buttons != 0
    }

    pub(crate) fn auth(&self) -> AuthService {
        self.auth.clone()
    }

    pub(crate) fn quiesce_owned(&mut self) -> Result<(), String> {
        self.release_replay();
        self.release_keyboard();
        self.release_mouse();
        let pending = self.keyboard_release.current().is_some()
            || self.button_release.current().is_some()
            || self.held_input.token().is_some()
            || self.primary_release.local_current().is_some()
            || !self.replay_keys.is_empty()
            || self.replay_buttons != 0;
        if let Some(error) = self.take_error() {
            return Err(error);
        }
        if pending {
            return Err("input release is still pending".to_string());
        }
        Ok(())
    }

    pub(crate) fn quiesce(&mut self) -> Result<(), String> {
        self.quiesce_owned()
    }

    fn permit(&self) -> Result<CorePermit, String> {
        self.auth.authorize(CoreCapability::Input)
    }

    fn dispatch_mouse_move(&self, x: i32, y: i32) -> Result<(), String> {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: x,
                    dy: y,
                    dwFlags: MOUSEEVENTF_MOVE,
                    dwExtraInfo: __synthetic_mouse_marker,
                    ..Default::default()
                },
            },
        };
        let permit = self.permit()?;
        let sent = send_count_authorized(&[input], &permit)?;
        (sent == 1)
            .then_some(())
            .ok_or_else(|| "SendInput transferred 0/1 mouse events".to_string())
    }

    fn dispatch_mouse_button(
        &mut self,
        owner: PrimaryInputOwner,
        pressed: bool,
    ) -> Result<MouseButtonReceipt, String> {
        if !pressed {
            let release = self.release_primary(owner)?;
            return Ok(MouseButtonReceipt {
                owner,
                pressed,
                applied: release == PrimaryReleaseOutcome::Released,
                acquisition: None,
                release: Some(release),
            });
        }
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let acquisition = self.claim_primary(owner);
        let PrimaryAcquireOutcome::Acquired(token) = acquisition else {
            return Ok(MouseButtonReceipt {
                owner,
                pressed,
                applied: false,
                acquisition: Some(acquisition),
                release: None,
            });
        };
        let claim = PrimaryClaim {
            owner: token.owner,
            generation: token.generation,
        };
        let permit = match self.permit() {
            Ok(permit) => permit,
            Err(error) => {
                self.primary_release.abandon(claim);
                return Err(error);
            }
        };
        let sent = match send_count_authorized(&[mouse_button_input(false)], &permit) {
            Ok(sent) => sent,
            Err(error) => {
                self.primary_release.abandon(claim);
                return Err(error);
            }
        };
        if sent != 1 {
            self.primary_release.abandon(claim);
            return Err(format!(
                "SendInput transferred {sent}/1 mouse button events"
            ));
        }
        Ok(MouseButtonReceipt {
            owner,
            pressed,
            applied: true,
            acquisition: Some(acquisition),
            release: None,
        })
    }

    fn dispatch_timed_click(
        &mut self,
        owner: PrimaryInputOwner,
        release_ms: u16,
        target_hwnd: Option<usize>,
    ) -> Result<TimedClickReceipt, String> {
        self.require_keyboard_release_worker()?;
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let acquisition = self.claim_primary(owner);
        let PrimaryAcquireOutcome::Acquired(token) = acquisition else {
            return Ok(TimedClickReceipt {
                sequence: self.sequence,
                down_sent: false,
                release_ms,
                acquisition,
            });
        };
        let claim = PrimaryClaim {
            owner: token.owner,
            generation: token.generation,
        };
        let permit = match self.permit() {
            Ok(permit) => permit,
            Err(error) => {
                self.primary_release.abandon(claim);
                return Err(error);
            }
        };
        if target_hwnd.is_some_and(|target| !mouse::check_mouse(MouseButton::Left, target)) {
            self.primary_release.abandon(claim);
            return Ok(TimedClickReceipt {
                sequence: self.sequence,
                down_sent: false,
                release_ms,
                acquisition,
            });
        }
        let sent = match send_count_authorized(&[mouse_button_input(false)], &permit) {
            Ok(sent) => sent,
            Err(error) => {
                self.primary_release.abandon(claim);
                return Err(error);
            }
        };
        if sent != 1 {
            self.primary_release.abandon(claim);
            return Err("SendInput transferred 0/1 timed mouse down events".to_string());
        }
        if self
            .release_sender
            .send(ReleaseCommand::Mouse {
                deadline: Instant::now() + Duration::from_millis(u64::from(release_ms)),
                claim,
            })
            .is_err()
        {
            let _ = self.release_primary_claim(claim);
            return Err("input release worker is unavailable".to_string());
        }
        Ok(TimedClickReceipt {
            sequence: self.sequence,
            down_sent: true,
            release_ms,
            acquisition,
        })
    }

    fn release_primary_claim(&self, claim: PrimaryClaim) -> Result<PrimaryReleaseOutcome, String> {
        match self.release_primary_claim_once_with(claim, |input| send_count(&[input]) == 1) {
            Ok(outcome) => Ok(outcome),
            Err(error) => {
                if self.primary_release.local_current() == Some(claim)
                    && self
                        .release_sender
                        .send(ReleaseCommand::Mouse {
                            claim,
                            deadline: Instant::now() + __keyboard_release_retry,
                        })
                        .is_err()
                {
                    return Err(format!("{error}; primary release could not be scheduled"));
                }
                Err(error)
            }
        }
    }

    fn release_primary_claim_once_with(
        &self,
        claim: PrimaryClaim,
        mut release: impl FnMut(INPUT) -> bool,
    ) -> Result<PrimaryReleaseOutcome, String> {
        if let Err(outcome) = self.primary_release.begin_release(claim) {
            return Ok(outcome);
        }
        let released = release(mouse_button_input(true)) || release(mouse_button_input(true));
        self.primary_release.finish_release(claim, released);
        if released {
            clear_primary_error(&self.primary_error, claim);
            return Ok(PrimaryReleaseOutcome::Released);
        }
        let error = "SendInput transferred 0/1 primary release events";
        record_primary_error(&self.primary_error, claim, error);
        Err(error.to_string())
    }

    pub(crate) fn release_primary(
        &self,
        owner: PrimaryInputOwner,
    ) -> Result<PrimaryReleaseOutcome, String> {
        let claim = match self.primary_release.local_current() {
            Some(claim) if claim.owner == owner => claim,
            Some(claim) => return Ok(PrimaryReleaseOutcome::Foreign(claim.into())),
            None => {
                return Ok(match self.primary_release.state() {
                    PrimaryState::Vacant => PrimaryReleaseOutcome::Vacant,
                    PrimaryState::Claimed(claim) | PrimaryState::Releasing(claim) => {
                        PrimaryReleaseOutcome::Foreign(claim.into())
                    }
                    PrimaryState::Held(_) => PrimaryReleaseOutcome::Unowned,
                    PrimaryState::Unowned => PrimaryReleaseOutcome::Unowned,
                });
            }
        };
        self.release_primary_claim(claim)
    }

    pub(crate) fn primary_owner(&self) -> Option<PrimaryInputOwner> {
        self.primary_release.owner()
    }

    pub(crate) fn owns_primary_claim(&self, claim: PrimaryClaimToken) -> bool {
        self.primary_release.owns_exact(claim)
    }

    pub(crate) fn primary_release_error(&self, owner: PrimaryInputOwner) -> Option<String> {
        let claim = self
            .primary_release
            .local_current()
            .filter(|claim| claim.owner == owner)?;
        primary_error(&self.primary_error, claim)
    }

    fn claim_primary(&self, owner: PrimaryInputOwner) -> PrimaryAcquireOutcome {
        claim_primary(
            &self.primary_release,
            owner,
            self.held_input.owns_button(MouseButton::Left),
            self.replay_buttons & 1 != 0,
        )
    }

    fn require_keyboard_release_worker(&self) -> Result<(), String> {
        if self.release_worker.is_some() {
            return Ok(());
        }
        let error = "input release worker is unavailable";
        record_error(&self.release_error, error);
        Err(error.to_string())
    }

    fn schedule_keyboard_release(
        &self,
        claim: KeyboardClaim,
        hold: Duration,
    ) -> Result<(), String> {
        if self
            .release_sender
            .send(ReleaseCommand::Keyboard {
                claim,
                deadline: Instant::now() + hold,
            })
            .is_ok()
        {
            return Ok(());
        }
        let error = "keyboard release could not be scheduled";
        record_error(&self.release_error, error);
        Err(error.to_string())
    }

    fn release_keyboard_now(&self) -> bool {
        let Some(claim) = self.keyboard_release.current() else {
            return true;
        };
        if !self.keyboard_release.begin_release(claim) {
            return false;
        }
        let released = release_keyboard_input(
            keyboard::keyboard_input(claim.key, true),
            &self.release_error,
        );
        self.keyboard_release.finish_release(claim, released);
        released
    }

    fn retry_keyboard_release(&self) -> Result<(), String> {
        let Some(claim) = self.keyboard_release.current() else {
            return Ok(());
        };
        self.schedule_keyboard_release(claim, __keyboard_release_retry)
    }
}

impl InputSink for WindowsInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {
        if input_blocked() && !matches!(request, InputRequest::MouseButton { pressed: false, .. }) {
            return Err("input is paused while focus or text input is captured".to_string());
        }
        match request {
            InputRequest::MoveMouse { x, y } => self
                .dispatch_mouse_move(x, y)
                .map(|_| InputDispatchReceipt::MouseMoved),
            InputRequest::MouseButton { owner, pressed } => self
                .dispatch_mouse_button(owner, pressed)
                .map(InputDispatchReceipt::MouseButton),
            InputRequest::TimedClick { owner, release_ms } => self
                .dispatch_timed_click(owner, release_ms, None)
                .map(InputDispatchReceipt::TimedClick),
            InputRequest::TimedMouse {
                owner,
                button,
                release_ms,
                target_hwnd,
            } => self
                .dispatch_timed_mouse(owner, button, release_ms, target_hwnd)
                .map(InputDispatchReceipt::TimedMouse),
            InputRequest::TimedKey {
                key,
                release_ms,
                target_hwnd,
            } => self
                .dispatch_timed_key(key, release_ms, target_hwnd)
                .map(InputDispatchReceipt::TimedKey),
            InputRequest::KeyPulse { key, target_hwnd } => self
                .dispatch_key_pulse(key, target_hwnd)
                .map(InputDispatchReceipt::KeyPulse),
            InputRequest::MousePulse { owner, target_hwnd } => self
                .dispatch_mouse_pulse(owner, target_hwnd)
                .map(InputDispatchReceipt::MousePulse),
        }
    }

    fn release_mouse(&mut self) {
        self.cancel_game_hold_kind(true);
        if !self.release_button_now() {
            if let Some(claim) = self.button_release.current() {
                let _ = self.schedule_button_release(claim, __keyboard_release_retry);
            }
        }
        if let Some(claim) = self.primary_release.local_current() {
            let _ = self.release_primary_claim(claim);
        }
    }

    fn release_keyboard(&mut self) {
        self.cancel_game_hold_kind(false);
        if !self.release_keyboard_now() {
            let _ = self.retry_keyboard_release();
        }
    }

    fn take_error(&mut self) -> Option<String> {
        self.release_error.lock().ok()?.take()
    }
}

impl Drop for WindowsInput {
    fn drop(&mut self) {
        self.release_replay();
        while !self.replay_keys.is_empty() || self.replay_buttons != 0 {
            thread::sleep(__keyboard_release_retry);
            self.release_replay();
        }
        self.release_mouse();
        self.release_keyboard();
        let _ = self.release_sender.send(ReleaseCommand::Stop);
        if let Some(worker) = self.release_worker.take() {
            let _ = worker.join();
        }
        let release_error = Arc::clone(&self.release_error);
        self.drain_owned_after_worker_with(
            |input| release_input(input, &release_error),
            |input| send_count(&[input]) == 1,
        );
    }
}

impl WindowsInput {
    fn drain_owned_after_worker_with(
        &mut self,
        mut release_held: impl FnMut(INPUT) -> bool,
        mut release_primary: impl FnMut(INPUT) -> bool,
    ) {
        loop {
            let mut pending = false;
            if let Some(token) = self.held_input.token() {
                self.held_input.resume_after_worker(token);
                pending |= self
                    .held_input
                    .release_with(token, true, &self.primary_release, &mut release_held)
                    .is_some();
            }
            if let Some(claim) = self.primary_release.local_current() {
                self.primary_release.finish_release(claim, false);
                let _ = self.release_primary_claim_once_with(claim, &mut release_primary);
                pending |= self.primary_release.local_current().is_some();
            }
            if self.button_release.current().is_some() {
                pending |= !self.release_button_now();
            }
            if self.keyboard_release.current().is_some() {
                pending |= !self.release_keyboard_now();
            }
            if !pending {
                break;
            }
            if self.held_input.token().is_some()
                || self.primary_release.local_current().is_some()
                || self.button_release.current().is_some()
                || self.keyboard_release.current().is_some()
            {
                thread::sleep(__keyboard_release_retry);
            }
        }
    }
}

fn mouse_button_input(released: bool) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: if released {
                    MOUSEEVENTF_LEFTUP
                } else {
                    MOUSEEVENTF_LEFTDOWN
                },
                dwExtraInfo: __synthetic_mouse_marker,
                ..Default::default()
            },
        },
    }
}

fn primary_down_gate(held_left: bool, replay_left: bool) -> Result<(), PrimaryAcquireOutcome> {
    if held_left || replay_left {
        Err(PrimaryAcquireOutcome::Held)
    } else {
        Ok(())
    }
}

fn claim_primary(
    release: &PrimaryRelease,
    owner: PrimaryInputOwner,
    held_left: bool,
    replay_left: bool,
) -> PrimaryAcquireOutcome {
    if primary_down_gate(held_left, replay_left).is_err() {
        return PrimaryAcquireOutcome::Held;
    }
    release.claim(owner)
}

#[cfg(test)]
fn replay_left_down_gate(primary_busy: bool) -> Result<(), &'static str> {
    if primary_busy {
        Err("primary mouse input is already held")
    } else {
        Ok(())
    }
}

fn send_count(inputs: &[INPUT]) -> u32 {
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) }
}

fn send_count_authorized(inputs: &[INPUT], permit: &CorePermit) -> Result<u32, String> {
    permit
        .run_if_valid(CoreCapability::Input, || send_count(inputs))
        .ok_or_else(|| "authentication expired before input dispatch".to_string())
}

#[cfg(test)]
#[path = "platform_input/platform_input_tests.rs"]
mod tests;
