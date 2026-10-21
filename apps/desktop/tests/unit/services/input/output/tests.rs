use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT_KEYBOARD, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, VIRTUAL_KEY,
};

use super::PhysicalKey;
use super::keyboard::{keyboard_input, synthetic_keyboard_marker};
use super::pulse::key_pulse_gate;
use super::release::KeyboardRelease;

#[test]
fn post_worker_drain_retries_the_local_primary_and_preserves_a_sibling_claim() {

    use super::primary::{PrimaryClaim, PrimaryRelease};
    use super::{AuthControl, AuthService, PrimaryAcquireOutcome, PrimaryInputOwner};

    let release = PrimaryRelease::default();
    let observer = release.sibling();
    let mut input = super::WindowsInput::with_primary_release(AuthService::new(AuthControl::default()), release);
    let _ = input.release_sender.send(super::ReleaseCommand::Stop);
    input.release_worker.take().unwrap().join().unwrap();
    let PrimaryAcquireOutcome::Acquired(token) = input.primary_release.claim(PrimaryInputOwner::V2) else {
        panic!("local primary claim was not acquired");
    };
    assert!(input.owns_primary_claim(token));
    let claim = PrimaryClaim { owner: token.owner, generation: token.generation };
    assert_eq!(input.primary_release.begin_release(claim), Ok(()));
    let mut attempts = 0;

    input.drain_owned_after_worker_with(
        |_| panic!("the primary claim must not use the held-input release path"),
        |input| {

            assert_eq!(
                unsafe { input.Anonymous.mi }.dwFlags,
                windows::Win32::UI::Input::KeyboardAndMouse::MOUSEEVENTF_LEFTUP
            );
            attempts += 1;
            attempts >= 3

        },
    );

    assert_eq!(attempts, 3);
    assert_eq!(input.primary_release.local_current(), None);
    assert_eq!(input.primary_release_error(PrimaryInputOwner::V2), None);
    assert!(!observer.busy());

    let foreign_release = PrimaryRelease::default();
    let sibling = foreign_release.sibling();
    let mut foreign_input =
        super::WindowsInput::with_primary_release(AuthService::new(AuthControl::default()), foreign_release);
    let _ = foreign_input.release_sender.send(super::ReleaseCommand::Stop);
    foreign_input.release_worker.take().unwrap().join().unwrap();
    let PrimaryAcquireOutcome::Acquired(foreign) = sibling.claim(PrimaryInputOwner::Legacy) else {
        panic!("sibling primary claim was not acquired");
    };
    let foreign_claim = PrimaryClaim { owner: foreign.owner, generation: foreign.generation };
    let mut foreign_attempts = 0;

    foreign_input.drain_owned_after_worker_with(
        |_| panic!("the sibling primary claim must not use the held-input release path"),
        |_| {

            foreign_attempts += 1;
            true

        },
    );

    assert_eq!(foreign_attempts, 0);
    assert_eq!(sibling.current(), Some(foreign_claim));
    sibling.abandon(foreign_claim);

}

#[test]
fn idle_client_quiesce_and_release_preserve_a_sibling_primary_claim() {

    use super::primary::PrimaryRelease;
    use super::{AuthControl, AuthService, InputSink, PrimaryAcquireOutcome, PrimaryInputOwner};

    let first_release = PrimaryRelease::default();
    let second_release = first_release.sibling();
    let auth = AuthService::new(AuthControl::default());
    let mut first = super::WindowsInput::with_primary_release(auth.clone(), first_release);
    let second = super::WindowsInput::with_primary_release(auth, second_release);
    let PrimaryAcquireOutcome::Acquired(token) = second.primary_release.claim(PrimaryInputOwner::V2) else {
        panic!("second client primary claim was not acquired");
    };
    let claim = super::primary::PrimaryClaim { owner: token.owner, generation: token.generation };

    first.release_mouse();
    assert!(first.quiesce_owned().is_ok());
    assert!(!first.owns_primary_claim(token));
    assert!(second.owns_primary_claim(token));
    assert_eq!(
        first.release_primary(PrimaryInputOwner::V2),
        Ok(super::PrimaryReleaseOutcome::Foreign(token))
    );
    assert_eq!(first.primary_release.local_current(), None);
    assert_eq!(first.primary_release.current(), Some(claim));
    assert_eq!(second.primary_release.local_current(), Some(claim));

    second.primary_release.abandon(claim);

}

