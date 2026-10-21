use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer, TIMER_ALL_ACCESS,
    WaitForSingleObject,
};

pub(crate) struct HighResolutionTimer {
    handle: HANDLE,
}

impl HighResolutionTimer {
    pub(crate) fn new() -> Option<Self> {

        unsafe {
            CreateWaitableTimerExW(
                None,
                windows::core::PCWSTR::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
            .ok()
            .map(|handle| Self { handle })
        }

    }

    pub(crate) fn wait(&self, duration: Duration) {

        let hundred_nanoseconds = (duration.as_nanos() / 100).max(1).min(i64::MAX as u128) as i64;
        let due_time = -hundred_nanoseconds;
        if unsafe { SetWaitableTimer(self.handle, &due_time, 0, None, None, false) }.is_ok() {
            // safety: this guard owns the timer handle for the entire wait.
            if unsafe { WaitForSingleObject(self.handle, INFINITE) } != WAIT_OBJECT_0 {
                thread::sleep(duration);
            }
        } else {
            thread::sleep(duration);
        }

    }
}

impl Drop for HighResolutionTimer {
    fn drop(&mut self) {

        unsafe {
            let _ = CloseHandle(self.handle);
        }

    }
}
