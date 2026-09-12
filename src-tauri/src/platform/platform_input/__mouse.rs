use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::mouse_release::MouseClaim;
use super::release::{record_error, release_input};
use super::{
    __keyboard_release_retry, __synthetic_mouse_marker, InputRequest, MouseButton, ReleaseCommand,
    TimedMouseReceipt, WindowsInput, physical_key, send_count_authorized,
};

pub(crate) fn bound_input(
    key: u16,
    release_ms: u16,
    target_hwnd: usize,
    owner: super::PrimaryInputOwner,
) -> Result<InputRequest, String> {
    if key == 0 || release_ms == 0 || target_hwnd == 0 {
        return Err("game input target or binding is unavailable".to_string());
    }
    Ok(match MouseButton::from_key(key) {
        Some(button) => InputRequest::TimedMouse {
            owner,
            button,
            release_ms,
            target_hwnd,
        },
        None => InputRequest::TimedKey {
            key: physical_key(key)?,
            release_ms,
            target_hwnd,
        },
    })
}

pub(super) fn mouse_gate(
    target_hwnd: usize,
    foreground_hwnd: usize,
    pressed: bool,
) -> Result<(), &'static str> {
    match () {
        _ if target_hwnd == 0 => Err("mouse input target is unavailable"),
        _ if target_hwnd != foreground_hwnd => Err("mouse input target is not foreground"),
        _ if pressed => Err("mouse input button is already pressed"),
        _ => Ok(()),
    }
}

pub(super) fn check_mouse(button: MouseButton, target_hwnd: usize) -> bool {
    // these calls only read foreground and button state.
    let foreground = unsafe { GetForegroundWindow() }.0 as usize;
    let pressed = unsafe { GetAsyncKeyState(button as i32) } < 0;
    mouse_gate(target_hwnd, foreground, pressed).is_ok()
}

pub(super) fn button_input(button: MouseButton, released: bool) -> INPUT {
    let (down, up, data) = match button {
        MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        MouseButton::Back => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
        MouseButton::Forward => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
    };
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                mouseData: data,
                dwFlags: if released { up } else { down },
                dwExtraInfo: __synthetic_mouse_marker,
                ..Default::default()
            },
        },
    }
}

impl WindowsInput {
    pub(super) fn dispatch_timed_mouse(
        &mut self,
        owner: super::PrimaryInputOwner,
        button: MouseButton,
        release_ms: u16,
        target_hwnd: usize,
    ) -> Result<TimedMouseReceipt, String> {
        if release_ms == 0 || target_hwnd == 0 {
            return Err("mouse input target or hold is unavailable".to_string());
        }
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let mut receipt = TimedMouseReceipt {
            sequence: self.sequence,
            down_sent: false,
            release_ms,
            button,
            target_hwnd,
            primary_acquisition: None,
        };
        self.require_keyboard_release_worker()?;
        if button == MouseButton::Left {
            let click = self.dispatch_timed_click(owner, release_ms, Some(target_hwnd))?;
            receipt.sequence = click.sequence;
            receipt.down_sent = click.down_sent;
            receipt.primary_acquisition = Some(click.acquisition);
            return Ok(receipt);
        }
        if self.held_input.owns_button(button) || !check_mouse(button, target_hwnd) {
            return Ok(receipt);
        }
        let Some(claim) = self.button_release.claim(button, self.sequence) else {
            return Ok(receipt);
        };
        let permit = match self.permit() {
            Ok(permit) => permit,
            Err(error) => {
                self.button_release.abandon(claim);
                return Err(error);
            }
        };
        if !check_mouse(button, target_hwnd) {
            self.button_release.abandon(claim);
            return Ok(receipt);
        }
        match send_count_authorized(&[button_input(button, false)], &permit) {
            Ok(1) => {}
            result => {
                self.button_release.abandon(claim);
                return Err(result
                    .err()
                    .unwrap_or_else(|| "SendInput transferred 0/1 mouse down events".to_string()));
            }
        }
        if let Err(error) =
            self.schedule_button_release(claim, Duration::from_millis(u64::from(release_ms)))
        {
            if !self.release_button_now() {
                let _ = self.schedule_button_release(claim, __keyboard_release_retry);
            }
            return Err(error);
        }
        receipt.down_sent = true;
        Ok(receipt)
    }

    pub(super) fn schedule_button_release(
        &self,
        claim: MouseClaim,
        hold: Duration,
    ) -> Result<(), String> {
        if self
            .release_sender
            .send(ReleaseCommand::Button {
                claim,
                deadline: Instant::now() + hold,
            })
            .is_ok()
        {
            return Ok(());
        }
        let error = "mouse release could not be scheduled";
        record_error(&self.release_error, error);
        Err(error.to_string())
    }

    pub(super) fn release_button_now(&self) -> bool {
        let Some(claim) = self.button_release.current() else {
            return true;
        };
        if !self.button_release.begin_release(claim) {
            return false;
        }
        let released = release_input(button_input(claim.button, true), &self.release_error);
        self.button_release.finish_release(claim, released);
        released
    }
}
