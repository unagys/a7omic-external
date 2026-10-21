#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum InputRequest {
    MoveMouse {
        x: i32,
        y: i32,
    },
    MouseButton {
        owner: PrimaryInputOwner,
        pressed: bool,
    },
    TimedClick {
        owner: PrimaryInputOwner,
        release_ms: u16,
    },
    TimedMouse {
        owner: PrimaryInputOwner,
        button: MouseButton,
        release_ms: u16,
        target_hwnd: usize,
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
    MousePulse {
        owner: PrimaryInputOwner,
        target_hwnd: usize,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum PrimaryInputOwner {
    Legacy = 1,
    V2 = 2,
    GameRuntime = 3,
    SessionTools = 4,
    MousePulse = 5,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PrimaryClaimToken {
    pub(crate) owner: PrimaryInputOwner,
    pub(crate) generation: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PrimaryAcquireOutcome {
    Acquired(PrimaryClaimToken),
    Busy(PrimaryClaimToken),
    InFlight(PrimaryClaimToken),
    Held,
    #[default]
    Unowned,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PrimaryReleaseOutcome {
    Released,
    Pending,
    Vacant,
    Foreign(PrimaryClaimToken),
    Unowned,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MouseButtonReceipt {
    pub(crate) owner: PrimaryInputOwner,
    pub(crate) pressed: bool,
    pub(crate) applied: bool,
    pub(crate) acquisition: Option<PrimaryAcquireOutcome>,
    pub(crate) release: Option<PrimaryReleaseOutcome>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(crate) enum MouseButton {
    Left = 1,
    Right = 2,
    Middle = 4,
    Back = 5,
    Forward = 6,
}

impl MouseButton {
    pub(crate) fn from_key(key: u16) -> Option<Self> {

        match key {

            0x01 => Some(Self::Left),
            0x02 => Some(Self::Right),
            0x04 => Some(Self::Middle),
            0x05 => Some(Self::Back),
            0x06 => Some(Self::Forward),
            _ => None,

        }

    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PhysicalKey {
    pub(crate) scan_code: u16,
    pub(crate) extended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RecordedInput {
    Key { key: PhysicalKey, pressed: bool },
    Button { button: u8, pressed: bool },
    Move { x: i32, y: i32 },
    Wheel { delta: i16, horizontal: bool },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TimedClickReceipt {
    pub(crate) sequence: u64,
    pub(crate) down_sent: bool,
    pub(crate) release_ms: u16,
    pub(crate) acquisition: PrimaryAcquireOutcome,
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
pub(crate) struct TimedMouseReceipt {
    pub(crate) sequence: u64,
    pub(crate) down_sent: bool,
    pub(crate) release_ms: u16,
    pub(crate) button: MouseButton,
    pub(crate) target_hwnd: usize,
    pub(crate) primary_acquisition: Option<PrimaryAcquireOutcome>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KeyPulseReceipt {
    pub(crate) sequence: u64,
    pub(crate) complete: bool,
    pub(crate) key: PhysicalKey,
    pub(crate) target_hwnd: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MousePulseReceipt {
    pub(crate) sequence: u64,
    pub(crate) complete: bool,
    pub(crate) target_hwnd: usize,
    pub(crate) acquisition: PrimaryAcquireOutcome,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum InputDispatchReceipt {
    MouseMoved,
    MouseButton(MouseButtonReceipt),
    TimedClick(TimedClickReceipt),
    TimedMouse(TimedMouseReceipt),
    TimedKey(TimedKeyReceipt),
    KeyPulse(KeyPulseReceipt),
    MousePulse(MousePulseReceipt),
}

pub(crate) trait InputSink {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String>;

    fn send_checked(
        &mut self,
        request: InputRequest,
        valid: &dyn Fn() -> bool,
    ) -> Result<Option<InputDispatchReceipt>, String> {

        if !valid() {
            return Ok(None);
        }

        self.send_input(request).map(Some)

    }

    fn release_mouse(&mut self) {}

    fn release_keyboard(&mut self) {}

    fn take_error(&mut self) -> Option<String> {

        None

    }
}