#[test]
fn failed_macro_up_keeps_the_global_blocker_until_retry_succeeds() {

    use super::primary::{PrimaryBlocker, PrimaryRelease};
    use super::{AuthControl, AuthService};

    let release = PrimaryRelease::default();
    let observer = release.sibling();
    let mut input = super::WindowsInput::with_primary_release(AuthService::new(AuthControl::default()), release);
    let claim = input
        .primary_release
        .claim_blocker(PrimaryBlocker::MacroReplay)
        .expect("macro replay blocker was not acquired");
    input.replay_buttons = 1;

    input.release_replay_with(|_| false);
    assert_eq!(input.replay_buttons, 1);
    assert!(input.primary_release.owns_blocker(claim));
    assert!(observer.busy());

    input.release_replay_with(|_| true);
    assert_eq!(input.replay_buttons, 0);
    assert!(!input.primary_release.owns_blocker(claim));
    assert!(!observer.busy());

}

#[test]
fn held_left_blocks_every_primary_down_without_weakening_owner_scoped_release() {

    assert_eq!(
        super::primary_down_gate(true, false),
        Err(super::PrimaryAcquireOutcome::Held)
    );
    assert_eq!(
        super::primary_down_gate(false, true),
        Err(super::PrimaryAcquireOutcome::Held)
    );
    assert_eq!(super::primary_down_gate(false, false), Ok(()));

    let release = super::primary::PrimaryRelease::default();
    let super::PrimaryAcquireOutcome::Acquired(token) = release.claim(super::PrimaryInputOwner::GameRuntime) else {
        panic!("game runtime claim was not acquired");
    };
    assert_eq!(
        release.claim(super::PrimaryInputOwner::V2),
        super::PrimaryAcquireOutcome::Busy(token)
    );

}

#[test]
fn macro_left_and_exact_primary_owners_never_disturb_each_other() {

    use super::{PrimaryAcquireOutcome, PrimaryInputOwner};

    let owners = [
        PrimaryInputOwner::Legacy,
        PrimaryInputOwner::V2,
        PrimaryInputOwner::GameRuntime,
        PrimaryInputOwner::SessionTools,
        PrimaryInputOwner::MousePulse,
    ];
    let replay_buttons = 1_u8;
    let release = super::primary::PrimaryRelease::default();
    for owner in owners {

        assert_eq!(
            super::claim_primary(&release, owner, false, replay_buttons & 1 != 0,),
            PrimaryAcquireOutcome::Held
        );
        assert_eq!(release.owner(), None);
        assert_eq!(replay_buttons, 1);

    }

    for owner in owners {

        let release = super::primary::PrimaryRelease::default();
        let PrimaryAcquireOutcome::Acquired(token) = release.claim(owner) else {
            panic!("primary owner was not acquired");
        };
        assert_eq!(
            super::replay_left_down_gate(release.busy()),
            Err("primary mouse input is already held")
        );
        assert_eq!(release.owner(), Some(owner));
        let claim = super::primary::PrimaryClaim { owner: token.owner, generation: token.generation };
        assert_eq!(release.begin_release(claim), Ok(()));
        release.finish_release(claim, true);

    }

}

#[test]
fn mouse_pulse_keeps_busy_in_flight_and_replay_contention_typed() {

    use super::{PrimaryAcquireOutcome, PrimaryInputOwner};

    let release = super::primary::PrimaryRelease::default();
    let PrimaryAcquireOutcome::Acquired(legacy) = release.claim(PrimaryInputOwner::Legacy) else {
        panic!("legacy claim was not acquired");
    };
    assert_eq!(
        super::claim_primary(&release, PrimaryInputOwner::MousePulse, false, false),
        PrimaryAcquireOutcome::Busy(legacy)
    );
    let claim = super::primary::PrimaryClaim { owner: legacy.owner, generation: legacy.generation };
    assert_eq!(release.begin_release(claim), Ok(()));
    assert_eq!(
        super::claim_primary(&release, PrimaryInputOwner::MousePulse, false, false),
        PrimaryAcquireOutcome::InFlight(legacy)
    );
    release.finish_release(claim, true);
    assert_eq!(
        super::claim_primary(&release, PrimaryInputOwner::MousePulse, false, true),
        PrimaryAcquireOutcome::Held
    );
    assert_eq!(release.owner(), None);

}

