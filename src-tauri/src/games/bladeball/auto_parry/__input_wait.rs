use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Instant;

use windows::Win32::Foundation::{HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateEventW, CreateWaitableTimerExW, INFINITE,
    SetEvent, SetWaitableTimer, TIMER_ALL_ACCESS, WaitForMultipleObjects,
};
use windows::core::PCWSTR;

pub(super) struct InputWait {
    event: OwnedHandle,
    timer: OwnedHandle,
}

impl InputWait {
    pub(super) fn new() -> Result<Self, String> {
        // each successful creation transfers one handle to its sole owner.
        let event = unsafe {
            OwnedHandle::from_raw_handle(
                CreateEventW(None, false, false, PCWSTR::null())
                    .map_err(|error| format!("input release event: {error}"))?
                    .0,
            )
        };
        let timer = unsafe {
            OwnedHandle::from_raw_handle(
                CreateWaitableTimerExW(
                    None,
                    PCWSTR::null(),
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                    TIMER_ALL_ACCESS.0,
                )
                .map_err(|error| format!("input release timer: {error}"))?
                .0,
            )
        };
        Ok(Self { event, timer })
    }

    pub(super) fn notify_one(&self) -> Result<(), String> {
        // the owned event stays alive for this call and any pending wait.
        unsafe { SetEvent(HANDLE(self.event.as_raw_handle())) }
            .map_err(|error| format!("input release wake: {error}"))
    }

    pub(super) fn wait(&self, deadline: Option<Instant>) -> Result<(), String> {
        let handles = [
            HANDLE(self.event.as_raw_handle()),
            HANDLE(self.timer.as_raw_handle()),
        ];
        let count = if let Some(deadline) = deadline {
            let duration = deadline.saturating_duration_since(Instant::now());
            let due = -(duration.as_nanos().div_ceil(100).clamp(1, i64::MAX as u128) as i64);
            // only the release worker arms this owned timer; no callback outlives us.
            unsafe { SetWaitableTimer(handles[1], &due, 0, None, None, false) }
                .map_err(|error| format!("input release deadline: {error}"))?;
            2
        } else {
            1
        };
        // both owned handles remain alive until this wait returns.
        let result = unsafe { WaitForMultipleObjects(&handles[..count], false, INFINITE) };
        if result == WAIT_OBJECT_0 || (count == 2 && result.0 == WAIT_OBJECT_0.0 + 1) {
            Ok(())
        } else if result == WAIT_FAILED {
            Err(format!(
                "input release wait: {}",
                windows::core::Error::from_win32()
            ))
        } else {
            Err(format!(
                "unexpected input release wait result: {}",
                result.0
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn pending_wake_interrupts_a_later_deadline() {
        let wait = Arc::new(InputWait::new().unwrap());
        wait.notify_one().unwrap();
        let worker_wait = wait.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            sender
                .send(worker_wait.wait(Some(Instant::now() + Duration::from_secs(5))))
                .unwrap();
        });
        receiver
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
            .unwrap();
        worker.join().unwrap();
    }
}
