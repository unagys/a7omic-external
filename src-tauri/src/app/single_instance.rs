use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;

pub(crate) struct SingleInstance(usize);

impl SingleInstance {
    pub(crate) fn acquire() -> Option<Self> {
        let handle = unsafe {
            CreateMutexW(
                None,
                true,
                windows::core::w!("Local\\Fatomic.AutoParry.SingleInstance"),
            )
            .ok()?
        };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return None;
        }
        Some(Self(handle.0 as usize))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(HANDLE(self.0 as *mut _));
        }
    }
}
