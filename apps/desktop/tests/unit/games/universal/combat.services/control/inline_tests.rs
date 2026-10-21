use super::*;

#[test]
fn continuous_pointer_intents_expire_after_two_display_frames() {

    let created_at = Instant::now();
    let frame = Duration::from_nanos(1_000_000_000 / 479);

    assert!(pointer_intent_fresh(
        created_at,
        frame.saturating_mul(2),
        created_at + frame.saturating_mul(2),
    ));
    assert!(!pointer_intent_fresh(
        created_at,
        frame.saturating_mul(2),
        created_at + frame.saturating_mul(3),
    ));

}
