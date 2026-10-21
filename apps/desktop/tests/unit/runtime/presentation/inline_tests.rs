use super::*;

#[test]
fn frame_due_keeps_the_phase_inside_the_final_spin_tolerance() {

    let origin = Instant::now();
    let interval = Duration::from_nanos(2_083_333);
    let mut last = origin;

    assert!(frame_due(
        origin + interval - Duration::from_micros(70),
        &mut last,
        interval,
    ));
    assert_eq!(last, origin + interval);

}
