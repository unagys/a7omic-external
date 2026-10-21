use super::*;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn stable_keys_reuse_the_guard_without_calling_the_factory() {

    let mut keys = FeatureKeys::default();
    let calls = Cell::new(0);
    let first = keys.combat_input_guard(7, 51, 101, Some(GameProfile::BladeBall), "session_a", || {

        calls.set(calls.get() + 1);
        Arc::new(|| true)

    });
    for _ in 0..16 {

        let next = keys.combat_input_guard(7, 51, 101, Some(GameProfile::BladeBall), "session_a", || {
            panic!("stable captures must not construct a new guard")
        });
        assert!(Arc::ptr_eq(&first, &next));
        assert!(next());

    }
    assert_eq!(calls.get(), 1);

}

#[test]
fn each_changed_capture_replaces_the_entry_without_mutating_old_guards() {

    let changes = [
        (8, 51, 101, Some(GameProfile::BladeBall), "session_a"),
        (7, 52, 101, Some(GameProfile::BladeBall), "session_a"),
        (7, 51, 102, Some(GameProfile::BladeBall), "session_a"),
        (7, 51, 101, None, "session_a"),
        (7, 51, 101, Some(GameProfile::Universal), "session_a"),
        (7, 51, 101, Some(GameProfile::BladeBall), "session_b"),
    ];
    for (revision, pid, hwnd, profile, generation) in changes {

        let mut keys = FeatureKeys::default();
        let calls = Cell::new(0);
        let old = keys.combat_input_guard(7, 51, 101, Some(GameProfile::BladeBall), "session_a", || {

            calls.set(calls.get() + 1);
            Arc::new(|| true)

        });
        let next = keys.combat_input_guard(revision, pid, hwnd, profile, generation, || {

            calls.set(calls.get() + 1);
            let generation = generation.to_string();
            Arc::new(move || {
                revision == 7
                    && pid == 51
                    && hwnd == 101
                    && profile == Some(GameProfile::BladeBall)
                    && generation == "session_a"
            })

        });
        assert!(!Arc::ptr_eq(&old, &next));
        assert!(old());
        assert!(!next());
        assert_eq!(calls.get(), 2);
        let repeated = keys.combat_input_guard(revision, pid, hwnd, profile, generation, || {
            panic!("the replacement must become the only cached entry")
        });
        assert!(Arc::ptr_eq(&next, &repeated));
        assert!(!repeated());

    }

}

#[test]
fn hits_keep_live_reads_and_reset_keeps_the_old_owner_separate() {

    let mut keys = FeatureKeys::default();
    let allowed = Arc::new(AtomicBool::new(true));
    let current = allowed.clone();
    let old = keys.combat_input_guard(7, 51, 101, Some(GameProfile::BladeBall), "session_a", || {
        Arc::new(move || current.load(Ordering::Acquire))
    });
    let cached = keys.combat_input_guard(7, 51, 101, Some(GameProfile::BladeBall), "session_a", || {
        panic!("live permission changes do not reconstruct immutable captures")
    });
    assert!(Arc::ptr_eq(&old, &cached));
    assert!(cached());
    allowed.store(false, Ordering::Release);
    assert!(!cached());
    allowed.store(true, Ordering::Release);
    assert!(cached());
    allowed.store(false, Ordering::Release);

    keys = FeatureKeys::default();
    let next = keys.combat_input_guard(7, 51, 101, Some(GameProfile::BladeBall), "session_a", || {
        Arc::new(|| true)
    });
    assert!(!Arc::ptr_eq(&old, &next));
    assert!(!old());
    assert!(next());

}
