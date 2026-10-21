#![allow(non_upper_case_globals)]

use std::mem::size_of;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT,
    MapVirtualKeyW, SendInput,
};

use crate::auth_services::{AuthControl, AuthService, CoreCapability, CorePermit};
use crate::settings::ParryType;
use crate::shared::time::unix_ms;
use output::synthetic_mouse_marker;

mod history;
pub(crate) mod output;
mod types;
pub(crate) use history::InputDiagnostics;
use history::InputHistory;
pub(crate) use types::*;

const input_hold: Duration = Duration::from_millis(16);

mod worker;
pub(crate) use worker::{InputCompletion, InputSubmission, InputTicket, InputWorker};

mod wait;
use wait::InputWait;
mod dispatch;
mod press;
mod release;
mod spam;
use release::{HeldInput, InputReleases};

pub trait InputSink {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String>;

    fn set_spam_frame(&mut self, _reader: Arc<dyn Fn() -> Option<(usize, u32)> + Send + Sync>) {}

    fn send_guarded(
        &mut self,
        request: InputRequest,
        _guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<InputDispatchReceipt, String> {

        self.send_input(request)

    }

    fn submit_spam(
        &mut self,
        request: InputRequest,
        _guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<Option<InputDispatchReceipt>, String> {

        self.send_input(request).map(Some)

    }

    fn submit_guarded(
        &mut self,
        request: InputRequest,
        guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<InputSubmission, String> {

        self.send_guarded(request, guard).map(InputSubmission::Ready)

    }

    fn poll_spam(&mut self) -> Option<(Instant, Result<InputDispatchReceipt, String>)> {

        None

    }

    fn cancel_spam(&mut self) {}

    fn spam_ready(&self) -> bool {

        false

    }

    fn release(&mut self, _parry_type: ParryType, _key: u16) {}

    fn diagnostics(&mut self) -> InputDiagnostics {

        InputDiagnostics::default()

    }

    fn take_error(&mut self) -> Option<String> {

        None

    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParryDispatch {
    HeldKeyboard,
    HeldMouse,
}

fn parry_dispatch(mode: InputMode, parry_type: ParryType) -> ParryDispatch {

    match (mode, parry_type) {

        (InputMode::Normal | InputMode::External2, ParryType::Keyboard) => {
            ParryDispatch::HeldKeyboard
        }
        (InputMode::Normal | InputMode::External2, ParryType::Mouse) => ParryDispatch::HeldMouse,

    }

}

pub struct WindowsInput {
    auth: AuthService,
    events: InputEvents,
    releases: Arc<InputReleases>,
    release_worker: Option<JoinHandle<()>>,
    release_error: Arc<Mutex<Option<String>>>,
    sequence: u64,
    combo_next_keyboard: bool,
}

#[cfg(test)]
#[path = "../../../tests/unit/services/input/tests.rs"]
mod tests;

mod native;
use native::*;
