use super::*;

#[derive(Clone, Copy, Debug)]
pub struct InputReceipt {
    pub sequence: u64,
    pub requested: u32,
    pub sent: u32,
    pub started_at_ms: u64,
    pub completed_at_ms: u64,
    pub dispatch_ms: f32,
    pub partial: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct SpamReceipt {
    pub sequence: u64,
    pub requested_pulses: u32,
    pub completed_pulses: u32,
    pub requested_events: u32,
    pub sent_events: u32,
    pub dispatch_ms: f32,
    pub emergency_release: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct TimedClickReceipt {
    pub sequence: u64,
    pub down_sent: bool,
    pub release_ms: u16,
}

pub const __SYNTHETIC_MOUSE_MARKER: usize = 0x4641_544F_4D49_4302;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    External2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputRequest {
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
    Parry {
        mode: InputMode,
        parry_type: ParryType,
        key: u16,
    },
    Spam {
        mode: InputMode,
        parry_type: ParryType,
        key: u16,
        pulses: u32,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum InputDispatchReceipt {
    MouseMoved,
    MouseButton(bool),
    TimedClick(TimedClickReceipt),
    Parry(InputReceipt),
    Spam(SpamReceipt),
}
