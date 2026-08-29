use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE,
    MOUSEINPUT, SendInput,
};

use crate::auth_services::{AuthControl, AuthService, CoreCapability, CorePermit};
use crate::shared::timer::HighResolutionTimer;

mod cursor;

pub(crate) use cursor::client_position as cursor_position;

pub(crate) const __SYNTHETIC_MOUSE_MARKER: usize = 0x4641_544F_4D49_4302;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum InputRequest {
    MoveMouse { x: i32, y: i32 },
    MouseButton { pressed: bool },
    TimedClick { release_ms: u16 },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TimedClickReceipt {
    pub(crate) sequence: u64,
    pub(crate) down_sent: bool,
    pub(crate) release_ms: u16,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum InputDispatchReceipt {
    MouseMoved,
    MouseButton(bool),
    TimedClick(TimedClickReceipt),
}

pub(crate) trait InputSink {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String>;

    fn release_mouse(&mut self) {}

    fn take_error(&mut self) -> Option<String> {
        None
    }
}

enum ReleaseCommand {
    Mouse { hold: Duration, generation: u64 },
    Stop,
}

pub(crate) struct WindowsInput {
    auth: AuthService,
    release_sender: Sender<ReleaseCommand>,
    release_worker: Option<JoinHandle<()>>,
    release_generation: Arc<AtomicU64>,
    release_error: Arc<Mutex<Option<String>>>,
    mouse_pressed: Arc<AtomicBool>,
    sequence: u64,
}

impl Default for WindowsInput {
    fn default() -> Self {
        Self::with_auth(AuthService::new(AuthControl::default()))
    }
}

impl WindowsInput {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        let (release_sender, release_receiver) = mpsc::channel();
        let release_generation = Arc::new(AtomicU64::new(0));
        let release_error = Arc::new(Mutex::new(None));
        let mouse_pressed = Arc::new(AtomicBool::new(false));
        let worker_generation = release_generation.clone();
        let worker_error = release_error.clone();
        let worker_mouse_pressed = mouse_pressed.clone();
        let release_worker = thread::Builder::new()
            .name("universal-input-release".to_string())
            .spawn(move || {
                let timer = HighResolutionTimer::new();
                while let Ok(command) = release_receiver.recv() {
                    match command {
                        ReleaseCommand::Mouse { hold, generation } => {
                            if let Some(timer) = timer.as_ref() {
                                timer.wait(hold);
                            } else {
                                thread::sleep(hold);
                            }
                            if worker_generation.load(Ordering::Acquire) == generation {
                                release_input(mouse_button_input(true), &worker_error);
                                worker_mouse_pressed.store(false, Ordering::Release);
                            }
                        }
                        ReleaseCommand::Stop => break,
                    }
                }
            })
            .ok();
        Self {
            auth,
            release_sender,
            release_worker,
            release_generation,
            release_error,
            mouse_pressed,
            sequence: 0,
        }
    }

    pub(crate) fn auth(&self) -> AuthService {
        self.auth.clone()
    }

    fn permit(&self) -> Result<CorePermit, String> {
        self.auth.authorize(CoreCapability::Input)
    }

    fn dispatch_mouse_move(&self, x: i32, y: i32) -> Result<(), String> {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: x,
                    dy: y,
                    dwFlags: MOUSEEVENTF_MOVE,
                    ..Default::default()
                },
            },
        };
        let permit = self.permit()?;
        let sent = send_count_authorized(&[input], &permit)?;
        (sent == 1)
            .then_some(())
            .ok_or_else(|| "SendInput transferred 0/1 mouse events".to_string())
    }

    fn dispatch_mouse_button(&self, pressed: bool) -> Result<(), String> {
        let permit = self.permit()?;
        let sent = send_count_authorized(&[mouse_button_input(!pressed)], &permit)?;
        if sent != 1 {
            return Err(format!("SendInput transferred {sent}/1 mouse button events"));
        }
        self.mouse_pressed.store(pressed, Ordering::Release);
        Ok(())
    }

    fn dispatch_timed_click(&mut self, release_ms: u16) -> Result<TimedClickReceipt, String> {
        self.sequence = self.sequence.wrapping_add(1).max(1);
        if self.mouse_pressed.swap(true, Ordering::AcqRel) {
            return Ok(TimedClickReceipt {
                sequence: self.sequence,
                down_sent: false,
                release_ms,
            });
        }
        let permit = match self.permit() {
            Ok(permit) => permit,
            Err(error) => {
                self.mouse_pressed.store(false, Ordering::Release);
                return Err(error);
            }
        };
        if send_count_authorized(&[mouse_button_input(false)], &permit)? != 1 {
            self.mouse_pressed.store(false, Ordering::Release);
            return Err("SendInput transferred 0/1 timed mouse down events".to_string());
        }
        let generation = self.release_generation.load(Ordering::Acquire);
        if self
            .release_sender
            .send(ReleaseCommand::Mouse {
                hold: Duration::from_millis(u64::from(release_ms)),
                generation,
            })
            .is_err()
        {
            release_input(mouse_button_input(true), &self.release_error);
            self.mouse_pressed.store(false, Ordering::Release);
            return Err("input release worker is unavailable".to_string());
        }
        Ok(TimedClickReceipt {
            sequence: self.sequence,
            down_sent: true,
            release_ms,
        })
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
        }
    }

    fn release_mouse(&mut self) {
        self.release_generation.fetch_add(1, Ordering::AcqRel);
        if self.mouse_pressed.swap(false, Ordering::AcqRel) {
            release_input(mouse_button_input(true), &self.release_error);
        }
    }

    fn take_error(&mut self) -> Option<String> {
        self.release_error.lock().ok()?.take()
    }
}

impl Drop for WindowsInput {
    fn drop(&mut self) {
        self.release_mouse();
        let _ = self.release_sender.send(ReleaseCommand::Stop);
        if let Some(worker) = self.release_worker.take() {
            let _ = worker.join();
        }
    }
}

fn mouse_button_input(released: bool) -> INPUT {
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

fn send_count(inputs: &[INPUT]) -> u32 {
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) }
}

fn send_count_authorized(inputs: &[INPUT], permit: &CorePermit) -> Result<u32, String> {
    permit
        .run_if_valid(CoreCapability::Input, || send_count(inputs))
        .ok_or_else(|| "authentication expired before input dispatch".to_string())
}

fn release_input(input: INPUT, error: &Mutex<Option<String>>) {
    if send_count(&[input]) == 0 {
        if let Ok(mut current) = error.lock() {
            *current = Some("SendInput transferred 0/1 release events".to_string());
        }
        let _ = send_count(&[input]);
    }
}
