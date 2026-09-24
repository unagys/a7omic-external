use super::*;

#[test]
fn retarget_requires_changed_incoming_motion_and_a_sent_pass() {
    let mut engine = AutoParryEngine {
        pass_generation: 7,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(7),
        target_departed: true,
        ..Default::default()
    };
    let relative = Vec3 {
        x: 10.0,
        y: 0.0,
        z: 0.0,
    };
    let incoming = Some(Vec3 {
        x: -100.0,
        y: 0.0,
        z: 0.0,
    });
    engine.sync_retarget(false, true, relative, incoming);
    engine.sync_retarget(true, false, relative, incoming);
    engine.sync_retarget(true, true, relative, Some(Vec3::default()));
    engine.sync_retarget(true, true, relative, Some(relative));
    assert_eq!(engine.pass_generation, 7);
    engine.sync_retarget(true, true, relative, incoming);
    assert_eq!(engine.pass_generation, 8);
    assert_eq!(engine.fired_generation, None);
    engine.sync_retarget(true, true, relative, incoming);
    assert_eq!(engine.pass_generation, 8);
    engine.target_departed = true;
    engine.sync_retarget(true, true, relative, incoming);
    assert_eq!(engine.pass_generation, 8);
}

#[test]
fn empty_target_does_not_create_a_new_pass() {
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 10.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(engine.pass_generation);
    engine.last_local_target = true;
    engine.cache.ball.as_mut().unwrap().linear_velocity = Some(0xc000);
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    for (index, size) in [0_u64, 5].into_iter().enumerate() {
        process.set(0xa000 + 0x18 + offsets::misc::string_length(), size);
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            Vec3 {
                x: -100.0 - index as f32 * 100.0,
                y: 0.0,
                z: 0.0,
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                now + Duration::from_millis(index as u64 * 4),
            )
            .unwrap();
        if size == 0 {
            assert_eq!(telemetry.decision, "target_unavailable");
            assert_eq!(telemetry.target_state, "unknown");
        }
        assert!(!engine.target_departed);
        assert!(engine.last_local_target);
        assert!(!engine.has_intent());
        assert_eq!(engine.pass_generation, 7);
        assert_eq!(engine.fired_generation, Some(7));
    }
}

#[test]
fn outbound_reference_changes_only_on_the_other_targets_outgoing_leg() {
    let previous = Vec3 {
        x: 523.6957,
        y: 67.75255,
        z: -255.78549,
    };
    let outgoing = Vec3 {
        x: -534.3997,
        y: 9.985157,
        z: 41.926334,
    };
    let incoming = Vec3 {
        x: 462.6653,
        y: -23.169352,
        z: -3.3038664,
    };
    let relative = Vec3 {
        x: -12.046631,
        y: -0.8458061,
        z: 3.9817963,
    };
    let mut engine = AutoParryEngine {
        pass_phase: PassPhase::OutboundProof,
        pass_generation: 193,
        fired_generation: Some(193),
        departure_proven: true,
        outbound_motion_seen: true,
        outbound_velocity: Some(previous),
        pass_min_distance: Some(2.6621978),
        ..Default::default()
    };
    engine.sync_command_pass(relative, Some(outgoing), true);
    assert_eq!(engine.outbound_velocity, Some(previous));
    engine.sync_command_pass(relative, Some(outgoing), false);
    assert_eq!(engine.outbound_velocity, Some(outgoing));
    engine.sync_command_pass(relative, Some(incoming), false);
    assert_eq!(engine.outbound_velocity, Some(outgoing));
    engine.sync_command_pass(relative, Some(incoming), true);
    assert_eq!(engine.pass_generation, 194);
    assert_eq!(engine.fired_generation, None);
    engine.sync_command_pass(relative, Some(incoming), true);
    assert_eq!(engine.pass_generation, 194);
}

#[test]
fn physical_reentry_requires_observed_departure_after_command_turn() {
    let mut engine = AutoParryEngine {
        pass_generation: 94,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(94),
        pass_min_distance: Some(1.8100245),
        departure_ready: true,
        last_local_target: true,
        ..Default::default()
    };
    let relative = Vec3 {
        x: 10.844126,
        y: 0.0,
        z: 0.0,
    };
    let outward = Vec3 {
        x: 571.2,
        y: 0.0,
        z: 0.0,
    };
    engine.sync_command_pass(relative, Some(outward), true);
    assert_eq!(engine.pass_phase, PassPhase::OutboundProof);
    for (distance, delta, radial) in [
        (7.684076, -3.16005, 400.0),
        (3.3295028, -4.3545732, 545.0),
        (1.11624, -2.2132628, 123.9),
        (5.406225, 4.289985, -321.1),
        (9.080191, 3.673966, -205.6),
    ] {
        let mut motion = external2_state::estimate(
            Vec3 {
                x: -radial,
                y: 0.0,
                z: 0.0,
            },
            radial,
            delta,
            0.01,
        );
        motion.relative.x = distance;
        engine.sync_pass(motion, true);
        assert_eq!(engine.pass_generation, 94, "false rearm at {distance}");
        assert_eq!(engine.fired_generation, Some(94));
    }
    let mut returned = external2_state::estimate(
        Vec3 {
            x: -400.0,
            y: 0.0,
            z: 0.0,
        },
        400.0,
        -2.0,
        0.01,
    );
    returned.relative.x = 7.0;
    engine.sync_pass(returned, true);
    assert_eq!(engine.pass_generation, 95);
    assert_eq!(engine.fired_generation, None);
}

