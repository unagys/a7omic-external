use std::mem::size_of;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::MONITORINFO;

use super::*;

fn monitor_info() -> MONITORINFO {
    MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT {
            left: 0,
            top: 0,
            right: 2_560,
            bottom: 1_440,
        },
        rcWork: RECT {
            left: 0,
            top: 0,
            right: 2_560,
            bottom: 1_392,
        },
        ..Default::default()
    }
}

#[test]
fn full_surface_stops_before_the_taskbar() {
    assert_eq!(work_area_bounds(&monitor_info()), (0, 0, 2_560, 1_392));
}

#[test]
fn compact_surface_uses_the_requested_centered_bounds() {
    assert_eq!(
        compact_bounds(&monitor_info(), 323, 110),
        (1_118, 641, 323, 110)
    );
}

#[test]
fn fullscreen_target_uses_the_entire_monitor() {
    let info = monitor_info();

    assert_eq!(
        target_surface_bounds(&info, &info.rcMonitor),
        (0, 0, 2_560, 1_440)
    );
}

#[test]
fn normal_target_uses_the_taskbar_work_area() {
    let info = monitor_info();
    let target = RECT {
        left: 120,
        top: 80,
        right: 2_200,
        bottom: 1_300,
    };

    assert_eq!(target_surface_bounds(&info, &target), (0, 0, 2_560, 1_392));
}

#[test]
fn visible_surface_resyncs_when_target_bounds_change() {
    let normal = (0, 0, 2_560, 1_392);
    let fullscreen = (0, 0, 2_560, 1_440);

    assert!(should_sync_bounds(
        Some(true),
        true,
        Some(normal),
        Some(fullscreen),
    ));
    assert!(!should_sync_bounds(
        Some(true),
        true,
        Some(fullscreen),
        Some(fullscreen),
    ));
}
