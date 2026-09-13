use std::slice;

use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, OpenProcessToken, ReleaseMutex, WaitForSingleObject,
};
use windows::core::PCWSTR;

pub struct InstanceLock(HANDLE);

impl InstanceLock {
    pub fn acquire() -> Result<Option<Self>, String> {
        let sid = current_user_sid()?;
        let digest: [u8; 32] = Sha256::digest(&sid).into();
        let suffix = digest[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let name = wide(&format!("Global\\A7omic.Bootstrapper.v1.{suffix}"));
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) }
            .map_err(|error| format!("single-instance mutex creation failed: {error}"))?;
        let wait = unsafe { WaitForSingleObject(handle, 5_000) };
        match wait {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Some(Self(handle))),
            WAIT_TIMEOUT => {
                unsafe {
                    let _ = CloseHandle(handle);
                }
                Ok(None)
            }
            _ => {
                unsafe {
                    let _ = CloseHandle(handle);
                }
                Err("single-instance mutex wait failed".to_string())
            }
        }
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

fn current_user_sid() -> Result<Vec<u8>, String> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|error| format!("current user token failed: {error}"))?;
    let token = OwnedHandle(token);
    let mut needed = 0u32;
    unsafe {
        let _ = GetTokenInformation(token.0, TokenUser, None, 0, &mut needed);
    }
    if needed == 0 || needed > 64 * 1024 {
        return Err("current user token size is invalid".to_string());
    }
    let mut buffer = vec![0u8; needed as usize];
    unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
    }
    .map_err(|error| format!("current user token read failed: {error}"))?;
    let user = unsafe { &*(buffer.as_ptr().cast::<TOKEN_USER>()) };
    if user.User.Sid.is_invalid() {
        return Err("current user SID is invalid".to_string());
    }
    let length = unsafe { windows::Win32::Security::GetLengthSid(user.User.Sid) } as usize;
    if length == 0 || length > buffer.len() {
        return Err("current user SID length is invalid".to_string());
    }
    Ok(unsafe { slice::from_raw_parts(user.User.Sid.0.cast::<u8>(), length) }.to_vec())
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