#[test]
fn close_handoff_rejects_other_targets_noise_and_unproven_departure() {
    for (local_target, contact, departed, observed, distance) in [
        (false, true, true, true, 4.75),
        (true, false, true, true, 50.0),
        (true, true, false, true, 4.75),
        (true, true, true, false, 4.75),
        (true, true, true, true, 0.6),
    ] {
        let mut engine = AutoParryEngine {
            pass_phase: PassPhase::OutboundProof,
            pass_generation: 10,
            fired_generation: Some(10),
            pass_min_distance: Some(0.23265095),
            target_departed: departed,
            departure_proven: true,
            outbound_motion_seen: observed,
            ..Default::default()
        };
        engine.sync_contact_return(local_target, contact, distance, None);
        assert_eq!(engine.pass_generation, 10);
        assert_eq!(engine.fired_generation, Some(10));
    }
}

#[test]
fn close_handoff_is_consumed_by_the_dispatched_pass() {
    let now = Instant::now();
    let mut engine = AutoParryEngine {
        pass_phase: PassPhase::OutboundProof,
        pass_generation: 33,
        fired_generation: Some(33),
        pass_min_distance: Some(2.2964385),
        target_departed: true,
        departure_proven: true,
        outbound_motion_seen: true,
        ..Default::default()
    };
    engine.sync_contact_return(true, true, 5.0279245, None);
    assert_eq!(engine.pass_generation, 34);
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        ..Default::default()
    };
    let telemetry = BallTelemetryDto {
        distance: Some(5.0279245),
        ..Default::default()
    };
    let mut input = FakeInput::default();
    engine.dispatch_ready(telemetry, &settings, activity, &mut input, now);
    for distance in [5.0279245, 7.9856405, 7.9856405] {
        engine.sync_contact_return(true, true, distance, None);
        assert_eq!(engine.pass_generation, 34);
        assert_eq!(engine.fired_generation, Some(34));
    }
    assert_eq!(input.parries, 1);
}

#[test]
fn acknowledged_close_rebound_rearms_without_visible_outbound_motion() {
    let mut engine = AutoParryEngine {
        pass_phase: PassPhase::OutboundProof,
        pass_generation: 415,
        fired_generation: Some(415),
        input_ack_state: InputAckState::Acknowledged,
        pass_min_distance: Some(6.855831),
        outbound_peak_distance: Some(6.855831),
        target_departed: true,
        departure_proven: true,
        outbound_motion_seen: false,
        ..Default::default()
    };
    let observed = Vec3 {
        x: 30.344433,
        y: 0.7907111,
        z: 21.828396,
    };
    let mut inbound = external2_state::estimate(observed, 37.388348, -0.29, 0.006);
    inbound.relative = Vec3 {
        x: -5.4493866,
        y: -1.5132465,
        z: -3.8751373,
    };
    inbound.observed_ball_velocity = observed;

    engine.sync_contact_return(true, true, 6.855831, Some(inbound));

    assert_eq!(engine.pass_generation, 416);
    assert_eq!(engine.pass_phase, PassPhase::Armed);
    assert_eq!(engine.fired_generation, None);
}

#[test]
fn unacknowledged_or_outbound_contact_cannot_fake_a_close_rebound() {
    let observed = Vec3 {
        x: 30.344433,
        y: 0.7907111,
        z: 21.828396,
    };
    let mut inbound = external2_state::estimate(observed, 37.388348, -0.29, 0.006);
    inbound.relative = Vec3 {
        x: -5.4493866,
        y: -1.5132465,
        z: -3.8751373,
    };
    inbound.observed_ball_velocity = observed;
    for (ack, closing) in [
        (InputAckState::PendingPrimary, 37.388348),
        (InputAckState::Acknowledged, -37.388348),
    ] {
        let mut engine = AutoParryEngine {
            pass_phase: PassPhase::OutboundProof,
            pass_generation: 415,
            fired_generation: Some(415),
            input_ack_state: ack,
            pass_min_distance: Some(6.855831),
            outbound_peak_distance: Some(6.855831),
            target_departed: true,
            departure_proven: true,
            outbound_motion_seen: false,
            ..Default::default()
        };
        let mut motion = inbound;
        motion.latest.closing = closing;
        engine.sync_contact_return(true, true, 6.855831, Some(motion));
        assert_eq!(engine.pass_generation, 415);
        assert_eq!(engine.fired_generation, Some(415));
    }
}

