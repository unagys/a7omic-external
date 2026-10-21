use super::*;

fn progress(value: f32) -> Option<GeneratorProgress> {

    Some(GeneratorProgress { current: value, maximum: 100.0 })

}

#[test]
fn observed_progress_window_distinguishes_rising_falling_and_steady() {

    let mut sample = Sample::default();
    assert_eq!(sample.update(progress(10.0), 1_000), None);
    assert_eq!(sample.update(progress(12.0), 1_100), None);
    assert_eq!(
        sample.update(progress(12.0), 1_500),
        Some(GeneratorTrend::Rising)
    );
    assert_eq!(
        sample.update(progress(12.0), 1_600),
        Some(GeneratorTrend::Rising)
    );
    assert_eq!(
        sample.update(progress(8.0), 2_000),
        Some(GeneratorTrend::Falling)
    );
    assert_eq!(
        sample.update(progress(8.0), 2_500),
        Some(GeneratorTrend::Steady)
    );

}

#[test]
fn missing_samples_gaps_and_changed_scale_reset_the_comparison() {

    for reset in [
        None,
        progress(f32::NAN),
        Some(GeneratorProgress { current: 10.0, maximum: 200.0 }),
    ] {

        let mut sample = Sample::default();
        sample.update(progress(10.0), 1_000);
        assert_eq!(
            sample.update(progress(12.0), 1_500),
            Some(GeneratorTrend::Rising)
        );
        assert_eq!(sample.update(reset, 1_600), None);

    }
    let mut sample = Sample::default();
    sample.update(progress(10.0), 1_000);
    assert_eq!(sample.update(progress(20.0), 2_001), None);
    assert_eq!(
        sample.update(progress(22.0), 2_501),
        Some(GeneratorTrend::Rising)
    );
    assert_eq!(sample.update(progress(2.0), 100), None);

}
