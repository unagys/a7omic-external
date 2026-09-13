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
        update_v2_focus_gate(
            target,
            app,
            start + Duration::from_millis(elapsed),
            grace,
            &mut armed,
            &mut focus_lost_at,
        )
    };

    assert!(gate(true, false, 0));
    assert!(gate(false, false, 100));
    assert!(!gate(false, false, 700));
    assert!(gate(false, true, 1_000));
    assert!(gate(false, false, 1_100));
    assert!(!gate(false, false, 1_700));
}

#[test]
fn returning_to_compact_mode_resets_the_dock_lifecycle() {
    let state = V2DockState::default();

    state.set_docked();
    state.drop_started.store(true, Ordering::Release);
    assert!(state.boot_complete.load(Ordering::Acquire));

    assert!(state.set_compact(V2WindowMode::Login));
    assert!(!state.boot_complete.load(Ordering::Acquire));
    assert!(!state.drop_started.load(Ordering::Acquire));
    assert!(state.is_compact());
}

#[test]
fn login_window_stays_locked_and_topmost_until_auth_moves_on() {
    let state = V2DockState::default();

    state.set_compact(V2WindowMode::Login);

    assert!(state.locks_login_window());
    assert!(should_topmost_v2_window(true, false, false));

    state.set_compact(V2WindowMode::Bootstrap);

    assert!(!state.locks_login_window());
    assert!(!should_topmost_v2_window(false, false, true));

    state.set_docked();

    assert!(!state.locks_login_window());
    assert!(should_topmost_v2_window(false, true, true));
    assert!(!should_topmost_v2_window(false, true, false));
}

#[test]
fn initial_visibility_is_always_reconciled() {
    assert!(should_sync_visibility(None, true));
    assert!(should_sync_visibility(None, false));
    assert!(!should_sync_visibility(Some(true), true));
    assert!(should_sync_visibility(Some(true), false));
}

#[test]
fn insert_toggles_the_v2_shell_once_per_press() {
    let mut key_was_down = false;

    assert_eq!(
        next_v2_shell_state(
            true,
            true,
            false,
            FeatureMode::Toggle,
            true,
            &mut key_was_down,
        ),
        Some(false)
    );
    assert_eq!(
        next_v2_shell_state(
            false,
            true,
            false,
            FeatureMode::Toggle,
            true,
            &mut key_was_down,
        ),
        None
    );
    assert_eq!(
        next_v2_shell_state(
            false,
            false,
            false,
            FeatureMode::Toggle,
            true,
            &mut key_was_down,
        ),
        None
    );
    assert_eq!(
        next_v2_shell_state(
            false,
            false,
            true,
            FeatureMode::Toggle,
            true,
            &mut key_was_down,
        ),
        Some(true)
    );
}

#[test]
fn menu_press_while_input_is_captured_is_consumed() {
    let mut key_was_down = false;

    assert_eq!(
        next_v2_shell_state(
            false,
            true,
            false,
            FeatureMode::Toggle,
            false,
            &mut key_was_down,
        ),
        None
    );
    assert_eq!(
        next_v2_shell_state(
            false,
            true,
            false,
            FeatureMode::Toggle,
            true,
            &mut key_was_down,
        ),
        None
    );
    assert_eq!(
        next_v2_shell_state(
            false,
            false,
            false,
            FeatureMode::Toggle,
            true,
            &mut key_was_down,
        ),
        None
    );
    assert_eq!(
        next_v2_shell_state(
            false,
            true,
            false,
            FeatureMode::Toggle,
            true,
            &mut key_was_down,
        ),
        Some(true)
    );
}

#[test]
fn hold_menu_opens_on_a_fresh_press_and_closes_on_release() {
    let mut key_was_down = false;

    assert_eq!(
        next_v2_shell_state(
            false,
            true,
            false,
            FeatureMode::Hold,
            true,
            &mut key_was_down,
        ),
        Some(true)
    );
    assert_eq!(
        next_v2_shell_state(
            true,
            true,
            false,
            FeatureMode::Hold,
            true,
            &mut key_was_down,
        ),
        None
    );
    assert_eq!(
        next_v2_shell_state(
            true,
            false,
            false,
            FeatureMode::Hold,
            false,
            &mut key_was_down,
        ),
        Some(false)
    );
}

#[test]
fn roblox_focus_does_not_open_the_compact_bootstrapper() {
    assert!(!should_show_v2_window(true, false, true, true));
    assert!(should_show_v2_window(true, true, true, true));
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
fn returning_to_roblox_cannot_restore_a_stale_open_shell() {
    assert!(should_close_v2_shell(false, true, false));
    assert!(!should_close_v2_shell(false, true, true));
    assert!(!should_close_v2_shell(true, true, false));
}
