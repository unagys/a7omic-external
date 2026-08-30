#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum InputRequest {
    MoveMouse {
        x: i32,
        y: i32,
    },
    MouseButton {
        pressed: bool,
    },
    TimedClick {
        release_ms: u16,
    },
    TimedKey {
        key: PhysicalKey,
        release_ms: u16,
        target_hwnd: usize,
    },
    KeyPulse {
        key: PhysicalKey,
        target_hwnd: usize,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PhysicalKey {
    pub(crate) scan_code: u16,
    pub(crate) extended: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TimedClickReceipt {
    pub(crate) sequence: u64,
    pub(crate) down_sent: bool,
    pub(crate) release_ms: u16,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TimedKeyReceipt {
    pub(crate) sequence: u64,
    pub(crate) down_sent: bool,
    pub(crate) release_ms: u16,
    pub(crate) key: PhysicalKey,
    pub(crate) target_hwnd: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KeyPulseReceipt {
    pub(crate) sequence: u64,
    pub(crate) complete: bool,
    pub(crate) key: PhysicalKey,
    pub(crate) target_hwnd: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum InputDispatchReceipt {
    MouseMoved,
    MouseButton(bool),
    TimedClick(TimedClickReceipt),
    TimedKey(TimedKeyReceipt),
    KeyPulse(KeyPulseReceipt),
}

pub(crate) trait InputSink {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String>;

    fn release_mouse(&mut self) {}

    fn release_keyboard(&mut self) {}

    fn take_error(&mut self) -> Option<String> {
        None
    }
}