#[test]
fn fast_outward_curves_hold_until_an_incoming_deadline() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        hold: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__fast_turn.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut returned = false;
    let mut premature = Vec::new();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(
            0xb000 + offsets::primitive::position(),
            sub(frame.ball, frame.relative),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.reported,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command,
        );
        process.set(
            0xa000 + 0x18,
            if frame.local_target {
                *b"local"
            } else {
                *b"other"
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                at,
            )
            .unwrap();
        // the old capture's incoming hold labels assumed visual motion led the server.
        if frame.hold && closing(frame.relative, frame.command) < -5.0 && engine.has_intent() {
            premature.push((
                frame.at_us,
                telemetry.decision,
                telemetry.conservative_tti_ms,
            ));
        }
        if frame.local_target && closing(frame.relative, frame.command) > 5.0 {
            returned |= engine.has_intent();
        }
    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        returned,
        "the physical return must remain eligible before contact"
    );
}

#[test]
fn close_target_return_rearms_before_the_command_velocity_catches_up() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        hold: bool,
        return_ready: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__close_return.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::OutboundProof;
    engine.fired_generation = Some(engine.pass_generation);
    engine.pass_min_distance = Some(0.23265095);
    engine.outbound_peak_distance = Some(0.81993747);
    engine.departure_proven = true;
    engine.outbound_motion_seen = true;
    engine.last_local_target = true;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut returned = false;
    let mut premature = Vec::new();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(
            0xb000 + offsets::primitive::position(),
            sub(frame.ball, frame.relative),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.reported,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command,
        );
        process.set(
            0xa000 + 0x18,
            if frame.local_target {
                *b"local"
            } else {
                *b"other"
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                at,
            )
            .unwrap();
        if frame.hold && telemetry.would_fire {
            premature.push((
                frame.at_us,
                telemetry.decision,
                telemetry.conservative_tti_ms,
            ));
        }
        if frame.return_ready {
            returned |= telemetry.would_fire;
        }
    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        returned,
        "the physical return must remain eligible before contact"
    );
}

#[test]
fn target_handoff_remains_pending_until_close_separation_is_observed() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        hold: bool,
        return_ready: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__delayed_handoff.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(engine.pass_generation);
    engine.pass_min_distance = Some(89.01459);
    engine.outbound_peak_distance = None;
    engine.departure_proven = false;
    engine.outbound_motion_seen = false;
    engine.last_local_target = true;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut returned = false;
    let mut premature = Vec::new();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(
            0xb000 + offsets::primitive::position(),
            sub(frame.ball, frame.relative),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.reported,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command,
        );
        process.set(
            0xa000 + 0x18,
            if frame.local_target {
                *b"local"
            } else {
                *b"other"
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                at,
            )
            .unwrap();
        if frame.hold && engine.has_intent() {
            premature.push((
                frame.at_us,
                telemetry.decision,
                telemetry.conservative_tti_ms,
            ));
        }
        if frame.return_ready {
            returned |= engine.has_intent();
        }
    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        returned,
        "the physical return must remain eligible before contact"
    );
}

#[test]
fn incoming_command_cannot_spend_parry_while_fast_physical_motion_stays_outward() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        hold: bool,
        #[serde(rename = "return_ready")]
        command_incoming: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__late_visual_turn.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut incoming_commands = 0;
    let mut premature = Vec::new();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(
            0xb000 + offsets::primitive::position(),
            sub(frame.ball, frame.relative),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.reported,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command,
        );
        process.set(
            0xa000 + 0x18,
            if frame.local_target {
                *b"local"
            } else {
                *b"other"
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                at,
            )
            .unwrap();
        if (frame.hold || frame.command_incoming) && engine.has_intent() {
            premature.push((
                frame.at_us,
                telemetry.decision,
                telemetry.conservative_tti_ms,
            ));
        }
        if frame.command_incoming {
            incoming_commands += 1;
        }
    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        incoming_commands > 0,
        "the fixture must include the conflicting inward command"
    );
}

