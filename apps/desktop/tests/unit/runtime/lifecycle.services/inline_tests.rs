use super::*;

#[test]
fn tick_deadline_keeps_the_display_phase_after_a_small_overshoot() {

    let origin = Instant::now();
    let interval = Duration::from_nanos(2_083_333);
    let deadline = origin + interval;
    let now = deadline + Duration::from_micros(70);

    assert_eq!(
        next_tick_deadline(deadline, now, interval),
        deadline + interval
    );

}
