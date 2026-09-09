use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use crate::auth_services::AuthService;

use super::hold::HeldInput;
use super::mouse_release::MouseRelease;
use super::release::{KeyboardRelease, release_input, release_keyboard_input};
use super::{
    __keyboard_release_retry, ReleaseCommand, WindowsInput, keyboard, mouse, mouse_button_input,
};

impl WindowsInput {
    pub(crate) fn with_auth(auth: AuthService) -> Self {
        let (release_sender, receiver) = mpsc::channel();
        let release_generation = Arc::new(AtomicU64::new(0));
        let release_error = Arc::new(Mutex::new(None));
        let mouse_pressed = Arc::new(AtomicBool::new(false));
        let keyboard_release = KeyboardRelease::default();
        let button_release = MouseRelease::default();
        let held_input = HeldInput::default();
        let worker = ReleaseWorker {
            receiver,
            keyboard: keyboard_release.clone(),
            button: button_release.clone(),
            mouse_pressed: Arc::clone(&mouse_pressed),
            mouse_generation: Arc::clone(&release_generation),
            error: Arc::clone(&release_error),
            held_input: held_input.clone(),
        };
        let release_worker = thread::Builder::new()
            .name("universal-input-release".to_string())
            .spawn(move || worker.run())
            .ok();
        Self {
            auth,
            release_sender,
            release_worker,
            release_generation,
            keyboard_release,
            button_release,
            release_error,
            mouse_pressed,
            held_input,
            replay_keys: Vec::new(),
            replay_buttons: 0,
            sequence: 0,
        }
    }
}

#[derive(Default)]
struct Releases([Option<ReleaseCommand>; 4]);

impl Releases {
    fn insert(&mut self, command: ReleaseCommand) {
        let slot = match command {
            ReleaseCommand::Mouse { .. } => 0,
            ReleaseCommand::Keyboard { .. } => 1,
            ReleaseCommand::Button { .. } => 2,
            ReleaseCommand::Hold { .. } => 3,
            ReleaseCommand::Stop => return,
        };
        let same_owner = match (self.0[slot], command) {
            (
                Some(ReleaseCommand::Mouse {
                    generation: old, ..
                }),
                ReleaseCommand::Mouse { generation, .. },
            ) => old == generation,
            (
                Some(ReleaseCommand::Keyboard { claim: old, .. }),
                ReleaseCommand::Keyboard { claim, .. },
            ) => old == claim,
            (Some(ReleaseCommand::Hold { token: old, .. }), ReleaseCommand::Hold { token, .. }) => {
                old == token
            }
            (
                Some(ReleaseCommand::Button { claim: old, .. }),
                ReleaseCommand::Button { claim, .. },
            ) => old == claim,
            _ => false,
        };
        if same_owner && self.0[slot].and_then(deadline) <= deadline(command) {
            return;
        }
        self.0[slot] = Some(command);
    }

    fn next(&self) -> Option<Instant> {
        self.0
            .iter()
            .flatten()
            .filter_map(|command| deadline(*command))
            .min()
    }

    fn take_due(&mut self, now: Instant) -> Option<ReleaseCommand> {
        let slot = self
            .0
            .iter()
            .enumerate()
            .filter_map(|(index, command)| {
                let due = command.and_then(deadline)?;
                (due <= now).then_some((index, due))
            })
            .min_by_key(|(_, due)| *due)?
            .0;
        self.0[slot].take()
    }
}

fn deadline(command: ReleaseCommand) -> Option<Instant> {
    match command {
        ReleaseCommand::Mouse { deadline, .. }
        | ReleaseCommand::Keyboard { deadline, .. }
        | ReleaseCommand::Button { deadline, .. }
        | ReleaseCommand::Hold { deadline, .. } => Some(deadline),
        ReleaseCommand::Stop => None,
    }
}

struct ReleaseWorker {
    held_input: HeldInput,
    receiver: Receiver<ReleaseCommand>,
    keyboard: KeyboardRelease,
    button: MouseRelease,
    mouse_pressed: Arc<AtomicBool>,
    mouse_generation: Arc<AtomicU64>,
    error: Arc<Mutex<Option<String>>>,
}

