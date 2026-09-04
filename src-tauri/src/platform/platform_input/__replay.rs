use super::keyboard::{keyboard_input, physical_key_is_down};
use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP,
};

impl WindowsInput {
    pub(crate) fn replay(&mut self, event: RecordedInput, target: usize) -> Result<(), String> {
        if input_blocked() {
            return Err("macro playback paused for text input or focus loss".to_string());
        }
        if target == 0 || unsafe { GetForegroundWindow() }.0 as usize != target {
            return Err("macro target lost focus".to_string());
        }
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
                if pressed && !owned && unsafe { GetAsyncKeyState(virtual_key) } < 0 {
                    return Err("macro mouse button is already held".to_string());
                }
                if !pressed && !owned {
                    return Ok(());
                }
            }
            _ => {}
        }
        let permit = self.permit()?;
        let input = replay_input(event)?;
        if send_count_authorized(&[input], &permit)? != 1 {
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
            } => self.replay_buttons &= !(1 << button),
            _ => {}
        }
        Ok(())
    }

    pub(super) fn release_replay(&mut self) {
        self.replay_keys
            .retain(|key| !release_input(keyboard_input(*key, true), &self.release_error));
        for button in 0..5 {
            if self.replay_buttons & (1 << button) != 0 {
                let event = RecordedInput::Button {
                    button,
                    pressed: false,
                };
                if replay_input(event).is_ok_and(|input| release_input(input, &self.release_error))
                {
                    self.replay_buttons &= !(1 << button);
                }
            }
        }
    }
}

fn replay_input(event: RecordedInput) -> Result<INPUT, String> {
    if let RecordedInput::Key { key, pressed } = event {
        return Ok(keyboard_input(key, !pressed));
    }
    let mut mouse = MOUSEINPUT {
        dwExtraInfo: __SYNTHETIC_MOUSE_MARKER,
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
