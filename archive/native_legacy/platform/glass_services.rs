use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use base64::Engine as _;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tauri::{PhysicalPosition, PhysicalSize};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMNCRP_DISABLED, DWMSBT_NONE, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_NCRENDERING_POLICY,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DONOTROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CombineRgn, CreateCompatibleBitmap,
    CreateCompatibleDC, CreateEllipticRgn, CreateRectRgn, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    GetDC, GetDIBits, GetMonitorInfoW, HGDIOBJ, HMONITOR, HRGN, MONITORINFO, RDW_FRAME,
    RDW_INVALIDATE, RDW_UPDATENOW, RGN_OR, ROP_CODE, RedrawWindow, ReleaseDC, SRCCOPY,
    SelectObject, SetWindowRgn,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowRect, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPos,
};
use windows::core::{BOOL, PCWSTR, w};
use windows_capture::dxgi_duplication_api::{
    DxgiDuplicationApi, DxgiDuplicationFormat, Error as DxgiError,
};
use windows_capture::monitor::Monitor;

const __backdrop_interval: Duration = Duration::from_millis(100);

pub(crate) struct LiveBackdrop(Arc<AtomicBool>);

impl Drop for LiveBackdrop {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

pub(crate) fn apply(window: &impl HasWindowHandle) -> Result<(), String> {

    let hwnd = hwnd(window)?;
    apply_pill(hwnd)?;
    apply_webview_pill(hwnd)?;
    apply_blur(hwnd)?;

    let border = DWMWA_COLOR_NONE;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border as *const u32).cast(),
            size_of_val(&border) as u32,
        )
    };

    let corner = DWMWCP_DONOTROUND;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            std::ptr::from_ref(&corner).cast(),
            size_of_val(&corner) as u32,
        )
    };

    let non_client = DWMNCRP_DISABLED;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            std::ptr::from_ref(&non_client).cast(),
            size_of_val(&non_client) as u32,
        )
    };

    apply_pill(hwnd)?;
    apply_webview_pill(hwnd)?;
    Ok(())

}

fn apply_webview_pill(hwnd: HWND) -> Result<(), String> {

    let webview = unsafe { FindWindowExW(Some(hwnd), None, w!("WRY_WEBVIEW"), PCWSTR::null()) }
        .map_err(|error| format!("Windows could not find the notification WebView: {error}"))?;

    apply_pill(webview)

}

fn apply_pill(hwnd: HWND) -> Result<(), String> {

    let mut bounds = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut bounds) }
        .map_err(|error| format!("Windows could not read the notification bounds: {error}"))?;
    let width = bounds.right - bounds.left;
    let height = bounds.bottom - bounds.top;
    if width <= 0 || height <= 0 {
        return Err("Windows returned invalid notification bounds".to_string());
    }

    let region = create_pill_region(width, height)?;
    if unsafe { SetWindowRgn(hwnd, Some(region), true) } == 0 {
        return Err("Windows could not apply the notification region".to_string());
    }
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        )
    };
    unsafe {
        let _ = RedrawWindow(
            Some(hwnd),
            None,
            None,
            RDW_FRAME | RDW_INVALIDATE | RDW_UPDATENOW,
        );
    }

    Ok(())

}

fn create_pill_region(width: i32, height: i32) -> Result<HRGN, String> {

    let radius = height / 2;
    let region = unsafe { CreateRectRgn(radius, 0, width - radius + 1, height + 1) };
    let left = unsafe { CreateEllipticRgn(0, 0, height + 1, height + 1) };
    let right = unsafe { CreateEllipticRgn(width - height, 0, width + 1, height + 1) };
    if region.is_invalid() || left.is_invalid() || right.is_invalid() {
        unsafe {
            if !region.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(region.0));
            }
            if !left.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(left.0));
            }
            if !right.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(right.0));
            }
        }
        return Err("Windows could not create the notification pill".to_string());
    }

    unsafe {
        let _ = CombineRgn(Some(region), Some(region), Some(left), RGN_OR);
        let _ = CombineRgn(Some(region), Some(region), Some(right), RGN_OR);
        let _ = DeleteObject(HGDIOBJ(left.0));
        let _ = DeleteObject(HGDIOBJ(right.0));
    }
    Ok(region)

}

