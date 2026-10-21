use super::*;

impl InputSink for WindowsInput {
    fn send_checked(
        &mut self,
        request: InputRequest,
        valid: &dyn Fn() -> bool,
    ) -> Result<Option<InputDispatchReceipt>, String> {

        if input_blocked() || !valid() {
            return Ok(None);
        }
        match request {

            InputRequest::KeyPulse { key, target_hwnd } => self
                .dispatch_key_pulse_checked(key, target_hwnd, valid)
                .map(|receipt| receipt.map(InputDispatchReceipt::KeyPulse)),
            _ => self.send_input(request).map(Some),

        }

    }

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
            InputRequest::TimedMouse { owner, button, release_ms, target_hwnd } => self
                .dispatch_timed_mouse(owner, button, release_ms, target_hwnd)
                .map(InputDispatchReceipt::TimedMouse),
            InputRequest::TimedKey { key, release_ms, target_hwnd } => self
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
                let _ = self.schedule_button_release(claim, release_retry);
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
