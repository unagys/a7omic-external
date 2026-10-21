use super::*;

fn request(now: Instant) -> Request {

    Request {
        identity: Identity {
            target: PlayerKey { player_address: 0x10000, generation: 2 },
            target_character: 0x20000,
            local: PlayerKey { player_address: 0x30000, generation: 4 },
            local_character: 0x40000,
            weapon: 1,
            charge: 2,
        },
        captured_at: now,
        target: Vec3 { x: 80.0, y: 15.0, z: 0.0 },
        velocity: Vec3 { x: 0.0, y: 0.0, z: 12.0 },
        origin: Vec3::default(),
        camera: Vec3::default(),
        flight: Flight::Projectile { speed: 142.5, gravity: 98.1 },
        camera_origin_verified: true,
        path_verified: true,
    }

}

#[test]
fn stale_charge_identity_cannot_reuse_a_previous_solution() {

    let now = Instant::now();
    let max_age = Duration::from_millis(20);
    let input = request(now);
    let solution = solve(input, now, max_age).unwrap();
    assert!(solution.current(input.identity, now + max_age, max_age));
    let mut next = input.identity;
    next.charge += 1;
    assert!(!solution.current(next, now, max_age));
    next = input.identity;
    next.target.generation += 1;
    assert!(!solution.current(next, now, max_age));
    assert!(!solution.current(
        input.identity,
        now + max_age + Duration::from_millis(1),
        max_age
    ));
    assert!(!solution.current(input.identity, now - Duration::from_millis(1), max_age));

}

#[test]
fn unverified_mapping_or_path_never_returns_a_marker_or_camera_point() {

    let now = Instant::now();
    let mut input = request(now);
    input.camera_origin_verified = false;
    assert!(solve(input, now, Duration::from_millis(20)).is_err());
    input.camera_origin_verified = true;
    input.path_verified = false;
    assert!(solve(input, now, Duration::from_millis(20)).is_err());

}

#[test]
fn hitscan_has_no_projectile_lead_or_gravity_compensation() {

    let now = Instant::now();
    let mut input = request(now);
    input.flight = Flight::Hitscan;
    let result = solve(input, now, Duration::from_millis(20)).unwrap();
    assert_eq!(result.aim_point, input.target);
    assert_eq!(result.impact_point, input.target);
    assert_eq!(result.flight_seconds, 0.0);

}

#[test]
fn projectile_marker_and_impact_remain_distinct_and_reach_the_moving_target() {

    let now = Instant::now();
    let input = request(now);
    let result = solve(input, now, Duration::from_millis(20)).unwrap();
    assert!(result.aim_point.y > result.impact_point.y);
    assert!(result.impact_point.z > input.target.z);
    let time = result.flight_seconds as f32;
    let y = result.origin.y + result.direction.y * 142.5 * time - 0.5 * 98.1 * time * time;
    assert!((y - result.impact_point.y).abs() < 0.001);

}