#[test]
fn mouse_bindings_keep_their_button_and_do_not_become_keyboard_scan_codes() {

    use super::{InputRequest, MouseButton, bound_input};
    for (key, button) in [
        (0x01, MouseButton::Left),
        (0x02, MouseButton::Right),
        (0x04, MouseButton::Middle),
        (0x05, MouseButton::Back),
        (0x06, MouseButton::Forward),
    ] {
        assert_eq!(
            bound_input(key, 15, 100, super::PrimaryInputOwner::GameRuntime).unwrap(),
            InputRequest::TimedMouse {
                owner: super::PrimaryInputOwner::GameRuntime,
                button,
                release_ms: 15,
                target_hwnd: 100
            },
        );
    }
    assert!(matches!(
        bound_input(0x46, 15, 100, super::PrimaryInputOwner::GameRuntime),
        Ok(InputRequest::TimedKey { .. })
    ));
    assert!(bound_input(0x02, 0, 100, super::PrimaryInputOwner::GameRuntime).is_err());
    assert!(bound_input(0x02, 15, 0, super::PrimaryInputOwner::GameRuntime).is_err());

}

#[test]
fn right_and_extra_buttons_use_matching_release_events_without_cursor_movement() {

    use super::mouse::button_input;
    use super::{synthetic_mouse_marker, MouseButton};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT_MOUSE, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP,
    };

    for (button, down_flag, up_flag, data) in [
        (MouseButton::Right, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        (MouseButton::Middle, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        (MouseButton::Back, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
        (MouseButton::Forward, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
    ] {
        for (released, flag) in [(false, down_flag), (true, up_flag)] {

            let input = button_input(button, released);
            assert_eq!(input.r#type, INPUT_MOUSE);
            // the input discriminator above selects the mouse union member.
            let mouse = unsafe { input.Anonymous.mi };
            assert_eq!(mouse.dwFlags, flag);
            assert_eq!(mouse.mouseData, data);
            assert_eq!((mouse.dx, mouse.dy), (0, 0));
            assert_eq!(mouse.dwExtraInfo, synthetic_mouse_marker);

        }
    }

}

#[test]
fn mouse_release_preserves_the_button_and_rejects_stale_ownership() {

    use super::MouseButton;
    use super::mouse_release::MouseRelease;

    let release = MouseRelease::default();
    let first = release.claim(MouseButton::Right, 1).unwrap();
    assert!(release.claim(MouseButton::Middle, 2).is_none());
    assert!(release.begin_release(first));
    release.finish_release(first, false);
    assert_eq!(release.current(), Some(first));
    assert!(release.begin_release(first));
    release.finish_release(first, true);
    let next = release.claim(MouseButton::Back, 3).unwrap();
    assert!(!release.begin_release(first));
    release.finish_release(first, true);
    assert_eq!(release.current(), Some(next));
    assert_eq!(next.button, MouseButton::Back);
    release.abandon(next);
    assert_eq!(release.current(), None);

}

#[test]
fn bound_mouse_rejects_other_windows_and_user_held_buttons() {

    use super::mouse::mouse_gate;

    assert!(mouse_gate(100, 100, false).is_ok());
    assert!(mouse_gate(0, 0, false).is_err());
    assert!(mouse_gate(100, 200, false).is_err());
    assert!(mouse_gate(100, 100, true).is_err());

}

#[test]
fn foreground_game_does_not_own_input_over_another_window() {

    use windows::Win32::Foundation::{POINT, RECT};
    use super::cursor::target_gate;

    let point = POINT { x: 320, y: 180 };
    let client = RECT { left: 0, top: 0, right: 640, bottom: 360 };
    assert!(target_gate(100, 100, 100, point, client));
    assert!(!target_gate(100, 100, 200, point, client));
    assert!(!target_gate(100, 100, 0, point, client));
    assert!(!target_gate(100, 200, 100, point, client));
    assert!(!target_gate(0, 0, 0, point, client));
    assert!(!super::target_input_ready(0));

}

#[test]
fn target_input_stops_at_client_edges_and_title_bar() {

    use windows::Win32::Foundation::{POINT, RECT};
    use super::cursor::target_gate;

    let client = RECT { left: 0, top: 0, right: 640, bottom: 360 };
    for (x, y, allowed) in [
        (0, 0, true),
        (639, 359, true),
        (640, 100, false),
        (100, 360, false),
        (-1, 100, false),
        (100, -1, false),
    ] {
        assert_eq!(target_gate(100, 100, 100, POINT { x, y }, client), allowed, "cursor {x},{y}");
    }
    assert!(!target_gate(100, 100, 100, POINT::default(), RECT::default()));

}

#[test]
fn keyboard_gate_reads_only_current_focus_and_rejects_a_changed_target() {

    use std::cell::Cell;
    use super::cursor::foreground_gate;

    for (target, foreground, expected, foreground_reads) in
        [(100, 100, true, 1), (0, 0, false, 0), (100, 200, false, 1), (100, 0, false, 1)]
    {

        let focus_reads = Cell::new(0);
        let allowed = foreground_gate(target, || {

            focus_reads.set(focus_reads.get() + 1);
            foreground

        });
        assert_eq!(allowed, expected);
        assert_eq!(focus_reads.get(), foreground_reads);

    }

    let foreground = Cell::new(100);
    assert!(foreground_gate(100, || foreground.get()));
    foreground.set(200);
    assert!(!foreground_gate(100, || foreground.get()));

}

const __q_key: PhysicalKey = PhysicalKey { scan_code: 0x10, extended: false };

#[test]
fn keyboard_pulse_uses_scan_codes_and_accepts_the_exact_target() {

    let key = PhysicalKey { scan_code: 0x39, extended: false };
    let down = keyboard_input(key, false);
    let up = keyboard_input(key, true);
    let down_key = unsafe { down.Anonymous.ki };
    let up_key = unsafe { up.Anonymous.ki };

    assert_eq!(down.r#type, INPUT_KEYBOARD);
    assert_eq!(down_key.wVk, VIRTUAL_KEY(0));
    assert_eq!(down_key.wScan, 0x39);
    assert_eq!(down_key.dwFlags, KEYEVENTF_SCANCODE);
    assert_eq!(down_key.dwExtraInfo, synthetic_keyboard_marker);
    assert_eq!(up_key.dwFlags, KEYEVENTF_SCANCODE | KEYEVENTF_KEYUP);
    assert_eq!(up_key.dwExtraInfo, synthetic_keyboard_marker);
    let extended = keyboard_input(PhysicalKey { scan_code: 0x1d, extended: true }, false);
    assert_eq!(
        unsafe { extended.Anonymous.ki }.dwFlags,
        KEYEVENTF_SCANCODE | KEYEVENTF_EXTENDEDKEY
    );
    assert_eq!(key_pulse_gate(__q_key, 100, 100, false), Ok(()));

}

#[test]
fn failed_release_keeps_ownership_and_bad_pulse_gates_fail_closed() {

    let release = KeyboardRelease::default();
    let first = release.claim(__q_key, 1).unwrap();
    assert!(release.begin_release(first));
    release.finish_release(first, false);
    assert_eq!(release.current(), Some(first));
    assert!(release.begin_release(first));
    release.finish_release(first, true);
    assert_eq!(release.current(), None);
    let second = release.claim(__q_key, 2).unwrap();
    assert!(!release.owns(first));
    assert!(!release.begin_release(first));
    release.finish_release(first, true);
    assert_eq!(release.current(), Some(second));
    assert!(release.begin_release(second));
    release.finish_release(second, false);
    assert_eq!(release.current(), Some(second));
    assert!(release.begin_release(second));
    release.finish_release(second, true);
    assert_eq!(release.current(), None);

    assert_eq!(
        key_pulse_gate(
            PhysicalKey {
                scan_code: 0,
                extended: false,
            },
            100,
            100,
            false,
        ),
        Err("keyboard input target is unavailable")
    );
    assert_eq!(
        key_pulse_gate(__q_key, 0, 0, false),
        Err("keyboard input target is unavailable")
    );
    assert_eq!(
        key_pulse_gate(__q_key, 100, 200, false),
        Err("keyboard input target is not foreground")
    );
    assert_eq!(
        key_pulse_gate(__q_key, 100, 100, true),
        Err("keyboard input key is already physically pressed")
    );

}
