use crate::games::bladeball::auto_parry::source_logic::{
    auto_spam_target_check, external2_parry_distance, legacy_accuracy_percent, parry_distance, speed_divisor_multiplier,
};

#[test]
fn accuracy_matches_the_lua_slider_mapping() {

    assert!((speed_divisor_multiplier(0.0) - 0.697_171_7).abs() < 0.000_1);
    assert!((speed_divisor_multiplier(80.0) - 0.98).abs() < 0.001);
    assert!((speed_divisor_multiplier(100.0) - 1.050_707).abs() < 0.000_1);
    assert_eq!(legacy_accuracy_percent(0.98), 80);
    assert!(parry_distance(400.0, Some(50.0), 0.7) > parry_distance(400.0, Some(50.0), 1.05));

}

#[test]
fn stationary_target_keeps_the_source_close_range() {

    assert!((parry_distance(0.0, Some(50.0), 1.0) - 14.5).abs() < 0.001);

}

#[test]
fn external2_distance_matches_the_decompiled_speed_band() {

    let expected = 400.0 / (2.4 + 390.5 * 0.002) + 5.0;

    assert!((external2_parry_distance(400.0, Some(50.0), 1.0) - expected).abs() < 0.001);
    assert_eq!(external2_parry_distance(0.0, Some(50.0), 1.0), 20.0);
    assert!(
        external2_parry_distance(400.0, Some(50.0), 2.0)
            < external2_parry_distance(400.0, Some(50.0), 1.0)
    );
    assert!(
        external2_parry_distance(400.0, Some(50.0), 1.0)
            < external2_parry_distance(400.0, Some(50.0), 0.5)
    );

}

#[test]
fn automatic_accuracy_keeps_a_finite_source_distance() {

    let automatic = external2_parry_distance(40.0, Some(50.0), 0.0);
    let baseline = external2_parry_distance(40.0, Some(50.0), 1.0);

    assert_eq!(automatic, baseline);
    assert!(automatic < 100.0);
    assert_eq!(
        parry_distance(40.0, Some(50.0), 0.0),
        parry_distance(40.0, Some(50.0), 1.0)
    );

}

#[test]
fn common_ping_uses_the_source_speed_band() {

    assert_eq!(auto_spam_target_check(100.0, Some(50.0)), 26.0);
    assert_eq!(auto_spam_target_check(400.0, Some(50.0)), 70.0);
    assert_eq!(auto_spam_target_check(100.0, None), 30.3);

}
