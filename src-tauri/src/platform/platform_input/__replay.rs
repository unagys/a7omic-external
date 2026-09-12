use super::keyboard::{keyboard_input, physical_key_is_down};
use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetCursorPos};

impl WindowsInput {
    pub(crate) fn replay(&mut self, event: RecordedInput, target: usize) -> Result<(), String> {
        let release = matches!(
            event,
            RecordedInput::Key { pressed: false, .. }
                | RecordedInput::Button { pressed: false, .. }
        );
        replay_target_gate(
            input_blocked(),
            unsafe { GetForegroundWindow() }.0 as usize,
            target,
            release,
        )?;
        let mut left_blocker = None;
        match event {
            RecordedInput::Key { key, pressed: true } if !self.replay_keys.contains(&key) => {
                if self.replay_keys.len() >= 32 || physical_key_is_down(key)? {
                    return Err(
                        "macro key is already held or the chord limit was reached".to_string()
                    );
                }
            }
            RecordedInput::Key {
                key,
                pressed: false,
            } if !self.replay_keys.contains(&key) => {
                return Ok(());
            }
            RecordedInput::Button { button, pressed } => {
                let virtual_key = *[1, 2, 4, 5, 6]
                    .get(usize::from(button))
                    .ok_or_else(|| "invalid macro mouse button".to_string())?;
                let owned = self.replay_buttons & (1 << button) != 0;
                if button == 0 && pressed && owned {
                    return Ok(());
                }
                if button == 0 && pressed {
                    let Some(claim) = self
                        .primary_release
                        .claim_blocker(PrimaryBlocker::MacroReplay)
                    else {
                        return Err("primary mouse input is already held".to_string());
                    };
                    left_blocker = Some(claim);
                }
                if button == 0 && !pressed {
                    let claim = self
                        .primary_release
                        .local_blocker()
                        .filter(|claim| claim.blocker == PrimaryBlocker::MacroReplay);
                    if !claim.is_some_and(|claim| self.primary_release.owns_blocker(claim)) {
                        if let Some(claim) = claim {
                            self.primary_release.finish_blocker(claim);
                        }
                        self.replay_buttons &= !1;
                        return Ok(());
                    }
                }
                if pressed && !owned && unsafe { GetAsyncKeyState(virtual_key) } < 0 {
                    if let Some(claim) = left_blocker {
                        self.primary_release.abandon_blocker(claim);
                    }
                    return Err("macro mouse button is already held".to_string());
                }
                if !pressed && !owned {
                    return Ok(());
                }
            }
            _ => {}
        }
        let permit = match self.permit() {
            Ok(permit) => permit,
            Err(error) => {
                if let Some(claim) = left_blocker {
                    self.primary_release.abandon_blocker(claim);
                }
                return Err(error);
            }
        };
        let input = match replay_input(event) {
            Ok(input) => input,
            Err(error) => {
                if let Some(claim) = left_blocker {
                    self.primary_release.abandon_blocker(claim);
                }
                return Err(error);
            }
        };
        let sent = match send_count_authorized(&[input], &permit) {
            Ok(sent) => sent,
            Err(error) => {
                if let Some(claim) = left_blocker {
                    self.primary_release.abandon_blocker(claim);
                }
                return Err(error);
            }
        };
        if sent != 1 {
            if let Some(claim) = left_blocker {
                self.primary_release.abandon_blocker(claim);
            }
            return Err("SendInput transferred 0/1 macro events".to_string());
        }
        match event {
            RecordedInput::Key { key, pressed: true } => {
                if !self.replay_keys.contains(&key) {
                    self.replay_keys.push(key);
                }
            }
            RecordedInput::Key {
                key,
                pressed: false,
            } => self.replay_keys.retain(|held| *held != key),
            RecordedInput::Button {
                button,
                pressed: true,
            } => self.replay_buttons |= 1 << button,
            RecordedInput::Button {
                button,
                pressed: false,
            } => {
                self.replay_buttons &= !(1 << button);
                if button == 0
                    && let Some(claim) = self
                        .primary_release
                        .local_blocker()
                        .filter(|claim| claim.blocker == PrimaryBlocker::MacroReplay)
                {
                    self.primary_release.finish_blocker(claim);
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn move_cursor_absolute(&self, x: i32, y: i32, target: usize) -> Result<(), String> {
        if input_blocked() {
            return Err("mouse input is paused while focus or text input is captured".to_string());
        }
        if target == 0 || unsafe { GetForegroundWindow() }.0 as usize != target {
            return Err("mouse input target is not foreground".to_string());
        }
        let permit = self.permit()?;
        permit
            .run_if_valid(CoreCapability::Input, || {
                if unsafe { GetForegroundWindow() }.0 as usize != target {
                    return Err("mouse input target lost focus".to_string());
                }
                unsafe { SetCursorPos(x, y) }.map_err(|error| error.to_string())
            })
            .ok_or_else(|| "authentication expired before input dispatch".to_string())?
    }

    pub(super) fn release_replay(&mut self) {
        let error = Arc::clone(&self.release_error);
        self.release_replay_with(|input| release_input(input, &error));
    }

    pub(super) fn release_replay_with(&mut self, mut release: impl FnMut(INPUT) -> bool) {
        self.replay_keys
            .retain(|key| !release(keyboard_input(*key, true)));
        for button in 0..5 {
            if self.replay_buttons & (1 << button) != 0 {
                if button == 0 {
                    let claim = self
                        .primary_release
                        .local_blocker()
                        .filter(|claim| claim.blocker == PrimaryBlocker::MacroReplay);
                    if !claim.is_some_and(|claim| self.primary_release.owns_blocker(claim)) {
                        if let Some(claim) = claim {
                            self.primary_release.finish_blocker(claim);
                        }
                        self.replay_buttons &= !1;
                        continue;
                    }
                }
                let event = RecordedInput::Button {
                    button,
                    pressed: false,
                };
                if replay_input(event).is_ok_and(&mut release) {
                    self.replay_buttons &= !(1 << button);
                    if button == 0
                        && let Some(claim) = self
                            .primary_release
                            .local_blocker()
                            .filter(|claim| claim.blocker == PrimaryBlocker::MacroReplay)
                    {
                        self.primary_release.finish_blocker(claim);
                    }
                }
            }
        }
    }
}

fn replay_target_gate(
    blocked: bool,
    foreground: usize,
    target: usize,
    release: bool,
) -> Result<(), String> {
    if blocked && !release {
        return Err("macro playback paused for text input or focus loss".to_string());
    }
    if target == 0 || (!release && foreground != target) {
        return Err("macro target lost focus".to_string());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_releases_ignore_focus_and_capture_gates() {
        assert!(replay_target_gate(true, 0x11, 0x22, true).is_ok());
        assert!(replay_target_gate(false, 0x11, 0x22, true).is_ok());
        assert!(replay_target_gate(true, 0x22, 0x22, false).is_err());
        assert!(replay_target_gate(false, 0x11, 0x22, false).is_err());
        assert!(replay_target_gate(false, 0x22, 0, true).is_err());
    }
}

fn replay_input(event: RecordedInput) -> Result<INPUT, String> {
    if let RecordedInput::Key { key, pressed } = event {
        return Ok(keyboard_input(key, !pressed));
    }
    let mut mouse = MOUSEINPUT {
        dwExtraInfo: __synthetic_mouse_marker,
        ..Default::default()
    };
    match event {
        RecordedInput::Move { x, y } => {
            mouse.dx = x;
            mouse.dy = y;
            mouse.dwFlags = MOUSEEVENTF_MOVE;
        }
        RecordedInput::Button { button, pressed } => {
            mouse.dwFlags = match (button, pressed) {
                (0, true) => MOUSEEVENTF_LEFTDOWN,
                (0, false) => MOUSEEVENTF_LEFTUP,
                (1, true) => MOUSEEVENTF_RIGHTDOWN,
                (1, false) => MOUSEEVENTF_RIGHTUP,
                (2, true) => MOUSEEVENTF_MIDDLEDOWN,
                (2, false) => MOUSEEVENTF_MIDDLEUP,
                (3..=4, true) => MOUSEEVENTF_XDOWN,
                (3..=4, false) => MOUSEEVENTF_XUP,
                _ => return Err("invalid macro mouse button".to_string()),
            };
            if button >= 3 {
                mouse.mouseData = u32::from(button - 2);
            }
        }
        RecordedInput::Wheel { delta, horizontal } => {
            mouse.dwFlags = if horizontal {
                MOUSEEVENTF_HWHEEL
            } else {
                MOUSEEVENTF_WHEEL
            };
            mouse.mouseData = i32::from(delta) as u32;
        }
        RecordedInput::Key { .. } => unreachable!(),
    }
    Ok(INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: mouse },
    })
}
