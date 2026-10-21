use super::*;

#[derive(Deserialize)]
struct Frame {
    at_us: u64,
    relative_position: Vec3,
    ball_position: Vec3,
    player_position: Vec3,
    velocity: Vec3,
    command_velocity: Vec3,
    ball_radius: f32,
    snapshot_consistent: bool,
}

#[test]
fn curved_local_return_sends_before_the_recorded_contact() {

    let frames: Vec<Frame> = serde_json::from_str(include_str!("fixtures/near_loss.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 21.2, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    engine.contact_armed = true;
    engine.humanizer_distance = -4.88;
    engine.accuracy_chance = Some(100);
    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
    engine.cache.player.as_mut().unwrap().collider_size = Some(Vec3 { x: 2.0, y: 2.0, z: 1.0 });
    process.set(0xb000 + offsets::primitive::rotation(), Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] });
    let settings = AutoParrySettings {
        accuracy: 0.0,
        humanizer_distance_min: -20,
        humanizer_distance_max: 20,
        dot_protection: true,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        humanizer: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut first_intent = None;
    let mut last_decision = String::new();
    for frame in frames {

        assert!(frame.snapshot_consistent);
        assert!(
            length(sub(
                sub(frame.ball_position, frame.player_position),
                frame.relative_position
            )) < 0.001
        );
        let at = now + Duration::from_micros(frame.at_us);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity_scanned_at = at;
        cached.validated_at = at;
        cached.radius = frame.ball_radius;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball_position);
        process.set(0xb000 + offsets::primitive::position(), frame.player_position);
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), frame.velocity);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), frame.command_velocity);
        let telemetry =
            engine.evaluate(&process, 0x1000, 0x2000, None, Some(60.0), &settings, activity, 2.0, at).unwrap();
        if engine.has_intent() {

            first_intent = Some((
                frame.at_us,
                telemetry.distance.unwrap_or_default(),
                telemetry.humanizer_effective_offset_studs,
                telemetry.stopped_player_tti_ms,
            ));
            break;

        }
        last_decision = telemetry.decision;

    }
    assert!(
        first_intent.is_some_and(|(at_us, distance, offset, stopped_player_tti_ms)| {
            (200_000..=430_000).contains(&at_us)
                && distance >= 23.0
                && offset == Some(0.0)
                && stopped_player_tti_ms.is_some()
        }),
        "intent={first_intent:?}, last_decision={last_decision}"
    );

}

#[test]
fn slow_ball_speed_jump_arms_before_contact() {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 90.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    engine.contact_armed = true;
    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
    let settings = AutoParrySettings {
        multiplier_timing: true,
        dot_protection: true,
        ..Default::default()
    };
    let activity = FeatureActivity {
        auto_parry: true,
        humanizer: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut first_intent = None;
    let mut last_decision = String::new();
    for (ms, x, speed) in [
        (0, 90.0, 40.0),
        (100, 86.0, 40.0),
        (200, 82.0, 40.0),
        (220, 70.0, 600.0),
        (240, 54.0, 800.0),
        (260, 38.0, 800.0),
    ] {

        let at = now + Duration::from_millis(ms);
        let ball = engine.cache.ball.as_mut().unwrap();
        ball.target_resolved_at = at;
        ball.linear_velocity_scanned_at = at;
        ball.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        let position = Vec3 { x, y: 0.0, z: 0.0 };
        let velocity = Vec3 { x: -speed, y: 0.0, z: 0.0 };
        process.set(0x8000 + offsets::primitive::position(), position);
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), velocity);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), velocity);
        let telemetry = engine
            .evaluate(&process, 0x1000, 0x2000, Some(15.0), Some(120.0), &settings, activity, 2.0, at)
            .unwrap();
        if engine.has_intent() {

            first_intent = Some((ms, telemetry.distance.unwrap_or_default()));
            break;

        }
        last_decision = telemetry.decision;

    }
    assert!(
        first_intent.is_some_and(|(ms, distance)| ms <= 240 && distance >= 54.0),
        "intent={first_intent:?}, last_decision={last_decision}"
    );

}
