use std::time::{Duration, Instant};

use super::*;

#[test]
fn transparent_gaps_do_not_capture_cursor_input() {

    let state = V2DockState::default();

    state
        .set_hit_regions(vec![
            V2HitRegion {
                height: 62.0,
                width: 275.0,
                x: 1_625.0,
                y: 20.0,
            },
            V2HitRegion {
                height: 56.0,
                width: 500.0,
                x: 710.0,
                y: 964.0,
            },
        ])
        .unwrap();

    assert!(state.hits_frame(1_700.0, 50.0));
    assert!(state.hits_frame(960.0, 990.0));
    assert!(!state.hits_frame(960.0, 500.0));
    assert!(!state.hits_frame(1_900.0, 82.0));

}

#[test]
fn cursor_mode_is_latched_until_the_mouse_button_is_released() {

    assert!(!next_cursor_ignore(Some(false), true, false));
    assert!(next_cursor_ignore(Some(true), true, true));
    assert!(next_cursor_ignore(None, true, true));
    assert!(!next_cursor_ignore(Some(true), false, true));
    assert!(next_cursor_ignore(Some(false), false, false));

}

#[test]
fn clicking_roblox_or_the_visible_app_keeps_the_dock_open() {

    let start = Instant::now();
    let grace = Duration::from_millis(500);
    let mut armed = false;
    let mut focus_lost_at = None;

    assert!(update_v2_focus_gate(
        false,
        true,
        start,
        grace,
        &mut armed,
        &mut focus_lost_at,
    ));
    assert!(armed);
    assert!(update_v2_focus_gate(
        true,
        false,
        start + Duration::from_millis(16),
        grace,
        &mut armed,
        &mut focus_lost_at,
    ));
    assert!(update_v2_focus_gate(
        false,
        false,
        start + Duration::from_millis(100),
        grace,
        &mut armed,
        &mut focus_lost_at,
    ));
    assert!(!update_v2_focus_gate(
        false,
        false,
        start + Duration::from_millis(700),
        grace,
        &mut armed,
        &mut focus_lost_at,
    ));

}

#[test]
fn hovering_the_frame_does_not_override_foreground_focus() {

    let start = Instant::now();
    let grace = Duration::from_millis(500);
    let mut armed = false;
    let mut focus_lost_at = None;
    let mut gate = |target, app, elapsed| {
        update_v2_focus_gate(target, app, start + Duration::from_millis(elapsed), grace, &mut armed, &mut focus_lost_at)
    };

    assert!(gate(true, false, 0));
    assert!(gate(false, false, 100));
    assert!(!gate(false, false, 700));
    assert!(gate(false, true, 1_000));
    assert!(gate(false, false, 1_100));
    assert!(!gate(false, false, 1_700));

}

#[test]
fn late_bootstrap_size_cannot_reopen_a_completed_dock() {

    let state = V2DockState::default();

    state.set_docked();
    state.drop_started.store(true, Ordering::Release);
    assert_eq!(state.set_compact(V2WindowMode::Bootstrap), None);

    assert!(!state.is_compact());
    assert!(state.boot_complete.load(Ordering::Acquire));
    assert!(state.drop_started.load(Ordering::Acquire));

}

#[test]
fn late_auth_check_size_cannot_shrink_a_completed_dock() {

    let state = V2DockState::default();

    state.set_docked();
    state.drop_started.store(true, Ordering::Release);
    assert_eq!(state.set_compact(V2WindowMode::AuthChecking), None);

    assert!(!state.is_compact());
    assert!(state.boot_complete.load(Ordering::Acquire));
    assert!(state.drop_started.load(Ordering::Acquire));

}

#[test]
fn returning_to_compact_mode_resets_the_dock_lifecycle() {

    let state = V2DockState::default();

    state.set_docked();
    state.drop_started.store(true, Ordering::Release);
    assert!(state.boot_complete.load(Ordering::Acquire));

    assert_eq!(state.set_compact(V2WindowMode::Login), Some(true));
    assert!(!state.boot_complete.load(Ordering::Acquire));
    assert!(!state.drop_started.load(Ordering::Acquire));
    assert!(state.is_compact());

}

#[test]
fn waiting_can_start_a_new_bootstrap_cycle() {

    let state = V2DockState::default();

    state.set_docked();
    state.drop_started.store(true, Ordering::Release);
    assert_eq!(state.set_compact(V2WindowMode::Waiting), Some(true));
    assert_eq!(state.set_compact(V2WindowMode::Bootstrap), Some(false));
    assert!(state.is_compact());
    assert!(!state.boot_complete.load(Ordering::Acquire));
    assert!(!state.drop_started.load(Ordering::Acquire));

}

#[test]
fn compact_auth_window_stays_locked_and_topmost_until_docked() {

    let state = V2DockState::default();

    for mode in [
        V2WindowMode::AuthChecking,
        V2WindowMode::Bootstrap,
        V2WindowMode::Login,
        V2WindowMode::Waiting,
    ] {

        state.set_compact(mode);
        assert!(state.locks_login_window());
        assert!(should_topmost_v2_window(state.locks_login_window(), false));

    }

    state.set_docked();
    assert!(!state.locks_login_window());
    assert!(should_topmost_v2_window(false, true));

}

#[test]
fn initial_visibility_is_always_reconciled() {

    assert!(should_sync_visibility(None, true));
    assert!(should_sync_visibility(None, false));
    assert!(!should_sync_visibility(Some(true), true));
    assert!(should_sync_visibility(Some(true), false));

}

#[test]
fn observed_window_visibility_overrides_the_cached_state() {

    assert_eq!(current_visibility(Some(true), Some(false)), Some(false));
    assert_eq!(current_visibility(Some(false), None), Some(false));

}

#[test]
fn compact_auth_window_stays_visible_without_shell_state() {

    assert!(should_show_v2_window(true, false, false, true));
    assert!(should_show_v2_window(true, false, false, false));

}

#[test]
fn insert_can_open_the_compact_bootstrapper_from_hidden() {

    assert!(can_toggle_v2_shell(true, false, true));
    assert!(!can_toggle_v2_shell(true, false, false));

}

#[test]
fn docked_gameplay_surface_still_follows_roblox_focus() {

    assert!(should_show_v2_window(false, false, true, true));
    assert!(!should_show_v2_window(false, false, false, true));

}

#[test]
fn a_pending_menu_request_opens_when_roblox_regains_focus() {

    assert_eq!(
        requested_v2_shell_state(false, true, false, true, true),
        Some(true)
    );
    assert_eq!(
        requested_v2_shell_state(false, true, false, false, true),
        None
    );
    assert_eq!(
        requested_v2_shell_state(false, true, false, true, false),
        None
    );
    assert_eq!(
        requested_v2_shell_state(true, true, false, true, true),
        None
    );

}

#[test]
fn returning_to_roblox_cannot_restore_a_stale_open_shell() {

    assert!(should_close_v2_shell(false, true, false));
    assert!(!should_close_v2_shell(false, true, true));
    assert!(!should_close_v2_shell(true, true, false));

}
