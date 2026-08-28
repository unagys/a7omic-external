use super::*;

impl Drop for WindowsInput {
    fn drop(&mut self) {
        self.release_generation.fetch_add(1, Ordering::AcqRel);
        if self.mouse_pressed.swap(false, Ordering::AcqRel) {
            release_input(mouse_button_input(true), &self.release_error);
        }
        let _ = self.release_sender.send(ReleaseCommand::Stop);
        if let Some(worker) = self.release_worker.take() {
            let _ = worker.join();
        }
    }
}

impl InputSink for WindowsInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {
        match request {
            InputRequest::MoveMouse { x, y } => self
                .dispatch_mouse_move(x, y)
                .map(|_| InputDispatchReceipt::MouseMoved),
            InputRequest::MouseButton { pressed } => self
                .dispatch_mouse_button(pressed)
                .map(|_| InputDispatchReceipt::MouseButton(pressed)),
            InputRequest::TimedClick { release_ms } => self
                .dispatch_timed_click(release_ms)
                .map(InputDispatchReceipt::TimedClick),
            InputRequest::Parry {
                mode,
                parry_type,
                key,
            } => self
                .dispatch_parry(mode, parry_type, key)
                .map(InputDispatchReceipt::Parry),
            InputRequest::Spam {
                mode,
                parry_type,
                key,
                pulses,
            } => self
                .dispatch_spam(mode, parry_type, key, pulses)
                .map(InputDispatchReceipt::Spam),
        }
    }

    fn release(&mut self, parry_type: ParryType, key: u16) {
        self.release_generation.fetch_add(1, Ordering::AcqRel);
        match parry_type {
            ParryType::Keyboard => {
                let scan = unsafe { MapVirtualKeyW(key as u32, MAPVK_VK_TO_VSC) } as u16;
                if scan != 0 {
                    release_input(keyboard_input(scan, true), &self.release_error);
                }
                self.keyboard_pressed.store(false, Ordering::Release);
            }
            ParryType::Mouse => {
                release_input(mouse_button_input(true), &self.release_error);
                self.mouse_pressed.store(false, Ordering::Release);
            }
        }
    }

    fn take_error(&mut self) -> Option<String> {
        self.release_error.lock().ok()?.take()
    }
}

pub(super) fn keyboard_input(scan: u16, released: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: scan,
                dwFlags: if released {
                    KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP
                } else {
                    KEYEVENTF_SCANCODE
                },
                ..Default::default()
            },
        },
    }
}

pub(super) fn mouse_button_input(released: bool) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: if released {
                    MOUSEEVENTF_LEFTUP
                } else {
                    MOUSEEVENTF_LEFTDOWN
                },
                dwExtraInfo: __SYNTHETIC_MOUSE_MARKER,
                ..Default::default()
            },
        },
    }
}

pub(super) fn input_pair(parry_type: ParryType, key: u16) -> Result<[INPUT; 2], String> {
    Ok(match parry_type {
        ParryType::Keyboard => {
            let scan = scan_code(key)?;
            [keyboard_input(scan, false), keyboard_input(scan, true)]
        }
        ParryType::Mouse => [mouse_button_input(false), mouse_button_input(true)],
    })
}

pub(super) fn scan_code(key: u16) -> Result<u16, String> {
    let scan = unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_VSC) } as u16;
    (scan != 0)
        .then_some(scan)
        .ok_or_else(|| format!("no scan code for virtual key {key}"))
}

pub(super) fn send_count(inputs: &[INPUT]) -> u32 {
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) }
}

pub(super) fn send_count_authorized(inputs: &[INPUT], permit: &CorePermit) -> Result<u32, String> {
    permit
        .run_if_valid(CoreCapability::Input, || send_count(inputs))
        .ok_or_else(|| "authentication expired before input dispatch".to_string())
}

pub(super) fn release_input(input: INPUT, error: &Mutex<Option<String>>) {
    if send_count(&[input]) == 0 {
        if let Ok(mut current) = error.lock() {
            *current = Some("SendInput transferred 0/1 release events".to_string());
        }
        let _ = send_count(&[input]);
    }
}

pub(super) fn wait_for_release(timer: Option<&HighResolutionTimer>) {
    if let Some(timer) = timer {
        timer.wait(__INPUT_HOLD);
    } else {
        thread::sleep(__INPUT_HOLD);
    }
}
