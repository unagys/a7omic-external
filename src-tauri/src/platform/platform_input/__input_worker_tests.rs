use std::time::Duration;

use super::*;
use crate::platform::platform_input::{MouseButton, PhysicalKey};

#[test]
fn simultaneous_mouse_and_key_releases_keep_the_same_deadline() {
    let now = Instant::now();
    let due = now + Duration::from_millis(15);
    let mouse = MouseRelease::default()
        .claim(MouseButton::Right, 1)
        .unwrap();
    let key = KeyboardRelease::default()
        .claim(
            PhysicalKey {
                scan_code: 0x39,
                extended: false,
            },
            2,
        )
        .unwrap();
    let mut pending = Releases::default();
    pending.insert(ReleaseCommand::Button {
        claim: mouse,
        deadline: due,
    });
    pending.insert(ReleaseCommand::Keyboard {
        claim: key,
        deadline: due,
    });
    assert!(pending.take_due(now).is_none());
    assert_eq!(pending.next(), Some(due));
    assert_eq!(deadline(pending.take_due(due).unwrap()), Some(due));
    assert_eq!(deadline(pending.take_due(due).unwrap()), Some(due));
    assert!(pending.next().is_none());
}

#[test]
fn earlier_release_is_not_delayed_by_a_previously_queued_long_hold() {
    let now = Instant::now();
    let mouse = MouseRelease::default()
        .claim(MouseButton::Right, 1)
        .unwrap();
    let mut pending = Releases::default();
    pending.insert(ReleaseCommand::Mouse {
        claim: super::PrimaryClaim {
            owner: crate::platform::platform_input::PrimaryInputOwner::Legacy,
            generation: 2,
        },
        deadline: now + Duration::from_millis(100),
    });
    pending.insert(ReleaseCommand::Button {
        claim: mouse,
        deadline: now + Duration::from_millis(15),
    });
    assert!(matches!(
        pending.take_due(now + Duration::from_millis(15)),
        Some(ReleaseCommand::Button { .. })
    ));
    assert_eq!(pending.next(), Some(now + Duration::from_millis(100)));
}

#[test]
fn cancelled_owner_is_replaced_and_duplicate_retry_cannot_postpone_release() {
    let now = Instant::now();
    let release = MouseRelease::default();
    let first = release.claim(MouseButton::Right, 1).unwrap();
    let mut pending = Releases::default();
    pending.insert(ReleaseCommand::Button {
        claim: first,
        deadline: now + Duration::from_millis(100),
    });
    release.abandon(first);
    let next = release.claim(MouseButton::Back, 2).unwrap();
    let due = now + Duration::from_millis(15);
    pending.insert(ReleaseCommand::Button {
        claim: next,
        deadline: due,
    });
    pending.insert(ReleaseCommand::Button {
        claim: next,
        deadline: now + Duration::from_millis(500),
    });
    assert_eq!(pending.next(), Some(due));
    assert!(
        matches!(pending.take_due(due), Some(ReleaseCommand::Button { claim, .. }) if claim == next)
    );
}
