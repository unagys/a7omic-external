#[test]
fn dropped_lag_ball_update_clears_reported_velocity_trust() {
    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    tracker.push(1, point(30.0), Vec3::default(), point(-100.0), start);
    tracker.push(
        1,
        point(29.0),
        Vec3::default(),
        point(-100.0),
        start + Duration::from_millis(10),
    );
    tracker.push(
        1,
        point(28.0),
        Vec3::default(),
        point(-100.0),
        start + Duration::from_millis(20),
    );
    assert!(
        tracker
            .estimate(start + Duration::from_millis(20))
            .unwrap()
            .reported_trusted
    );

    tracker.push(
        1,
        point(18.0),
        Vec3::default(),
        point(-2_000.0),
        start + Duration::from_millis(120),
    );
    assert!(
        !tracker
            .estimate(start + Duration::from_millis(120))
            .unwrap()
            .reported_trusted
    );
}

#[test]
fn one_real_extreme_segment_is_immediately_actionable() {
    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    tracker.push(1, point(30.0), Vec3::default(), Vec3::default(), start);
    tracker.push(
        1,
        point(20.0),
        Vec3::default(),
        Vec3::default(),
        start + Duration::from_millis(10),
    );
    let estimate = tracker.estimate(start + Duration::from_millis(10)).unwrap();
    assert!(estimate.incoming());
    assert!(estimate.closing_high > 900.0);
}

#[test]
fn stale_jump_sequence_reaches_the_deadline_before_overlap() {
    let start = Instant::now();
    let mut tracker = MotionTracker::default();
    tracker.push(1, point(73.0), Vec3::default(), point(-50.0), start);
    tracker.push(
        1,
        point(47.0),
        Vec3::default(),
        point(-2_500.0),
        start + Duration::from_millis(41),
    );
    tracker.push(
        1,
        point(21.0),
        Vec3::default(),
        point(-5_000.0),
        start + Duration::from_millis(102),
    );
    let estimate = tracker
        .estimate(start + Duration::from_millis(102))
        .unwrap();
    let prediction = predict(estimate, CollisionGeometry::sphere(8.0), 0.051);
    assert!(!estimate.reported_trusted);
    assert!(prediction.time_to_impact.is_some_and(|time| time <= 0.051));
    assert!(!prediction.inside);
}

#[test]
fn sphere_toi_handles_hit_tangent_and_miss() {
    let sphere = CollisionGeometry::sphere(2.0);
    assert!((sphere.ray_toi(point(12.0), point(-100.0), 1.0).unwrap() - 0.1).abs() < 0.001);
    assert!(
        sphere
            .ray_toi(
                Vec3 {
                    x: 12.0,
                    y: 2.0,
                    z: 0.0
                },
                point(-100.0),
                1.0,
            )
            .is_some()
    );
    assert!(
        sphere
            .ray_toi(
                Vec3 {
                    x: 12.0,
                    y: 2.1,
                    z: 0.0
                },
                point(-100.0),
                1.0,
            )
            .is_none()
    );
}

#[test]
fn obb_validation_and_swept_collision_work() {
    assert!(valid_rotation(identity()));
    assert!(!valid_rotation(Mat3::default()));
    let geometry = CollisionGeometry::obb(
        identity(),
        Vec3 {
            x: 4.0,
            y: 8.0,
            z: 4.0,
        },
        1.0,
        0.25,
    )
    .unwrap();
    assert!(
        geometry
            .segment_toi(point(20.0), point(-20.0), 0.01)
            .is_some()
    );
    assert!(
        geometry
            .segment_toi(
                Vec3 {
                    x: 20.0,
                    y: 10.0,
                    z: 0.0
                },
                Vec3 {
                    x: -20.0,
                    y: 10.0,
                    z: 0.0
                },
                0.01,
            )
            .is_none()
    );
}

#[test]
fn acceleration_forecast_is_bounded_to_the_recent_window() {
    let distance = accelerated_travel(100.0, 10_000.0, 0.2);
    assert!(distance > 100.0 * 0.2);
    assert!(distance < 110.0);
}

