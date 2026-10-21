use std::time::Duration;

use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::keyboard::{keyboard_input, physical_key_is_down};
use super::{
    KeyPulseReceipt, MouseButton, MousePulseReceipt, PhysicalKey, PrimaryAcquireOutcome, PrimaryClaim,
    PrimaryInputOwner, TimedKeyReceipt, WindowsInput, send_count_authorized,
};

pub(super) fn key_pulse_gate(
    key: PhysicalKey,
    target_hwnd: usize,
    foreground_hwnd: usize,
    physical_key_down: bool,
) -> Result<(), &'static str> {

    match () {

        _ if key.scan_code == 0 || target_hwnd == 0 => Err("keyboard input target is unavailable"),
        _ if foreground_hwnd != target_hwnd => Err("keyboard input target is not foreground"),
        _ if physical_key_down => Err("keyboard input key is already physically pressed"),
        _ => Ok(()),

    }

}

fn check_key_pulse(key: PhysicalKey, target_hwnd: usize) -> Result<(), String> {

    let foreground_hwnd = unsafe { GetForegroundWindow() }.0 as usize;
    let physical_key_down = physical_key_is_down(key)?;

    key_pulse_gate(key, target_hwnd, foreground_hwnd, physical_key_down).map_err(str::to_string)?;
    if !super::target_input_ready(target_hwnd) {
        return Err("keyboard input cursor is outside the target".to_string());
    }
    Ok(())

}

impl WindowsInput {
    pub(super) fn dispatch_mouse_pulse(
        &mut self,
        owner: PrimaryInputOwner,
        target_hwnd: usize,
    ) -> Result<MousePulseReceipt, String> {

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let pending = MousePulseReceipt {
            sequence: self.sequence,
            complete: false,
            target_hwnd,
            acquisition: PrimaryAcquireOutcome::Unowned,
        };
        let acquisition = self.claim_primary(owner);
        let pending = MousePulseReceipt { acquisition, ..pending };
        let PrimaryAcquireOutcome::Acquired(token) = acquisition else {
            return Ok(pending);
        };

        let claim = PrimaryClaim { owner: token.owner, generation: token.generation };
        if !super::mouse::check_mouse(MouseButton::Left, target_hwnd) {

            self.primary_release.abandon(claim);
            return Err("mouse input target is unavailable or button is already pressed".to_string());

        }
        let permit = match self.permit() {

            Ok(permit) => permit,
            Err(error) => {

                self.primary_release.abandon(claim);
                return Err(error);

            }

        };

        if !super::mouse::check_mouse(MouseButton::Left, target_hwnd) {

            self.primary_release.abandon(claim);
            return Err("mouse input target changed before dispatch".to_string());

        }

        let inputs = [
            super::mouse::button_input(MouseButton::Left, false),
            super::mouse::button_input(MouseButton::Left, true),
        ];
        let sent = match send_count_authorized(&inputs, &permit) {

            Ok(sent) => sent,
            Err(error) => {

                self.primary_release.abandon(claim);
                return Err(error);

            }

        };

        if sent == 2 {

            if self.primary_release.begin_release(claim).is_err() {
                return Err("mouse pulse claim changed after dispatch".to_string());
            }
            self.primary_release.finish_release(claim, true);
            return Ok(MousePulseReceipt { complete: true, ..pending });

        }

        if sent == 1 {

            let released = self.release_primary_claim(claim);
            return Err(format!(
                "SendInput transferred 1/2 mouse pulse events; emergency mouse-up {}",
                if matches!(released, Ok(super::PrimaryReleaseOutcome::Released)) {
                    "completed"
                } else {
                    "failed"
                }
            ));

        }
        self.primary_release.abandon(claim);
        Err(format!("SendInput transferred {sent}/2 mouse pulse events"))

    }

