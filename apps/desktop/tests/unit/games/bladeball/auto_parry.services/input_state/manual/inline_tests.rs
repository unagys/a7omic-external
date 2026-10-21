use super::*;

#[test]
fn period_truncates_cps_then_microseconds_and_rejects_zero() {

    assert_eq!(interval(150.0), Some(Duration::from_micros(6666)));
    assert_eq!(interval(150.9), interval(150.0));
    assert_eq!(interval(0.0), None);

}

#[test]
fn period_refreshes_on_the_source_half_second_boundary() {

    let now = Instant::now();
    let mut period = None;
    let mut checked_at = None;

    refresh_interval(&mut period, &mut checked_at, 150.0, now);
    assert_eq!(period, Some(Duration::from_micros(6666)));

    refresh_interval(&mut period, &mut checked_at, 300.0, now + Duration::from_millis(499));
    assert_eq!(period, Some(Duration::from_micros(6666)));

    refresh_interval(&mut period, &mut checked_at, 300.0, now + Duration::from_millis(500));
    assert_eq!(period, Some(Duration::from_micros(3333)));

}