fn apply_blur(hwnd: HWND) -> Result<(), String> {

    let disabled = BOOL(0);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            std::ptr::from_ref(&disabled).cast(),
            size_of_val(&disabled) as u32,
        )
        .map_err(|error| format!("Windows could not clear host backdrop: {error}"))?;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            std::ptr::from_ref(&DWMSBT_NONE).cast(),
            size_of_val(&DWMSBT_NONE) as u32,
        )
        .map_err(|error| format!("Windows could not clear system backdrop: {error}"))?;
    }

    Ok(())

}

pub(crate) fn capture_backdrop(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    padding: i32,
) -> Result<String, String> {

    let capture_width = width + padding * 2;
    let capture_height = height + padding * 2;
    if capture_width <= 0 || capture_height <= 0 {
        return Err("Windows returned invalid backdrop bounds".to_string());
    }

    let screen_dc = unsafe { GetDC(None) };
    if screen_dc.is_invalid() {
        return Err("Windows could not open the desktop surface".to_string());
    }
    let memory_dc = unsafe { CreateCompatibleDC(Some(screen_dc)) };
    let bitmap = unsafe { CreateCompatibleBitmap(screen_dc, capture_width, capture_height) };
    if memory_dc.is_invalid() || bitmap.is_invalid() {
        unsafe {
            if !memory_dc.is_invalid() {
                let _ = DeleteDC(memory_dc);
            }
            if !bitmap.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
            let _ = ReleaseDC(None, screen_dc);
        }
        return Err("Windows could not allocate the backdrop surface".to_string());
    }

    let previous = unsafe { SelectObject(memory_dc, HGDIOBJ(bitmap.0)) };
    let capture = unsafe {
        BitBlt(
            memory_dc,
            0,
            0,
            capture_width,
            capture_height,
            Some(screen_dc),
            x - padding,
            y - padding,
            ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0),
        )
    };
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: capture_width,
            biHeight: -capture_height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: (capture_width * capture_height * 4) as u32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0_u8; (capture_width * capture_height * 4) as usize];
    let lines = if capture.is_ok() {
        unsafe {
            GetDIBits(
                memory_dc,
                bitmap,
                0,
                capture_height as u32,
                Some(pixels.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            )
        }
    } else {
        0
    };

    unsafe {
        let _ = SelectObject(memory_dc, previous);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(memory_dc);
        let _ = ReleaseDC(None, screen_dc);
    }
    if lines != capture_height {
        return Err("Windows could not capture the notification backdrop".to_string());
    }

    Ok(encode_bitmap(
        capture_width as u32,
        capture_height as u32,
        &pixels,
    ))

}

pub(crate) fn set_backdrop(window: &tauri::WebviewWindow, backdrop: &str) -> Result<(), String> {

    let css_backdrop = format!("url(\"{backdrop}\")");
    let css_backdrop = serde_json::to_string(&css_backdrop).map_err(|error| error.to_string())?;
    window
        .eval(format!(
            "document.documentElement.style.setProperty('--a7mc-backdrop', {css_backdrop});"
        ))
        .map_err(|error| error.to_string())

}