#[test]
fn target_handoff_rearms_an_incoming_command_before_visual_reversal() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        hold: bool,
        return_ready: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__command_handoff.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::OutboundProof;
    engine.fired_generation = Some(engine.pass_generation);
    engine.pass_min_distance = Some(3.7902086);
    engine.departure_proven = true;
    engine.outbound_velocity = Some(Vec3 {
        x: 523.6957,
        y: 67.75255,
        z: -255.78549,
    });
    engine.last_local_target = true;
    engine.cache.player.as_mut().unwrap().collider_size = Some(Vec3 {
        x: 2.0,
        y: 2.0,
        z: 1.0,
    });
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut returned = false;
    let mut premature = Vec::new();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(
            0xb000 + offsets::primitive::position(),
            sub(frame.ball, frame.relative),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.reported,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command,
        );
        process.set(
            0xa000 + 0x18,
            if frame.local_target {
                *b"local"
            } else {
                *b"other"
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                at,
            )
            .unwrap();
        if frame.hold && engine.has_intent() {
            premature.push((
                frame.at_us,
                telemetry.decision,
                telemetry.conservative_tti_ms,
            ));
        }
        if frame.return_ready {
            returned |= engine.has_intent();
        }
    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        returned,
        "the returned target must rearm while the command is incoming"
    );
}

#[test]
fn valid_retarget_rearms_without_an_outward_radial_segment() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        hold: bool,
        return_ready: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__inbound_handoff.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Committed;
    engine.fired_generation = Some(engine.pass_generation);
    engine.pass_min_distance = Some(20.828913);
    engine.last_local_target = true;
    engine.cache.player.as_mut().unwrap().collider_size = Some(Vec3 {
        x: 2.0,
        y: 2.0,
        z: 1.0,
    });
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut returned = false;
    let mut premature = Vec::new();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(
            0xb000 + offsets::primitive::position(),
            sub(frame.ball, frame.relative),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.reported,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command,
        );
        process.set(
            0xa000 + 0x18,
            if frame.local_target {
                *b"local"
            } else {
                *b"other"
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                at,
            )
            .unwrap();
        if frame.hold && engine.has_intent() {
            premature.push((
                frame.at_us,
                telemetry.decision,
                telemetry.conservative_tti_ms,
            ));
        }
        if frame.return_ready {
            returned |= engine.has_intent();
        }
    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        returned,
        "a valid incoming retarget must not require an outward radial segment"
    );
}

#[test]
fn oblique_incoming_command_meets_the_existing_lead_budget() {
    #[derive(Deserialize)]
    struct Frame {
        at_us: u64,
        ball: Vec3,
        relative: Vec3,
        reported: Vec3,
        command: Vec3,
        local_target: bool,
        hold: bool,
        return_ready: bool,
    }
    let frames: Vec<Frame> =
        serde_json::from_str(include_str!("fixtures/__oblique_return.json")).unwrap();
    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 180.0, 1, 1.0);
    engine.motion.reset();
    engine.reset_generation();
    engine.pass_phase = PassPhase::Armed;
    engine.fired_generation = None;
    engine.pass_min_distance = Some(16.954037);
    engine.last_local_target = true;
    engine.cache.player.as_mut().unwrap().collider_size = Some(Vec3 {
        x: 2.0,
        y: 2.0,
        z: 1.0,
    });
    let settings = AutoParrySettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        ..Default::default()
    };
    let mut returned = false;
    let mut decisions = Vec::new();
    let mut premature = Vec::new();
    for frame in frames {
        let at = now + Duration::from_micros(frame.at_us);
        engine.cache.last_ball_scan = Some(at);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.validated_at = at;
        engine.cache.player.as_mut().unwrap().validated_at = at;
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(
            0xb000 + offsets::primitive::position(),
            sub(frame.ball, frame.relative),
        );
        process.set(
            0x8000 + offsets::primitive::assembly_linear_velocity(),
            frame.reported,
        );
        process.set(
            0xc000 + offsets::linear_velocity::VECTOR_VELOCITY,
            frame.command,
        );
        process.set(
            0xa000 + 0x18,
            if frame.local_target {
                *b"local"
            } else {
                *b"other"
            },
        );
        let telemetry = engine
            .evaluate(
                &process,
                0x1000,
                0x2000,
                None,
                Some(480.0),
                &settings,
                activity,
                4.0,
                at,
            )
            .unwrap();
        if frame.hold && engine.has_intent() {
            premature.push((
                frame.at_us,
                telemetry.decision.clone(),
                telemetry.conservative_tti_ms,
            ));
        }
        if frame.return_ready {
            decisions.push((
                frame.at_us,
                telemetry.decision.clone(),
                telemetry.required_lead_ms,
                telemetry.conservative_tti_ms,
            ));
            returned |= engine.has_intent();
        }
    }
    assert!(
        premature.is_empty(),
        "premature curved-return inputs: {premature:?}"
    );
    assert!(
        returned,
        "an incoming homing deadline must not wait for a straight ray intersection: {decisions:?}"
    );
}