#[test]
#[ignore = "requires local gameplay recordings"]
fn replays_all_local_recordings_through_the_position_predictor() {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .expect("LOCALAPPDATA should exist")
        .join("Fatomic")
        .join("diagnostics")
        .join("recordings");
    let mut sessions = 0_u64;
    let mut samples = 0_u64;
    let mut estimates = 0_u64;
    let mut deadlines = 0_u64;
    let mut preferred_deadlines = 0_u64;
    let mut earlier_preferred = 0_u64;
    let mut raw_mismatches = 0_u64;
    let mut minimum_cushion_ms = f32::INFINITY;
    let mut maximum_cushion_ms = 0.0_f32;

    for entry in fs::read_dir(root).expect("recordings directory should exist") {
        let path = entry.expect("recording entry should be readable").path();
        let telemetry_path = path.join("telemetry.jsonl");
        let Ok(file) = File::open(telemetry_path) else {
            continue;
        };
        sessions += 1;
        let base = Instant::now();
        let mut tracker = MotionTracker::default();
        let mut ball_id = String::new();
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            let Ok(event) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if event.get("kind").and_then(Value::as_str) != Some("sample") {
                continue;
            }
            let Some(data) = event.get("data") else {
                continue;
            };
            let Some(ball) = data.get("ball") else {
                continue;
            };
            if !data
                .get("focused")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || !ball
                    .get("real_ball")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                || !ball
                    .get("local_alive")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            {
                tracker.reset();
                continue;
            }
            let Some(next_ball_id) = ball.get("ball_id").and_then(Value::as_str) else {
                continue;
            };
            if ball_id != next_ball_id {
                tracker.reset();
                ball_id.clear();
                ball_id.push_str(next_ball_id);
            }
            let Some(ball_position) = ball.get("position").and_then(json_vec) else {
                continue;
            };
            let Some(player_position) = data
                .get("world")
                .and_then(|world| world.get("local_position"))
                .and_then(json_vec)
            else {
                continue;
            };
            let reported = ball.get("velocity").and_then(json_vec).unwrap_or_default();
            let at_ms = data
                .get("at_ms")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            let now = base + Duration::from_millis(at_ms);
            tracker.push(
                usize::from_str_radix(next_ball_id, 16).unwrap_or(1),
                ball_position,
                player_position,
                reported,
                now,
            );
            samples += 1;
            let Some(estimate) = tracker.estimate(now) else {
                continue;
            };
            estimates += 1;
            if !estimate.reported_trusted
                && length(reported) > estimate.derived_speed.max(1.0) * 2.5
            {
                raw_mismatches += 1;
            }
            if !ball
                .get("local_target")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                || !estimate.incoming()
            {
                continue;
            }
            let ping = data
                .get("world")
                .and_then(|world| world.get("ping_ms"))
                .and_then(Value::as_f64)
                .unwrap_or(50.0) as f32;
            let lead = (1.0 + 1.0 + 16.67 + 16.67 + ping * 0.5 + 4.0).clamp(35.0, 180.0) / 1_000.0;
            let prediction = predict(estimate, CollisionGeometry::sphere(8.0), lead);
            let hard_ready = prediction.inside
                || prediction.swept_contact
                || prediction.time_to_impact.is_some_and(|time| time <= lead);
            if hard_ready {
                deadlines += 1;
            }
            let command_speed = ball
                .get("command_speed")
                .and_then(Value::as_f64)
                .unwrap_or_default() as f32;
            let physical_speed = estimate
                .relative_speed
                .max(estimate.latest.speed)
                .max(command_speed);
            let envelope = timing::evaluate(TimingContext {
                hard_lead: lead,
                closing_speed: estimate.closing_high,
                physical_speed,
                acceleration: length(estimate.lateral_acceleration)
                    .max(estimate.closing_acceleration_high.abs()),
                observation_age_ms: estimate.observation_age_ms,
                replication_interval_ms: estimate.replication_interval_ms,
                confidence: estimate.confidence,
                derived_speed: estimate.derived_speed,
                command_speed,
                lag_ball: estimate.replication_interval_ms >= 35.0,
                clash: length(estimate.relative) <= 60.0 && physical_speed >= 180.0,
                geometry_radius: 8.0,
                ping_ms: Some(ping),
                humanizer_active: false,
                humanizer_offset_studs: 0.0,
            });
            let cushion_ms = (envelope.preferred_lead - envelope.hard_lead) * 1_000.0;
            minimum_cushion_ms = minimum_cushion_ms.min(cushion_ms);
            maximum_cushion_ms = maximum_cushion_ms.max(cushion_ms);
            let preferred_ready = prediction.inside
                || prediction.swept_contact
                || prediction
                    .time_to_impact
                    .is_some_and(|time| time <= envelope.preferred_lead);
            if preferred_ready {
                preferred_deadlines += 1;
            }
            if preferred_ready && !hard_ready {
                earlier_preferred += 1;
            }
        }
    }

    println!(
        "replayed {sessions} sessions, {samples} samples, {estimates} estimates, {deadlines} hard deadlines, {preferred_deadlines} preferred deadlines, {earlier_preferred} earlier preferred samples, {minimum_cushion_ms:.2}-{maximum_cushion_ms:.2} ms cushion, {raw_mismatches} rejected raw mismatches"
    );
    assert!(sessions > 0);
    assert!(samples > 1_000);
    assert!(estimates > 500);
    assert!(deadlines > 0);
    assert!(preferred_deadlines >= deadlines);
    assert!(earlier_preferred > 0);
    assert!(minimum_cushion_ms >= 0.0);
    assert!(maximum_cushion_ms <= 145.01);
    assert!(raw_mismatches > 0);
}
use super::*;