pub(crate) fn start_live_backdrop(
    window: tauri::WebviewWindow,
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    padding: i32,
    generation: Arc<AtomicU64>,
    current: u64,
) -> Result<LiveBackdrop, String> {

    let monitor = Monitor::primary().map_err(|error| error.to_string())?;
    let bounds = monitor_bounds(monitor)?;
    let start_x = position.x - padding - bounds.left;
    let start_y = position.y - padding - bounds.top;
    let end_x = start_x + size.width as i32 + padding * 2;
    let end_y = start_y + size.height as i32 + padding * 2;
    if start_x < 0 || start_y < 0 || end_x <= start_x || end_y <= start_y {
        return Err("notification backdrop is outside the primary monitor".to_string());
    }

    let active = Arc::new(AtomicBool::new(true));
    let capture_active = active.clone();
    let crop = [start_x as u32, start_y as u32, end_x as u32, end_y as u32];
    let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("a7mc-live-backdrop".to_string())
        .spawn(move || {
            let mut capture =
                match DxgiDuplicationApi::new_options(monitor, &[DxgiDuplicationFormat::Bgra8]) {
                    Ok(capture) => capture,
                    Err(error) => {
                        let _ = ready_sender.send(Err(error.to_string()));

                        return;
                    }
                };
            if crop[2] > capture.width() || crop[3] > capture.height() {
                let _ = ready_sender.send(Err(
                    "notification backdrop crop is outside the duplicated monitor".to_string(),
                ));

                return;
            }
            let _ = ready_sender.send(Ok(()));

            let mut scratch = Vec::new();
            while capture_active.load(Ordering::Relaxed)
                && generation.load(Ordering::Relaxed) == current
                && crate::platform::process::is_target_foreground()
            {
                let frame = match capture.acquire_next_frame(__backdrop_interval.as_millis() as u32)
                {
                    Ok(frame) => frame,
                    Err(DxgiError::Timeout) => continue,
                    Err(DxgiError::AccessLost) => break,
                    Err(_) => break,
                };
                let mut frame = frame;
                let mut buffer = match frame.buffer_crop(crop[0], crop[1], crop[2], crop[3]) {
                    Ok(buffer) => buffer,
                    Err(_) => break,
                };
                copy_pixels(&mut buffer, &mut scratch);
                let backdrop = encode_bitmap(crop[2] - crop[0], crop[3] - crop[1], &scratch);
                if set_backdrop(&window, &backdrop).is_err() {
                    break;
                }
                thread::sleep(__backdrop_interval);
            }
        })
        .map_err(|error| error.to_string())?;
    match ready_receiver.recv_timeout(Duration::from_millis(750)) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(error),
        Err(_) => return Err("live notification backdrop timed out during startup".to_string()),
    }

    Ok(LiveBackdrop(active))

}

fn monitor_bounds(monitor: Monitor) -> Result<RECT, String> {

    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let monitor = HMONITOR(monitor.as_raw_hmonitor());
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err("Windows could not read the primary monitor bounds".to_string());
    }

    Ok(info.rcMonitor)

}

fn copy_pixels(
    buffer: &mut windows_capture::dxgi_duplication_api::DxgiDuplicationFrameBuffer<'_>,
    pixels: &mut Vec<u8>,
) {

    let row_bytes = buffer.width() as usize * 4;
    let row_pitch = buffer.row_pitch() as usize;
    let height = buffer.height() as usize;
    pixels.resize(row_bytes * height, 0);
    let source = buffer.as_raw_buffer();
    for row in 0..height {
        let source_start = row * row_pitch;
        let target_start = row * row_bytes;
        pixels[target_start..target_start + row_bytes]
            .copy_from_slice(&source[source_start..source_start + row_bytes]);
    }

}

fn hwnd(window: &impl HasWindowHandle) -> Result<HWND, String> {

    let handle = window.window_handle().map_err(|error| error.to_string())?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut c_void)),
        _ => Err("glass notifications are only supported on Windows".to_string()),
    }

}

fn encode_bitmap(width: u32, height: u32, pixels: &[u8]) -> String {

    let mut bytes = Vec::with_capacity(54 + pixels.len());
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&((54 + pixels.len()) as u32).to_le_bytes());
    bytes.extend_from_slice(&[0_u8; 4]);
    bytes.extend_from_slice(&54_u32.to_le_bytes());
    bytes.extend_from_slice(&40_u32.to_le_bytes());
    bytes.extend_from_slice(&(width as i32).to_le_bytes());
    bytes.extend_from_slice(&(-(height as i32)).to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&32_u16.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&(width * height * 4).to_le_bytes());
    bytes.extend_from_slice(&[0_u8; 16]);
    bytes.extend_from_slice(pixels);

    format!(
        "data:image/bmp;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )

}
