use super::*;

#[test]
fn signed_time_uses_a_monotonic_anchor() {

    let clock = AuthClock::default();
    let now_ms = 4_000;

    clock.accept_signed_at(1_000, now_ms).unwrap();

    assert_eq!(clock.now_at(now_ms).unwrap(), 1_000);
    assert_eq!(clock.now_at(now_ms + 5_000).unwrap(), 1_005);
    clock.accept_signed_at(1_004, now_ms + 5_000).unwrap();
    assert_eq!(clock.now_at(now_ms + 5_000).unwrap(), 1_005);
    assert_eq!(clock.now_at(now_ms + 2_000).unwrap(), 1_005);

}

#[test]
fn signed_time_rejects_rollback() {

    let clock = AuthClock::default();
    let now_ms = 4_000;

    clock.accept_signed_at(1_000, now_ms).unwrap();

    assert!(clock.accept_signed_at(999, now_ms).is_err());
    assert!(clock.accept_signed_at(1_000, now_ms).is_ok());
    assert!(clock.accept_signed_at(1_001, now_ms).is_ok());

}

#[test]
fn first_signed_time_replaces_the_untrusted_local_floor() {

    let clock = AuthClock::default();
    let now_ms = 4_000;
    {

        let mut state = clock.inner.write();
        state.last_output_s = 9_999;

    }

    clock.accept_signed_at(1_000, now_ms).unwrap();

    assert_eq!(clock.now_at(now_ms).unwrap(), 1_000);
    assert_eq!(clock.now_at(now_ms + 3_000).unwrap(), 1_003);

}
