use super::*;

#[test]
fn matches_recovered_dynamic_distance_formula() {

    let settings = AutoSpamSettings {
        min_spam_distance_speed_divisor: 5.0,
        min_spam_distance: 26.0,
        max_speed_divisor: 5.0,
        ..Default::default()
    };
    let distance = calculate_distance(100.0, -0.5, 4.0, 20.0, 18.0, &settings);

    assert_eq!(distance, 24.0);
    assert_eq!(
        calculate_distance(100.0, 0.0, 4.0, 25.0, 18.0, &settings),
        0.0
    );

}

#[test]
fn prefers_zoomies_command_speed_before_estimator_fallbacks() {

    assert_eq!(
        source_speed(&BallTelemetryDto {
            command_speed: Some(50.0),
            speed: Some(60.0),
            stable_speed: Some(500.0),
            derived_speed: Some(400.0),
            ..Default::default()
        }),
        Some(50.0)
    );
    assert_eq!(
        source_speed(&BallTelemetryDto {
            command_speed: Some(f32::NAN),
            speed: Some(60.0),
            ..Default::default()
        }),
        Some(60.0)
    );

}
