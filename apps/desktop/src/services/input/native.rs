use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

#[cfg(test)]
std::thread_local! {
    pub(super) static input_constructions: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Default for WindowsInput {
    fn default() -> Self {

        Self::with_auth(AuthService::new(AuthControl::default()))

    }
}

#[derive(Clone, Default)]
pub(super) struct InputEvents {
    #[cfg(test)]
    pub(super) send: Option<Arc<dyn Fn(&[INPUT]) -> u32 + Send + Sync>>,
    guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    history: Arc<parking_lot::Mutex<InputHistory>>,
    history_dropped: Arc<AtomicU64>,
}

impl InputEvents {
    pub(super) fn send(&self, inputs: &[INPUT], sequence: u64) -> u32 {

        let started = Instant::now();
        let wall_ms = unix_ms();

        #[cfg(test)]
        let sent = self.send.as_ref().map_or_else(|| send_count(inputs), |send| send(inputs));
        #[cfg(not(test))]
        let sent = send_count(inputs);
        let completed = Instant::now();

        if let Some(mut history) = self.history.try_lock() {
            history.record(inputs, sent, sequence, started, completed, wall_ms);
        } else {
            self.history_dropped.fetch_add(1, Ordering::Relaxed);
        }

        sent

    }
}

impl WindowsInput {
    #[cfg(test)]
    pub(crate) fn construction_count() -> usize {

        input_constructions.with(std::cell::Cell::get)

    }

    pub(super) fn dispatch_mouse_move(&mut self, x: i32, y: i32) -> Result<(), String> {

        let input = mouse_move_input(x, y);
        let permit = self.permit()?;
        let sent = send_count_authorized(&[input], &permit, &self.events, self.sequence)?;

        (sent == 1).then_some(()).ok_or_else(|| "SendInput transferred 0/1 mouse events".to_string())

    }

    pub(super) fn dispatch_mouse_button(&mut self, pressed: bool) -> Result<(), String> {

        let permit = self.permit()?;
        let mut held = self.releases.held.lock();

        if pressed == held.mouse.is_some() {
            return Ok(());
        }

        let sent = send_count_authorized(&[mouse_button_input(!pressed)], &permit, &self.events, self.sequence)?;
        if sent != 1 {
            return Err(format!(
                "SendInput transferred {sent}/1 mouse button events"
            ));
        }

        held.mouse = pressed.then_some(HeldInput { sequence: self.sequence, scan: 0, release_at: None });
        drop(held);
        self.wake_releases()?;

        Ok(())

    }
}

impl Drop for WindowsInput {
    fn drop(&mut self) {

        {

            let mut held = self.releases.held.lock();
            held.release_all(&self.release_error, &self.events);
            held.stopped = true;

        }

        let woke = self.wake_releases().is_ok();
        if let Some(worker) = self.release_worker.take()
            && woke
        {
            let _ = worker.join();
        }

    }
}

impl InputSink for WindowsInput {
    fn send_guarded(
        &mut self,
        request: InputRequest,
        guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<InputDispatchReceipt, String> {

        self.events.guard = input_guard(&request, guard, || {

            let target = unsafe { GetForegroundWindow() }.0 as usize;
            Arc::new(move || crate::services::input::output::target_input_ready(target))

        });
        let result = if self.events.guard.as_ref().is_none_or(|guard| guard()) {
            self.send_input(request)
        } else {
            Ok(InputDispatchReceipt::Cancelled)
        };
        let cancelled = matches!(result, Ok(InputDispatchReceipt::Cancelled))
            || self.events.guard.as_ref().is_some_and(|guard| !guard());
        self.events.guard = None;
        if cancelled || result.is_err() {

            // cleanup must remain available after focus or authorization is revoked.
            self.releases.held.lock().release_all(&self.release_error, &self.events);
            let _ = self.wake_releases();
            if cancelled {
                return Ok(InputDispatchReceipt::Cancelled);
            }

        }
        result

    }

    fn diagnostics(&mut self) -> InputDiagnostics {

        let mut diagnostics = self.events.history.lock().drain();
        diagnostics.dropped += self.events.history_dropped.load(Ordering::Relaxed);

        if let Some(held) = self.releases.held.try_lock() {

            diagnostics.ownership_known = true;
            diagnostics.keyboard_scan = held.keyboard.map(|key| key.scan);
            diagnostics.mouse_held = held.mouse.is_some() || held.right_mouse.is_some();

        }

        diagnostics

    }

    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {

        match request {

            InputRequest::MoveMouse { x, y } => self
                .dispatch_mouse_move(x, y)
                .map(|_| InputDispatchReceipt::MouseMoved),
            InputRequest::CurvedParry { parry_type, key, x, y, .. } => {
                self.dispatch_curved_press(parry_type, key, x, y)
                    .map(|(receipt, camera_moved)| InputDispatchReceipt::CurvedParry { receipt, camera_moved })
            }
            InputRequest::MouseButton { pressed } => self
                .dispatch_mouse_button(pressed)
                .map(|_| InputDispatchReceipt::MouseButton(pressed)),
            InputRequest::TimedClick { release_ms } => self
                .dispatch_timed_click(release_ms)
                .map(InputDispatchReceipt::TimedClick),
            InputRequest::Parry { parry_type, key, press, .. } => self
                .dispatch_press(press, parry_type, key)
                .map(InputDispatchReceipt::Parry),
            InputRequest::Spam { parry_type, key, pulses, alternate_devices, press, .. } => match press {

                InputPress::NoHold => self.dispatch_spam(InputMode::External2, parry_type, key, pulses, alternate_devices),
                InputPress::Hold(duration) if !alternate_devices => {
                    self.dispatch_spam_hold(parry_type, key, pulses, duration)
                }
                InputPress::Hold(_) => Err("held spam requires one input device".to_string()),

            }
            .map(InputDispatchReceipt::Spam),

        }

    }

    fn release(&mut self, _parry_type: ParryType, _key: u16) {

        self.releases.held.lock().release_all(&self.release_error, &self.events);
        let _ = self.wake_releases();

    }

    fn take_error(&mut self) -> Option<String> {

        self.release_error.lock().ok()?.take()

    }
}

fn input_guard(
    request: &InputRequest,
    guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    pointer: impl FnOnce() -> Arc<dyn Fn() -> bool + Send + Sync>,
) -> Option<Arc<dyn Fn() -> bool + Send + Sync>> {

    if matches!(request,
        InputRequest::Parry { parry_type: ParryType::Keyboard, .. }
        | InputRequest::Spam { parry_type: ParryType::Keyboard, alternate_devices: false, .. }
    ) {
        return guard;
    }

    let pointer = pointer();
    Some(Arc::new(move || guard.as_ref().is_none_or(|guard| guard()) && pointer()))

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
                dwExtraInfo: synthetic_mouse_marker,
                ..Default::default()
            },
        },
    }

}

