use super::*;

fn close(left: [f32; 3], right: [f32; 3], tolerance: f32) {

    for axis in 0..3 {
        assert!(
            (left[axis] - right[axis]).abs() <= tolerance,
            "axis {axis}: {left:?} != {right:?}"
        );
    }

}

#[test]
fn accepted_spear_directions_remain_unchanged() {

    // captured from the accepted installed throws, before extracting the solver.
    let cases = [
        (
            [-1422.6328, 60.50096, -1441.9154],
            [-1432.7466, 60.259907, -1520.8778],
            165.0,
            96.5,
            [-0.1258036, 0.13948008, -0.982201],
        ),
        (
            [-1425.4863, 60.49714, -1427.2754],
            [-1432.7682, 60.065685, -1521.0854],
            142.5,
            96.05,
            [-0.07542662, 0.2238569, -0.971699],
        ),
    ];
    for (origin, point, speed, gravity, direction) in cases {

        let result = low_arc(origin, point, speed, gravity).unwrap();
        close(result.direction, direction, 1.0e-7);
        assert_eq!(result.impact_point, point);
        assert!(result.launch_point[1] > result.impact_point[1]);

    }

}

#[test]
fn moving_intercept_accounts_for_flight_time_on_every_axis() {

    let origin = [17.0, 5.0, -12.0];
    let point = [108.0, 28.0, 41.0];
    for velocity in [[0.0, 0.0, 16.0], [-16.0, 0.0, 0.0], [14.0, 3.0, -8.0]] {

        let result = intercept(origin, point, velocity, 165.0, 98.1).unwrap();
        let time = result.flight_seconds;
        let impact = std::array::from_fn(|axis| point[axis] + velocity[axis] * time as f32);
        let reached = std::array::from_fn(|axis| {

            let fall = if axis == 1 { 0.5 * 98.1 * time * time } else { 0.0 };
            (f64::from(origin[axis]) + f64::from(result.direction[axis]) * 165.0 * time - fall) as f32

        });
        close(result.impact_point, impact, 0.001);
        close(reached, impact, 0.001);
        assert!(time < 1.2, "a high arc was selected: {time}");

    }

}

#[test]
fn zero_velocity_uses_the_same_low_arc_and_returns_distinct_points() {

    let fixed = low_arc([0.0; 3], [150.0, 20.0, 0.0], 142.5, 96.05).unwrap();
    let moving = intercept([0.0; 3], [150.0, 20.0, 0.0], [0.0; 3], 142.5, 96.05).unwrap();
    assert_eq!(fixed, moving);
    assert!(fixed.launch_point[1] > fixed.impact_point[1] + 50.0);

}

#[test]
fn zero_gravity_keeps_projectile_time_without_adding_fall() {

    let result = intercept([0.0; 3], [100.0, 0.0, 0.0], [0.0, 0.0, 60.0], 100.0, 0.0).unwrap();
    assert!((result.flight_seconds - 1.25).abs() < 1.0e-9);
    close(result.direction, [0.8, 0.0, 0.6], 1.0e-6);
    close(result.impact_point, [100.0, 0.0, 75.0], 1.0e-5);
    assert_eq!(result.launch_point, result.impact_point);

}

#[test]
fn unreachable_and_bad_inputs_never_produce_a_direction() {

    assert_eq!(
        intercept([0.0; 3], [100.0, 0.0, 0.0], [101.0, 0.0, 0.0], 100.0, 0.0),
        Err(Unavailable::NoArc)
    );
    assert_eq!(
        intercept([0.0; 3], [300.0, 0.0, 0.0], [0.0, 0.0, 1.0], 142.5, 98.1),
        Err(Unavailable::NoArc)
    );
    assert_eq!(
        low_arc([0.0; 3], [1.0, 0.0, 0.0], 142.5, 96.05),
        Err(Unavailable::TooClose)
    );
    assert_eq!(
        low_arc([0.0; 3], [0.0, 20.0, 0.0], 142.5, 96.05),
        Err(Unavailable::TooClose)
    );
    for invalid in [f64::NAN, f64::INFINITY, -1.0] {

        assert_eq!(
            low_arc([0.0; 3], [100.0, 0.0, 0.0], invalid, 96.05),
            Err(Unavailable::Inputs)
        );
        assert_eq!(
            low_arc([0.0; 3], [100.0, 0.0, 0.0], 142.5, invalid),
            Err(Unavailable::Inputs)
        );

    }
    assert_eq!(
        intercept(
            [0.0; 3],
            [100.0, 0.0, 0.0],
            [f32::NAN, 0.0, 0.0],
            142.5,
            96.05
        ),
        Err(Unavailable::Inputs)
    );

}

#[test]
fn polynomial_isolation_keeps_tangent_roots_and_orders_multiple_solutions() {

    let mut roots = [0.0; 4];
    let count = positive_roots([4.0, -12.0, 13.0, -6.0, 1.0], &mut roots);
    assert_eq!(count, 2);
    assert!((roots[0] - 1.0).abs() < 1.0e-7);
    assert!((roots[1] - 2.0).abs() < 1.0e-7);
    let count = positive_roots([24.0, -50.0, 35.0, -10.0, 1.0], &mut roots);
    assert_eq!(count, 4);
    for (actual, expected) in roots.into_iter().zip([1.0, 2.0, 3.0, 4.0]) {
        assert!((actual - expected).abs() < 1.0e-7);
    }

}
