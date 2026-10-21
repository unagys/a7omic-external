use super::*;
use windows::Win32::Graphics::Gdi::{GetCurrentObject, OBJ_BITMAP};

#[test]
fn capture_bounds_reject_invalid_padding_and_coordinate_overflow() {

    for (x, y, width, height, padding) in [
        (0, 0, 0, 1, 0),
        (0, 0, 1, 1, -1),
        (0, 0, 1, 1, i32::MAX),
        (i32::MIN, 0, 1, 1, 1),
        (i32::MAX, 0, 1, 1, 0),
        (0, 0, i32::MAX, 1, 0),
    ] {
        assert!(capture_bounds(x, y, width, height, padding).is_err());
    }
    assert_eq!(capture_bounds(-100, -50, 20, 10, 2).unwrap(), (-102, -52, 24, 14, 1344));

}

#[test]
fn padded_rows_copy_only_pixels() {

    let mut pixels = vec![9; 1];
    copy_rows(1, 2, 8, &[1, 2, 3, 4, 99, 99, 99, 99, 5, 6, 7, 8], &mut pixels).unwrap();
    assert_eq!(pixels, [1, 2, 3, 4, 5, 6, 7, 8]);

}

#[test]
fn partial_rows_fail_without_changing_the_previous_snapshot() {

    let mut pixels = vec![9; 4];
    for (pitch, source) in [(3, &[0; 8][..]), (8, &[0; 11][..]), (usize::MAX, &[0; 8][..])] {

        assert!(copy_rows(1, 2, pitch, source, &mut pixels).is_err());
        assert_eq!(pixels, [9; 4]);

    }

}

#[test]
fn gdi_bitmap_can_be_read_after_restoring_selection() {

    let screen = ScreenDc(unsafe { GetDC(None) });
    assert!(!screen.0.is_invalid());
    let bitmap = Bitmap(unsafe { CreateCompatibleBitmap(screen.0, 2, 2) });
    assert!(!bitmap.0.is_invalid());
    let dc = MemoryDc(unsafe { CreateCompatibleDC(Some(screen.0)) });
    assert!(!dc.0.is_invalid());
    let previous = unsafe { SelectObject(dc.0, HGDIOBJ(bitmap.0.0)) };
    assert!(!previous.is_invalid());
    assert!(!unsafe { SelectObject(dc.0, previous) }.is_invalid());
    assert_ne!(unsafe { GetCurrentObject(dc.0, OBJ_BITMAP) }, HGDIOBJ(bitmap.0.0));
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: 2,
            biHeight: -2,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = [0_u8; 16];
    assert_eq!(unsafe { GetDIBits(dc.0, bitmap.0, 0, 2, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) }, 2);

}

#[test]
fn one_shot_capture_reads_a_real_desktop_bitmap() {

    let image = capture_backdrop(0, 0, 2, 2, 0).unwrap();
    assert!(image.starts_with("data:image/bmp;base64,"));

}