pub(super) fn right_mouse_input(released: bool) -> INPUT {

    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: if released {
                    MOUSEEVENTF_RIGHTUP
                } else {
                    MOUSEEVENTF_RIGHTDOWN
                },
                ..Default::default()
            },
        },
    }

}

pub(super) fn mouse_move_input(x: i32, y: i32) -> INPUT {

    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: x,
                dy: y,
                dwFlags: MOUSEEVENTF_MOVE,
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
    (scan != 0).then_some(scan).ok_or_else(|| format!("no scan code for virtual key {key}"))

}

pub(super) fn send_count(inputs: &[INPUT]) -> u32 {

    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) }

}

pub(super) fn send_count_authorized(
    inputs: &[INPUT],
    permit: &CorePermit,
    events: &InputEvents,
    sequence: u64,
) -> Result<u32, String> {

    // the guard can read application state, so it must stay outside the auth lock.
    if events.guard.as_ref().is_some_and(|guard| !guard()) {
        return Err("input guard revoked before input dispatch".to_string());
    }
    permit
        .run_if_valid(CoreCapability::Input, || events.send(inputs, sequence))
        .ok_or_else(|| "authentication expired before input dispatch".to_string())

}

pub(super) fn release_input(input: INPUT, sequence: u64, error: &Mutex<Option<String>>, events: &InputEvents) -> bool {

    if events.send(&[input], sequence) == 1 || events.send(&[input], sequence) == 1 {
        return true;
    }
    if let Ok(mut current) = error.lock() {
        *current = Some("SendInput transferred 0/1 release events after two attempts; input remains held".to_string());
    }
    false

}

#[cfg(test)]
#[path = "../../../tests/unit/services/input/native/tests.rs"]
mod tests;
