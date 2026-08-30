use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};

use super::release::{KeyboardRelease, ReleaseCommand};
use super::{InputSink, WindowsInput};

pub(crate) struct InputQuiescenceReceipt {
    pub(super) receiver: Receiver<Result<(), String>>,
    pub(super) terminal: Option<Result<(), String>>,
}

pub(super) struct QuiescenceWaiter {
    pub(super) sender: SyncSender<Result<(), String>>,
    pub(super) active: Arc<AtomicBool>,
}

impl Drop for QuiescenceWaiter {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
    }
}

impl InputQuiescenceReceipt {
    pub(crate) fn poll(&mut self) -> Result<Option<()>, String> {
        if self.terminal.is_none() {
            match self.receiver.try_recv() {
                Ok(result) => self.terminal = Some(result),
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => {
                    self.terminal = Some(Err("input release worker disconnected".to_string()));
                }
            }
        }
        match self.terminal.as_ref().expect("quiescence result missing") {
            Ok(()) => Ok(Some(())),
            Err(error) => Err(error.clone()),
        }
    }
}

impl WindowsInput {
    pub(crate) fn begin_quiesce_owned(&mut self) -> Result<InputQuiescenceReceipt, String> {
        if self
            .quiesce_active
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err("input quiescence is already active".to_string());
        }
        self.release_keyboard();
        self.release_mouse();
        let (sender, receiver) = mpsc::sync_channel(1);
        let waiter = QuiescenceWaiter {
            sender,
            active: self.quiesce_active.clone(),
        };
        if self
            .release_sender
            .send(ReleaseCommand::Quiesce { waiter })
            .is_err()
        {
            self.quiesce_active.store(false, Ordering::Release);
            return Err("input quiescence could not be scheduled".to_string());
        }
        Ok(InputQuiescenceReceipt {
            receiver,
            terminal: None,
        })
    }
}

pub(super) fn finish_quiescence(
    waiter: &mut Option<QuiescenceWaiter>,
    keyboard_release: &KeyboardRelease,
    mouse_pressed: &AtomicBool,
    release_error: &Mutex<Option<String>>,
) {
    if waiter.is_none() {
        return;
    }
    let result = {
        let mut error = release_error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(error) = error.take() {
            Some(Err(error))
        } else if keyboard_release.current().is_none() && !mouse_pressed.load(Ordering::Acquire) {
            Some(Ok(()))
        } else {
            None
        }
    };
    let Some(result) = result else {
        return;
    };
    let Some(waiter) = waiter.take() else {
        return;
    };
    waiter.active.store(false, Ordering::Release);
    let _ = waiter.sender.send(result);
}
