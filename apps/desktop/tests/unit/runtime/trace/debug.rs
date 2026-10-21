use super::*;

#[test]
fn input_pause_expires_without_a_restore_request() {

    let pause = InputPause { origin: Instant::now(), until_ms: AtomicU64::new(0) };
    assert_eq!(pause.remaining_ms(100), 0);
    assert!(pause.start(100, 0).is_err());
    assert!(pause.start(100, 2_001).is_err());
    assert_eq!(pause.start(100, 700).unwrap(), 800);
    assert_eq!(pause.remaining_ms(200), 600);
    assert!(pause.start(200, 100).is_err());
    assert_eq!(pause.remaining_ms(800), 0);
    assert_eq!(pause.remaining_ms(900), 0);
    assert_eq!(pause.start(900, 200).unwrap(), 1_100);

}
