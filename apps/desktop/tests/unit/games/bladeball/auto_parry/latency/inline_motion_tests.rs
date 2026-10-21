use super::*;

#[test]
fn turn_delay_requires_two_owned_departures_and_expires() {

    let now = Instant::now();
    let outward = Vec3 { x: 200.0, y: 0.0, z: 0.0 };
    let inward = scale(outward, -1.0);
    let mut tracker = CommandTracker::default();
    for (generation, offset, delay) in [(1, 0, 150), (2, 300, 140)] {

        let start = now + Duration::from_millis(offset);
        tracker.observe_turn(generation, true, Some(outward), Some((inward, inward)), start);
        tracker.observe_turn(
            generation,
            true,
            Some(outward),
            Some((outward, inward)),
            start + Duration::from_millis(80),
        );
        assert_eq!(tracker.turn_count, generation as usize - 1);
        tracker.observe_turn(
            generation,
            true,
            Some(outward),
            Some((outward, outward)),
            start + Duration::from_millis(delay),
        );
        // repeated samples on one pass cannot supply the second calibration.
        tracker.observe_turn(
            generation,
            true,
            Some(outward),
            Some((outward, outward)),
            start + Duration::from_millis(delay + 5),
        );
        assert_eq!(tracker.turn_count, generation as usize);

    }
    assert_eq!(tracker.turn_delay_ms(now + Duration::from_millis(100)), None);
    assert_eq!(tracker.turn_delay_ms(now + Duration::from_millis(450)), Some(140.0));
    assert_eq!(tracker.turn_delay_ms(now + Duration::from_millis(3_441)), None);
    for (generation, offset) in [(3, 4_000), (4, 4_300)] {

        let start = now + Duration::from_millis(offset);
        tracker.observe_turn(generation, true, Some(outward), None, start);
        tracker.observe_turn(
            generation,
            true,
            Some(outward),
            Some((outward, outward)),
            start + Duration::from_millis(150),
        );
        assert_eq!(tracker.turn_delay_ms(start + Duration::from_millis(150)), (generation == 4).then_some(150.0));

    }

}

#[test]
fn a_return_or_changed_command_cannot_complete_an_old_turn_delay() {

    let now = Instant::now();
    let outward = Vec3 { x: 200.0, y: 0.0, z: 0.0 };
    let inward = scale(outward, -1.0);
    let mut tracker = CommandTracker::default();
    tracker.observe_turn(1, true, Some(outward), None, now);
    tracker.observe_turn(1, false, Some(inward), None, now + Duration::from_millis(80));
    tracker.observe_turn(1, true, Some(outward), Some((outward, outward)), now + Duration::from_millis(140));
    tracker.observe_turn(2, true, Some(outward), None, now + Duration::from_millis(300));
    tracker.observe_turn(2, true, Some(inward), Some((outward, outward)), now + Duration::from_millis(440));
    tracker.observe_turn(3, true, Some(outward), None, now + Duration::from_millis(600));
    tracker.observe_turn(3, true, Some(outward), Some((outward, outward)), now + Duration::from_millis(781));
    assert_eq!(tracker.turn_count, 0);
    assert_eq!(tracker.turn_delay_ms(now + Duration::from_millis(781)), None);

}

#[test]
fn another_ball_cannot_inherit_turn_delay() {

    let now = Instant::now();
    let outward = Vec3 { x: 200.0, y: 0.0, z: 0.0 };
    let mut tracker = CommandTracker::default();
    tracker.project(1, Vec3::default(), Some(outward), now);
    for (generation, offset) in [(1, 0), (2, 300)] {

        let start = now + Duration::from_millis(offset);
        tracker.observe_turn(generation, true, Some(outward), None, start);
        tracker.observe_turn(
            generation,
            true,
            Some(outward),
            Some((outward, outward)),
            start + Duration::from_millis(140),
        );

    }
    assert_eq!(tracker.turn_delay_ms(now + Duration::from_millis(450)), Some(140.0));
    tracker.project(2, Vec3::default(), Some(outward), now + Duration::from_millis(450));
    assert_eq!(tracker.turn_delay_ms(now + Duration::from_millis(450)), None);

}
