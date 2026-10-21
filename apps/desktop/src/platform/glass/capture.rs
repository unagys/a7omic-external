use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, GetDC, GetDIBits, HGDIOBJ, ROP_CODE, SRCCOPY, SelectObject,
};

use super::resources::{Bitmap, MemoryDc, ScreenDc};

pub(crate) fn capture_backdrop(x: i32, y: i32, width: i32, height: i32, padding: i32) -> Result<String, String> {

    let (capture_x, capture_y, capture_width, capture_height, pixel_len) =
        capture_bounds(x, y, width, height, padding)?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(pixel_len)
        .map_err(|error| format!("could not allocate backdrop pixels: {error}"))?;
    pixels.resize(pixel_len, 0);

    let screen_dc = ScreenDc(unsafe { GetDC(None) });
    if screen_dc.0.is_invalid() {
        return Err("Windows could not open the desktop surface".to_string());
    }

    // drop order matters: the memory dc must be destroyed before the bitmap on every error path.
    let bitmap = Bitmap(unsafe { CreateCompatibleBitmap(screen_dc.0, capture_width, capture_height) });
    if bitmap.0.is_invalid() {
        return Err("Windows could not allocate the backdrop bitmap".to_string());
    }
    let memory_dc = MemoryDc(unsafe { CreateCompatibleDC(Some(screen_dc.0)) });
    if memory_dc.0.is_invalid() {
        return Err("Windows could not allocate the backdrop surface".to_string());
    }

    // safety: both objects are owned by this thread; the bitmap is selected only in this private dc.
    let previous = unsafe { SelectObject(memory_dc.0, HGDIOBJ(bitmap.0.0)) };
    if previous.is_invalid() {
        return Err("Windows could not select the backdrop bitmap".to_string());
    }

    let flags = ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0);
    let capture = unsafe {
        BitBlt(memory_dc.0, 0, 0, capture_width, capture_height, Some(screen_dc.0), capture_x, capture_y, flags)
    };

    // getdibits requires the bitmap to be deselected, even when the blit failed.
    if unsafe { SelectObject(memory_dc.0, previous) }.is_invalid() {
        return Err("Windows could not restore the backdrop surface".to_string());
    }
    capture.map_err(|error| format!("Windows could not copy the notification backdrop: {error}"))?;

    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: capture_width,
            biHeight: -capture_height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: pixel_len as u32,
            ..Default::default()
        },
        ..Default::default()
    };

    // safety: bitmap is deselected and the checked buffer covers every requested bgra scanline.
    let lines = unsafe {
        GetDIBits(
            memory_dc.0,
            bitmap.0,
            0,
            capture_height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        )
    };

    if lines != capture_height {
        return Err("Windows could not capture the notification backdrop".to_string());
    }

    super::bitmap::encode(capture_width as u32, capture_height as u32, &pixels)

}

pub(super) fn capture_bounds(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    padding: i32,
) -> Result<(i32, i32, i32, i32, usize), String> {

    if width <= 0 || height <= 0 || padding < 0 {
        return Err("Windows returned invalid backdrop bounds".to_string());
    }

    let invalid = || "backdrop bounds overflow".to_string();
    let margin = padding.checked_mul(2).ok_or_else(invalid)?;
    let width = width.checked_add(margin).ok_or_else(invalid)?;
    let height = height.checked_add(margin).ok_or_else(invalid)?;
    let x = x.checked_sub(padding).ok_or_else(invalid)?;
    let y = y.checked_sub(padding).ok_or_else(invalid)?;

    x.checked_add(width).ok_or_else(invalid)?;
    y.checked_add(height).ok_or_else(invalid)?;

    let bytes = super::bitmap::pixel_len(width as u32, height as u32)?;
    Ok((x, y, width, height, bytes))

}

pub(super) fn copy_pixels(
    buffer: &mut windows_capture::dxgi_duplication_api::DxgiDuplicationFrameBuffer<'_>,
    pixels: &mut Vec<u8>,
) -> Result<(), String> {

    let width = buffer.width();
    let height = buffer.height();
    let row_pitch = buffer.row_pitch() as usize;
    let source = buffer.as_raw_buffer();

    copy_rows(width, height, row_pitch, source, pixels)

}

fn copy_rows(width: u32, height: u32, row_pitch: usize, source: &[u8], pixels: &mut Vec<u8>) -> Result<(), String> {

    let length = super::bitmap::pixel_len(width, height)?;
    let row_bytes = width as usize * 4;
    let rows = height as usize;
    let source_len = (rows - 1).checked_mul(row_pitch).and_then(|start| start.checked_add(row_bytes));

    if row_pitch < row_bytes || source_len.is_none_or(|length| length > source.len()) {
        return Err("backdrop contains an incomplete pixel row".to_string());
    }

    pixels
        .try_reserve_exact(length.saturating_sub(pixels.len()))
        .map_err(|error| format!("could not allocate backdrop pixels: {error}"))?;
    pixels.resize(length, 0);

    for row in 0..rows {

        let source_start = row * row_pitch;
        let target_start = row * row_bytes;
        pixels[target_start..target_start + row_bytes].copy_from_slice(&source[source_start..source_start + row_bytes]);

    }

    Ok(())

}

#[cfg(test)]
#[path = "../../../tests/unit/platform/glass/capture.rs"]
mod tests;
