use super::*;

#[test]
fn cooldown_prediction_uses_the_ramp_and_expires_with_motion() {

    let now = Instant::now();
    let mut cache = CooldownCache::default();
    cache.observe_block_gradient(Some(1), Some(0.20), now);
    cache.observe_block_gradient(Some(1), Some(0.23), now + Duration::from_millis(30));
    assert!(cache.block_remaining_ms(now + Duration::from_millis(30)).is_none());
    cache.observe_block_gradient(Some(1), Some(0.26), now + Duration::from_millis(60));
    assert!((cache.block_remaining_ms(now + Duration::from_millis(60)).unwrap() - 240.0).abs() < 0.1);
    cache.observe_block_gradient(Some(1), Some(0.26), now + Duration::from_millis(80));
    assert!((cache.block_remaining_ms(now + Duration::from_millis(80)).unwrap() - 220.0).abs() < 0.1);
    assert!(cache.block_remaining_ms(now + Duration::from_millis(111)).is_none());
    cache.observe_block_gradient(Some(1), Some(-0.5), now + Duration::from_millis(112));
    assert!(cache.block_ready_at.is_none());

}

#[test]
fn a_static_dark_gradient_cannot_authorize_rescue() {

    let now = Instant::now();
    let mut cache = CooldownCache::default();
    for elapsed in [0, 16, 33, 50, 100, 500] {
        assert!(!cache.observe_block_gradient(
            Some(1), Some(-0.4), now + Duration::from_millis(elapsed),
        ));
    }
    assert!(cache.observe_block_gradient(Some(1), Some(-0.38), now + Duration::from_millis(516)));
    assert!(cache.observe_block_gradient(Some(1), Some(-0.38), now + Duration::from_millis(532)));
    assert!(!cache.observe_block_gradient(Some(1), Some(-0.38), now + Duration::from_millis(567)));

}

#[test]
fn cooldown_motion_cannot_survive_a_reset_or_new_gradient() {

    let now = Instant::now();
    for invalid in 0..5 {

        let mut cache = CooldownCache::default();
        assert!(!cache.observe_block_gradient(Some(1), Some(-0.4), now));
        assert!(cache.observe_block_gradient(Some(1), Some(-0.38), now + Duration::from_millis(16)));
        let (gradient, component, elapsed) = match invalid {

            0 => (Some(2), Some(-0.36), 32),
            1 => (Some(1), Some(0.5), 32),
            2 => (Some(1), Some(-0.5), 32),
            3 => (Some(1), None, 32),
            _ => (Some(1), Some(-0.36), 100),

        };
        assert!(!cache.observe_block_gradient(gradient, component, now + Duration::from_millis(elapsed)));

    }

}
