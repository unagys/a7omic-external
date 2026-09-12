pub(crate) mod time {
    use std::sync::OnceLock;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    static __started: OnceLock<Instant> = OnceLock::new();

    pub(crate) fn started() -> Instant {
        *__started.get_or_init(Instant::now)
    }

    pub(crate) fn unix_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
}

pub(crate) mod timer {
    use std::thread;
    use std::time::Duration;

    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer,
        TIMER_ALL_ACCESS, WaitForSingleObject,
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
            let hundred_nanoseconds =
                (duration.as_nanos() / 100).max(1).min(i64::MAX as u128) as i64;
            let due_time = -hundred_nanoseconds;
            if unsafe { SetWaitableTimer(self.handle, &due_time, 0, None, None, false) }.is_ok() {
                unsafe {
                    WaitForSingleObject(self.handle, INFINITE);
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
}

pub(crate) mod timing {
    use std::time::Duration;

    pub(crate) const __fast_heartbeat_interval: Duration = Duration::from_micros(100);
}
