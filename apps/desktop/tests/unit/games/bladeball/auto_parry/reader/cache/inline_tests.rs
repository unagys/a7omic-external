use super::{
    ReadCache, fury_counter_is_decisive, fury_counter_name, fury_counter_progressed, parse_slashes_fury_counter,
    resolve_fury_counter,
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[test]
fn missing_counter_uses_only_a_recent_nonterminal_read() {

    struct MissingLabel;
    impl crate::process::ProcessIo for MissingLabel {
        fn read_bytes(&self, _: usize, buffer: &mut [u8]) -> Result<(), crate::process::ProcessError> {

            buffer.fill(0);
            Ok(())

        }
    }

    let now = super::Instant::now();
    let mut cache = super::ReadCache {
        slashes_fury_scope: (1, 2, 3),
        slashes_fury_counter_value: Some(1),
        slashes_fury_counter_observed_at: Some(now),
        slashes_fury_scanned_at: Some(now),
        ..Default::default()
    };
    assert_eq!(
        cache.read_slashes_fury_counter(
            &MissingLabel,
            1,
            2,
            3,
            true,
            now + super::Duration::from_millis(50)
        ),
        Some(1)
    );
    assert_eq!(
        cache.read_slashes_fury_counter(
            &MissingLabel,
            1,
            2,
            3,
            true,
            now + super::Duration::from_millis(151)
        ),
        None
    );
    cache.slashes_fury_counter_value = Some(32);
    cache.slashes_fury_counter_observed_at = Some(now + super::Duration::from_millis(170));
    assert_eq!(
        cache.read_slashes_fury_counter(
            &MissingLabel,
            1,
            2,
            3,
            true,
            now + super::Duration::from_millis(180)
        ),
        Some(35)
    );
    cache.clear_slashes_fury_counter();
    assert_eq!(cache.slashes_fury_counter_value, None);

}

#[test]
fn missing_fury_label_never_scans_on_the_control_thread() {

    struct CountingProcess(AtomicUsize);
    impl crate::process::ProcessIo for CountingProcess {
        fn read_bytes(&self, _: usize, buffer: &mut [u8]) -> Result<(), crate::process::ProcessError> {

            self.0.fetch_add(1, Ordering::Relaxed);
            buffer.fill(0);
            Ok(())

        }
    }
    let process = CountingProcess(AtomicUsize::new(0));
    let mut cache = super::ReadCache::default();
    assert_eq!(
        cache.read_slashes_fury_counter(
            &process,
            0x1000,
            0x2000,
            0x3000,
            true,
            super::Instant::now()
        ),
        None
    );
    assert_eq!(
        process.0.load(Ordering::Relaxed),
        0,
        "counter discovery blocked the control thread with remote reads"
    );

}

#[test]
fn fury_counter_accepts_only_a_plain_bounded_number() {

    assert_eq!(parse_slashes_fury_counter(" 34 "), Some(34));
    assert_eq!(parse_slashes_fury_counter("35"), Some(35));
    assert_eq!(parse_slashes_fury_counter("34/35"), Some(34));
    assert_eq!(parse_slashes_fury_counter("34x"), Some(34));
    assert_eq!(parse_slashes_fury_counter("36"), None);
    assert_eq!(parse_slashes_fury_counter("36/35"), None);
    assert_eq!(parse_slashes_fury_counter("Level 7"), None);

}

#[test]
fn fury_counter_context_rejects_unrelated_numeric_labels() {

    assert!(fury_counter_name("FuryCounter"));
    assert!(fury_counter_name("slashes combo"));
    assert!(!fury_counter_name("Ability"));
    assert!(!fury_counter_name("Cooldown"));

}

#[test]
fn fury_counter_requires_context_or_live_progress() {

    assert!(!fury_counter_progressed(None, 0, false));
    assert!(!fury_counter_progressed(Some(0), 0, false));
    assert!(fury_counter_progressed(Some(0), 4, false));
    assert!(fury_counter_progressed(None, 0, true));

}

#[test]
fn fury_counter_only_short_circuits_on_exact_context() {

    assert!(fury_counter_is_decisive(true, false, false));
    assert!(fury_counter_is_decisive(false, true, true));
    assert!(!fury_counter_is_decisive(false, true, false));
    assert!(!fury_counter_is_decisive(false, false, true));

}

#[test]
fn fury_counter_disappearance_finishes_the_brake_zone() {

    assert_eq!(resolve_fury_counter(Some(31), None), None);
    assert_eq!(resolve_fury_counter(Some(32), None), Some(35));
    assert_eq!(resolve_fury_counter(Some(34), None), Some(35));
    assert_eq!(resolve_fury_counter(Some(24), Some(7)), Some(24));
    assert_eq!(resolve_fury_counter(Some(35), Some(0)), Some(0));

}

#[test]
fn stale_terminal_label_does_not_extend_the_fury_return_window() {

    let now = Instant::now();
    let cache = ReadCache {
        slashes_fury_counter_value: Some(35),
        slashes_fury_counter_observed_at: Some(now),
        slashes_fury_terminal_seen: true,
        slashes_fury_terminal_at: Some(now - Duration::from_secs(3)),
        ..Default::default()
    };
    assert!(!cache.fury_release_recent(now));
    let recent = ReadCache {
        slashes_fury_terminal_at: Some(now - Duration::from_millis(500)),
        ..cache
    };
    assert!(recent.fury_release_recent(now));

}
