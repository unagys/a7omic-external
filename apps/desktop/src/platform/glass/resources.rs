use std::io::Write as _;
use windows::Win32::Graphics::Gdi::{DeleteDC, DeleteObject, HBITMAP, HDC, HGDIOBJ, HRGN, ReleaseDC};

pub(super) struct Region(pub(super) HRGN);

impl Drop for Region {
    fn drop(&mut self) {

        // safety: this guard owns an untransferred region from a successful gdi allocation.
        if !self.0.is_invalid() && !unsafe { DeleteObject(HGDIOBJ(self.0.0)) }.as_bool() {
            let _ = writeln!(std::io::stderr().lock(), "Windows could not release a notification region");
        }

    }
}

pub(super) struct ScreenDc(pub(super) HDC);

impl Drop for ScreenDc {
    fn drop(&mut self) {

        // safety: acquired with getdc(null) and released on the acquiring thread.
        if !self.0.is_invalid() && unsafe { ReleaseDC(None, self.0) } == 0 {
            let _ = writeln!(std::io::stderr().lock(), "Windows could not release the backdrop screen DC");
        }

    }
}

pub(super) struct MemoryDc(pub(super) HDC);

impl Drop for MemoryDc {
    fn drop(&mut self) {

        // safety: this guard owns a dc from createcompatibledc, never getdc.
        if !self.0.is_invalid() && !unsafe { DeleteDC(self.0) }.as_bool() {
            let _ = writeln!(std::io::stderr().lock(), "Windows could not release the backdrop memory DC");
        }

    }
}

pub(super) struct Bitmap(pub(super) HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {

        // safety: capture restores selection and drops its memory dc before this bitmap.
        if !self.0.is_invalid() && !unsafe { DeleteObject(HGDIOBJ(self.0.0)) }.as_bool() {
            let _ = writeln!(std::io::stderr().lock(), "Windows could not release the backdrop bitmap");
        }

    }
}
