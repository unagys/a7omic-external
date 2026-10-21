use super::*;

#[cfg(test)]
#[test]
fn vd_aim_yields_to_action_holds_and_release_contention() {

    let held = HeldInput::default();
    assert!(!held.action_pending());
    let mut slot = held.0.lock().unwrap();
    assert!(held.action_pending());
    *slot = Some(Hold {
        token: 1,
        virtual_key: 0x10,
        key: HeldKey::Keyboard(PhysicalKey { scan_code: 42, extended: false }),
        target: 1,
        expires: Instant::now(),
        releasing: false,
        movement: true,
        primary_blocker: None,
    });
    drop(slot);
    assert!(!held.action_pending());
    held.0.lock().unwrap().as_mut().unwrap().movement = false;
    assert!(held.action_pending());
    let mut slot = held.0.lock().unwrap();
    slot.as_mut().unwrap().movement = true;
    slot.as_mut().unwrap().releasing = true;
    drop(slot);
    assert!(held.action_pending());
    *held.0.lock().unwrap() = None;
    assert!(!held.action_pending());

}

#[cfg(test)]
#[test]
fn post_worker_drain_retries_the_local_left_hold_and_preserves_a_sibling_blocker() {

    use crate::auth_services::{AuthControl, AuthService};

    let release = PrimaryRelease::default();
    let observer = release.sibling();
    let mut input = WindowsInput::with_primary_release(AuthService::new(AuthControl::default()), release);
    let _ = input.release_sender.send(ReleaseCommand::Stop);
    input.release_worker.take().unwrap().join().unwrap();
    let blocker = input
        .primary_release
        .claim_blocker(PrimaryBlocker::GameHold)
        .expect("local left hold blocker was not acquired");
    *input.held_input.0.lock().unwrap() = Some(Hold {
        token: 41,
        virtual_key: 0x01,
        key: HeldKey::Mouse(MouseButton::Left),
        target: 1,
        expires: Instant::now(),
        releasing: true,
        movement: false,
        primary_blocker: Some(blocker),
    });
    let mut attempts = 0;

    input.drain_owned_after_worker_with(
        |release| {

            assert_eq!(
                unsafe { release.Anonymous.mi }.dwFlags,
                windows::Win32::UI::Input::KeyboardAndMouse::MOUSEEVENTF_LEFTUP
            );
            attempts += 1;
            attempts >= 3

        },
        |_| panic!("the held-input blocker must not use the primary release path"),
    );

    assert_eq!(attempts, 3);
    assert_eq!(input.held_input.token(), None);
    assert_eq!(input.primary_release.local_blocker(), None);
    assert!(!observer.busy());

    let foreign_release = PrimaryRelease::default();
    let sibling = foreign_release.sibling();
    let mut foreign_input =
        WindowsInput::with_primary_release(AuthService::new(AuthControl::default()), foreign_release);
    let _ = foreign_input.release_sender.send(ReleaseCommand::Stop);
    foreign_input.release_worker.take().unwrap().join().unwrap();
    let foreign_blocker =
        sibling.claim_blocker(PrimaryBlocker::GameHold).expect("sibling left hold blocker was not acquired");
    *foreign_input.held_input.0.lock().unwrap() = Some(Hold {
        token: 42,
        virtual_key: 0x01,
        key: HeldKey::Mouse(MouseButton::Left),
        target: 1,
        expires: Instant::now(),
        releasing: false,
        movement: false,
        primary_blocker: Some(foreign_blocker),
    });
    let mut foreign_attempts = 0;

    foreign_input.drain_owned_after_worker_with(
        |_| {

            foreign_attempts += 1;
            true

        },
        |_| panic!("the sibling blocker must not use the primary release path"),
    );

    assert_eq!(foreign_attempts, 0);
    assert_eq!(foreign_input.held_input.token(), None);
    assert!(sibling.owns_blocker(foreign_blocker));
    sibling.abandon_blocker(foreign_blocker);

}