impl ReleaseWorker {
    fn run(self) {
        let mut pending = Releases::default();
        loop {
            while let Some(command) = pending.take_due(Instant::now()) {
                if let Some(retry) = self.release(command) {
                    pending.insert(retry);
                }
            }
            let command = if let Some(due) = pending.next() {
                match self
                    .receiver
                    .recv_timeout(due.saturating_duration_since(Instant::now()))
                {
                    Ok(command) => command,
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match self.receiver.recv() {
                    Ok(command) => command,
                    Err(_) => break,
                }
            };
            if matches!(command, ReleaseCommand::Stop) {
                break;
            }
            if self.current(command) {
                pending.insert(command);
            }
        }
        self.drain();
    }

    fn current(&self, command: ReleaseCommand) -> bool {
        match command {
            ReleaseCommand::Mouse { generation, .. } => {
                self.mouse_generation.load(Ordering::Acquire) == generation
                    && self.mouse_pressed.load(Ordering::Acquire)
            }
            ReleaseCommand::Keyboard { claim, .. } => self.keyboard.current() == Some(claim),
            ReleaseCommand::Button { claim, .. } => self.button.current() == Some(claim),
            ReleaseCommand::Hold { token, .. } => self.held_input.token() == Some(token),
            ReleaseCommand::Stop => false,
        }
    }

    fn release(&self, command: ReleaseCommand) -> Option<ReleaseCommand> {
        if !self.current(command) {
            return None;
        }
        match command {
            ReleaseCommand::Mouse { generation, .. } => {
                if release_input(mouse_button_input(true), &self.error) {
                    self.mouse_pressed.store(false, Ordering::Release);
                    None
                } else {
                    Some(ReleaseCommand::Mouse {
                        generation,
                        deadline: Instant::now() + __keyboard_release_retry,
                    })
                }
            }
            ReleaseCommand::Keyboard { claim, .. } => {
                let mut released = false;
                if self.keyboard.begin_release(claim) {
                    released = release_keyboard_input(
                        keyboard::keyboard_input(claim.key, true),
                        &self.error,
                    );
                    self.keyboard.finish_release(claim, released);
                }
                (!released).then(|| ReleaseCommand::Keyboard {
                    claim,
                    deadline: Instant::now() + __keyboard_release_retry,
                })
            }
            ReleaseCommand::Button { claim, .. } => {
                let mut released = false;
                if self.button.begin_release(claim) {
                    released = release_input(mouse::button_input(claim.button, true), &self.error);
                    self.button.finish_release(claim, released);
                }
                (!released).then(|| ReleaseCommand::Button {
                    claim,
                    deadline: Instant::now() + __keyboard_release_retry,
                })
            }
            ReleaseCommand::Hold { token, .. } => self
                .held_input
                .release(token, false, &self.error)
                .map(|deadline| ReleaseCommand::Hold { token, deadline }),
            ReleaseCommand::Stop => None,
        }
    }

    fn drain(&self) {
        loop {
            let deadline = Instant::now();
            let mut pending = false;
            if let Some(token) = self.held_input.token() {
                pending |= self.held_input.release(token, true, &self.error).is_some();
            }
            if self.mouse_pressed.load(Ordering::Acquire) {
                pending |= self
                    .release(ReleaseCommand::Mouse {
                        generation: self.mouse_generation.load(Ordering::Acquire),
                        deadline,
                    })
                    .is_some();
            }
            if let Some(claim) = self.keyboard.current() {
                pending |= self
                    .release(ReleaseCommand::Keyboard { claim, deadline })
                    .is_some();
            }
            if let Some(claim) = self.button.current() {
                pending |= self
                    .release(ReleaseCommand::Button { claim, deadline })
                    .is_some();
            }
            if !pending {
                break;
            }
            thread::sleep(__keyboard_release_retry);
        }
    }
}

#[cfg(test)]
#[path = "__input_worker_tests.rs"]
mod tests;
