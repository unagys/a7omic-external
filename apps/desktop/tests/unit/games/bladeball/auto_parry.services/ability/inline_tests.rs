use super::*;

#[derive(Default)]
struct Unavailable {
    reads: std::sync::atomic::AtomicUsize,
}

impl ProcessIo for Unavailable {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Err(ProcessError::PartialTransfer { address, actual: 0, expected: buffer.len() })

    }
}

#[test]
fn disabling_aerodynamic_releases_protection_without_reading_memory() {

    let process = Unavailable::default();
    let now = Instant::now();
    let mut runtime = AerodynamicRuntime::default();
    assert!(runtime.protection.update(7, true, now));
    let decision = runtime.evaluate(&process, 7, None, false, now);
    assert_eq!(decision.active, Some(false));
    assert!(!decision.protected);
    assert_eq!(process.reads.load(std::sync::atomic::Ordering::Relaxed), 0);
    assert!(!runtime.protection.balls[&7].active);

}

#[test]
fn failed_aerodynamic_refresh_cannot_reuse_an_old_clear_signal() {

    let process = Unavailable::default();
    let now = Instant::now();
    let mut runtime = AerodynamicRuntime::default();
    runtime.detector.ball = 7;
    runtime.detector.checked_at = Some(now - Duration::from_millis(100));
    runtime.detector.active = Some(false);
    let decision = runtime.evaluate(&process, 7, None, true, now);
    assert_eq!(decision.active, None);
    assert!(decision.protected);
    let reads = process.reads.load(std::sync::atomic::Ordering::Relaxed);
    assert!(reads > 0);

    let cached = runtime.evaluate(&process, 7, None, true, now + Duration::from_millis(1));
    assert_eq!(cached.active, None);
    assert!(cached.protected);
    assert_eq!(
        process.reads.load(std::sync::atomic::Ordering::Relaxed),
        reads
    );

}

#[test]
fn aerodynamic_reentry_window_keeps_candidate_evaluable() {

    let start = Instant::now();
    let mut protection = AerodynamicProtection::default();
    protection.begin_generation();

    assert!(protection.update(0xA7, true, start));
    let cleared_at = start + Duration::from_nanos(1_001_000_000);
    assert!(!protection.update(0xA7, true, cleared_at));
    assert!(!protection.update(0xA7, true, cleared_at + Duration::from_millis(2_499),));
    assert!(protection.update(0xA7, true, cleared_at + Duration::from_millis(2_500),));

}