    pub(super) fn dispatch_timed_key(
        &mut self,
        key: PhysicalKey,
        release_ms: u16,
        target_hwnd: usize,
    ) -> Result<TimedKeyReceipt, String> {

        if key.scan_code == 0 || release_ms == 0 || target_hwnd == 0 {
            return Err("keyboard input target is unavailable".to_string());
        }
        if self.held_input.owns_key(key) {
            return Ok(TimedKeyReceipt {
                sequence: self.sequence,
                down_sent: false,
                release_ms,
                key,
                target_hwnd,
            });
        }
        check_key_pulse(key, target_hwnd)?;
        self.require_keyboard_release_worker()?;

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let Some(claim) = self.keyboard_release.claim(key, self.sequence) else {
            return Ok(TimedKeyReceipt {
                sequence: self.sequence,
                down_sent: false,
                release_ms,
                key,
                target_hwnd,
            });
        };

        let permit = match self.permit() {

            Ok(permit) => permit,
            Err(error) => {

                self.keyboard_release.abandon(claim);
                return Err(error);

            }

        };

        if let Err(error) = check_key_pulse(key, target_hwnd) {

            self.keyboard_release.abandon(claim);
            return Err(error);

        }

        let sent = match send_count_authorized(&[keyboard_input(key, false)], &permit) {

            Ok(sent) => sent,
            Err(error) => {

                self.keyboard_release.abandon(claim);
                return Err(error);

            }

        };

        if sent != 1 {

            self.keyboard_release.abandon(claim);
            return Err("SendInput transferred 0/1 timed keyboard down events".to_string());

        }

        if let Err(error) = self.schedule_keyboard_release(claim, Duration::from_millis(u64::from(release_ms))) {

            if !self.release_keyboard_now() {
                if let Err(retry_error) = self.retry_keyboard_release() {
                    return Err(format!("{error}; {retry_error}"));
                }
            }
            return Err(error);

        }

        Ok(TimedKeyReceipt {
            sequence: self.sequence,
            down_sent: true,
            release_ms,
            key,
            target_hwnd,
        })

    }

    pub(super) fn dispatch_key_pulse(
        &mut self,
        key: PhysicalKey,
        target_hwnd: usize,
    ) -> Result<KeyPulseReceipt, String> {

        self.dispatch_key_pulse_checked(key, target_hwnd, &|| true)?
            .ok_or_else(|| "keyboard input context changed before insertion".to_string())

    }

    pub(super) fn dispatch_key_pulse_checked(
        &mut self,
        key: PhysicalKey,
        target_hwnd: usize,
        valid: &dyn Fn() -> bool,
    ) -> Result<Option<KeyPulseReceipt>, String> {

        if !valid() {
            return Ok(None);
        }
        if self.held_input.owns_key(key) {
            return Ok(Some(KeyPulseReceipt { sequence: self.sequence, complete: false, key, target_hwnd }));
        }
        check_key_pulse(key, target_hwnd)?;
        self.require_keyboard_release_worker()?;

        self.sequence = self.sequence.wrapping_add(1).max(1);
        let Some(claim) = self.keyboard_release.claim(key, self.sequence) else {
            return Ok(Some(KeyPulseReceipt { sequence: self.sequence, complete: false, key, target_hwnd }));
        };

        let permit = match self.permit() {

            Ok(permit) => permit,
            Err(error) => {

                self.keyboard_release.abandon(claim);
                return Err(error);

            }

        };

        if let Err(error) = check_key_pulse(key, target_hwnd) {

            self.keyboard_release.abandon(claim);
            return Err(error);

        }

        let inputs = [keyboard_input(key, false), keyboard_input(key, true)];
        if super::input_blocked() || !valid() {

            self.keyboard_release.abandon(claim);
            return Ok(None);

        }

        let sent = match send_count_authorized(&inputs, &permit) {

            Ok(sent) => sent,
            Err(error) => {

                self.keyboard_release.abandon(claim);
                return Err(error);

            }

        };

        if sent == 2 {

            self.keyboard_release.abandon(claim);
            return Ok(Some(KeyPulseReceipt { sequence: self.sequence, complete: true, key, target_hwnd }));

        }

        if sent == 1 {

            let released = self.release_keyboard_now();
            if !released {
                if let Err(retry_error) = self.retry_keyboard_release() {
                    return Err(format!(
                        "SendInput transferred 1/2 key pulse events; emergency key-up failed; {retry_error}"
                    ));
                }
            }
            return Err(format!(
                "SendInput transferred 1/2 key pulse events; emergency key-up {}",
                if released { "completed" } else { "failed" }
            ));

        }

        self.keyboard_release.abandon(claim);
        Err(format!("SendInput transferred {sent}/2 key pulse events"))

    }
}
