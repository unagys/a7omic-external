use super::*;

pub(crate) struct CleanupProcess<'a> {
    pub(super) process: &'a TargetProcess,
}

impl ProcessIo for CleanupProcess<'_> {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {
        self.process.read_bytes(address, buffer)
    }
}

impl ProcessWrite for CleanupProcess<'_> {
    fn write_bytes(&self, address: usize, buffer: &[u8]) -> Result<(), ProcessError> {
        if !self.process.identity_current() {
            return Err(ProcessError::Identity(
                "target identity changed before cleanup write".into(),
            ));
        }
        self.process.raw_write_bytes(address, buffer)
    }
}

pub(super) fn close_handle(handle: HANDLE) {
    unsafe {
        let _ = CloseHandle(handle);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn read_value<T: Pod>(process: &dyn ProcessIo, address: usize) -> Result<T, ProcessError> {
    let mut value = T::zeroed();
    process.read_bytes(address, bytes_of_mut(&mut value))?;
    Ok(value)
}

pub fn write_value<T: Pod>(
    process: &dyn ProcessWrite,
    address: usize,
    value: &T,
) -> Result<(), ProcessError> {
    process.write_bytes(address, bytes_of(value))
}
