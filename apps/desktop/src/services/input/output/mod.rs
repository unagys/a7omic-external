use std::mem::size_of;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEINPUT, SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::auth_services::{AuthControl, AuthService, CoreCapability, CorePermit};
mod cursor;
mod dispatch;
mod helpers;
mod input_sink;
mod teardown;
use helpers::*;
mod hold;
#[path = "worker.rs"]
mod input_worker;
mod keyboard;
mod mouse;
mod mouse_release;
mod primary;
mod pulse;
mod release;
mod replay;
mod state;
mod types;

pub(crate) use cursor::{client_position as cursor_position, target_foreground_ready, target_input_ready};
pub(crate) use keyboard::{key_down, physical_key, synthetic_keyboard_marker};
pub(crate) use mouse::bound_input;
use mouse_release::{MouseClaim, MouseRelease};
use primary::{
    PrimaryBlocker, PrimaryClaim, PrimaryRelease, PrimaryState, clear_primary_error, primary_error,
    record_primary_error,
};
use release::{KeyboardClaim, KeyboardRelease, record_error, release_input, release_keyboard_input};
pub(crate) use state::{input_blocked, input_idle_for, set_input_blocked};
pub(crate) use types::*;

#[allow(non_upper_case_globals)]
pub(crate) const synthetic_mouse_marker: usize = 0x4641_544F_4D49_4302;

#[derive(Clone, Copy, Debug)]
enum ReleaseCommand {
    Mouse { deadline: Instant, claim: PrimaryClaim },
    Keyboard { claim: KeyboardClaim, deadline: Instant },
    Button { claim: MouseClaim, deadline: Instant },
    Hold { token: u64, deadline: Instant },
    Stop,
}

#[allow(non_upper_case_globals)]
const release_retry: Duration = Duration::from_millis(8);

pub(crate) struct WindowsInput {
    auth: AuthService,
    release_sender: Sender<ReleaseCommand>,
    release_worker: Option<JoinHandle<()>>,
    release_error: Arc<Mutex<Option<String>>>,
    primary_error: Arc<Mutex<Option<(PrimaryClaim, String)>>>,
    primary_release: PrimaryRelease,
    keyboard_release: KeyboardRelease,
    button_release: MouseRelease,
    held_input: hold::HeldInput,
    replay_keys: Vec<PhysicalKey>,
    replay_buttons: u8,
    sequence: u64,
}

impl Default for WindowsInput {
    fn default() -> Self {

        Self::with_auth(AuthService::new(AuthControl::default()))

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/services/input/output/tests.rs"]
mod tests;
