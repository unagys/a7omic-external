use super::*;
use windows::Win32::Graphics::Gdi::GdiFlush;
use windows::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS};

#[test]
#[ignore = "native gdi resource-count check requires --test-threads=1"]
fn region_is_released_when_window_transfer_fails() {

    // windows retains a small gdi cache after the first deletions; warm it before measuring.
    drop((0..100).map(|_| create_pill_region(100, 40).unwrap()).collect::<Vec<_>>());
    let _ = unsafe { GdiFlush() };
    let process = unsafe { GetCurrentProcess() };
    let before = unsafe { GetGuiResources(process, GR_GDIOBJECTS) };
    for _ in 0..100 {

        let region = create_pill_region(100, 40).unwrap();
        assert!(set_region(HWND::default(), region).is_err());

    }
    let _ = unsafe { GdiFlush() };
    assert_eq!(unsafe { GetGuiResources(process, GR_GDIOBJECTS) }, before);

}

#[test]
#[ignore = "native gdi resource-count check requires --test-threads=1"]
fn temporary_regions_are_released_with_the_owner() {

    drop((0..100).map(|_| create_pill_region(100, 40).unwrap()).collect::<Vec<_>>());
    let _ = unsafe { GdiFlush() };
    let process = unsafe { GetCurrentProcess() };
    let before = unsafe { GetGuiResources(process, GR_GDIOBJECTS) };
    let regions: Vec<_> = (0..100).map(|_| create_pill_region(100, 40).unwrap()).collect();
    // cached regions can be reused, but all 100 owned regions must be counted while live.
    assert!(unsafe { GetGuiResources(process, GR_GDIOBJECTS) } >= regions.len() as u32);
    drop(regions);
    let _ = unsafe { GdiFlush() };
    assert_eq!(unsafe { GetGuiResources(process, GR_GDIOBJECTS) }, before);

}

#[test]
fn pill_rejects_empty_and_overflowing_geometry() {

    for (width, height) in [(0, 1), (1, 0), (-1, 40), (i32::MAX, 40), (100, i32::MAX)] {
        assert!(create_pill_region(width, height).is_err());
    }

}
