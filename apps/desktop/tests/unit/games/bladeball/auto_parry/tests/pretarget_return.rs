#![allow(non_upper_case_globals)]
use super::*;

fn observe_opponent_contact(engine: &mut AutoParryEngine, ball: &BallState) {

    let target = crate::games::bladeball::target::CursorTarget {
        player_address: 2,
        character_address: 3,
        generation: 1,
        name: ball.target.clone(),
        projected: false,
        screen: Default::default(),
        cursor: Default::default(),
        view_center: Default::default(),
        screen_distance: 0.0,
        sampled_at_ms: unix_ms(),
        position: Some(ball.position),
    };
    engine.tracked_ball = Some(ball.address);
    engine.set_return_target(Some(&target));
    engine.observe_return_target(ball, "local", 6.0, target.sampled_at_ms, Instant::now());
    assert!(engine.opponent_reached);

}

#[derive(Clone, Copy)]
struct Frame {
    at_ms: u64,
    before_death_ms: i64,
    ball: Vec3,
    relative: Vec3,
    reported: Vec3,
    command: Vec3,
    local_target: bool,
    from_local: bool,
}

#[test]
fn wide_outgoing_loop_needs_spatial_opponent_contact() {

    let now = Instant::now();
    let now_ms = unix_ms();
    let opponent = Vec3 { x: -412.8032, y: 27.219166, z: 6.320409 };
    let mut ball = BallState {
        address: 1,
        name: "ball".into(),
        target: "other".into(),
        from: Some("local".into()),
        position: Vec3 { x: -357.1769, y: 45.54311, z: 8.47848 },
        reported_velocity: Vec3 { x: 648.43115, y: -128.73079, z: -29.075882 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: -137.36691, y: -137.95947, z: -459.55737 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let target = crate::games::bladeball::target::CursorTarget {
        player_address: 2,
        character_address: 3,
        generation: 1,
        name: "other".into(),
        projected: false,
        screen: Default::default(),
        cursor: Default::default(),
        view_center: Default::default(),
        screen_distance: 0.0,
        sampled_at_ms: now_ms,
        position: Some(opponent),
    };
    let mut engine = AutoParryEngine {
        tracked_ball: Some(1),
        pass_generation: 197,
        fired_generation: Some(197),
        pass_phase: PassPhase::OutboundProof,
        target_departed: true,
        departure_proven: true,
        outbound_motion_seen: true,
        outbound_peak_distance: Some(168.88358),
        input_ack_state: InputAckState::Acknowledged,
        ..Default::default()
    };
    engine.set_return_target(Some(&target));
    engine.observe_return_target(&ball, "local", 6.0, now_ms, now);
    assert!(!engine.opponent_reached);
    assert!(length(sub(ball.position, opponent)) > 58.0);
    let observed = ball.reported_velocity;
    let relative = Vec3 { x: -34.231262, y: 6.801893, z: 1.5404749 };
    let mut motion = external2_state::estimate(observed, length(observed), 1.0, 0.017);
    motion.relative = relative;
    motion.latest.closing = closing(relative, observed);
    motion.distinct_segments = 3;
    let curve = CurveResult { valid: true, dot: 1.0, ..Default::default() };
    assert!(!engine.sync_predictive_return(
        &ball, "local", motion, curve, CollisionGeometry::sphere(8.0), Some(147.83502), 0.120,
    ));
    assert_eq!(engine.pass_generation, 197);

    // identical timing only becomes eligible after actual opponent contact.
    ball.position = opponent;
    engine.observe_return_target(&ball, "local", 6.0, now_ms + 1, now + Duration::from_millis(1));
    assert!(engine.opponent_reached);
    assert!(engine.sync_predictive_return(
        &ball, "local", motion, curve, CollisionGeometry::sphere(8.0), Some(147.83502), 0.120,
    ));
    assert_eq!(engine.pass_generation, 198);
    assert!(!engine.opponent_reached);
    assert!(engine.opponent_sample.is_none());

    for (age, replaced, expected) in [(20, false, true), (51, false, false), (20, true, false)] {

        engine.fired_generation = Some(198);
        engine.set_return_target(None);
        engine.set_return_target(Some(&target));
        ball.position = Vec3 { x: opponent.x - 12.0, ..opponent };
        engine.observe_return_target(&ball, "local", 6.0, now_ms, now);
        if replaced {

            let mut replacement = target.clone();
            replacement.character_address = 4;
            engine.set_return_target(Some(&replacement));

        }
        ball.position.x = opponent.x + 12.0;
        engine.observe_return_target(&ball, "local", 6.0, now_ms + age, now + Duration::from_millis(age));
        assert_eq!(engine.opponent_reached, expected, "age {age}, replaced {replaced}");

    }

}

#[test]
fn outbound_contact_survives_delayed_target_labels_without_rearming() {

    let now = Instant::now();
    let now_ms = unix_ms();
    let target = crate::games::bladeball::target::CursorTarget {
        player_address: 2,
        character_address: 3,
        generation: 1,
        name: "other".into(),
        projected: false,
        screen: Default::default(),
        cursor: Default::default(),
        view_center: Default::default(),
        screen_distance: 0.0,
        sampled_at_ms: now_ms,
        position: Some(Vec3 { x: -216.96655, y: 27.219166, z: -149.03592 }),
    };
    let captured = BallState {
        address: 1,
        name: "ball".into(),
        target: "local".into(),
        from: Some("other".into()),
        position: Vec3 { x: -213.89516, y: 24.977848, z: -150.75981 },
        reported_velocity: Vec3::default(),
        reported_velocity_valid: true,
        command_velocity: None,
        radius: 1.5,
        snapshot_consistent: true,
    };
    for invalid in 0..7 {

        let mut ball = captured.clone();
        let mut engine = AutoParryEngine {
            tracked_ball: Some(1),
            pass_generation: 337,
            fired_generation: Some(337),
            pass_phase: PassPhase::OutboundProof,
            departure_proven: true,
            outbound_motion_seen: true,
            ..Default::default()
        };
        engine.set_return_target(Some(&target));
        match invalid {

            1 => engine.pass_phase = PassPhase::Committed,
            2 => engine.departure_proven = false,
            3 => engine.outbound_motion_seen = false,
            4 => ball.from = Some("unrelated".into()),
            5 => ball.snapshot_consistent = false,
            6 => engine.fired_generation = Some(336),
            _ => {},

        }
        engine.observe_return_target(&ball, "local", 6.0, now_ms, now);
        assert_eq!(engine.opponent_reached, invalid == 0, "case {invalid}");
        assert_eq!(engine.pass_generation, 337);
        assert_eq!(engine.fired_generation, Some(if invalid == 6 { 336 } else { 337 }));
        assert!(!engine.has_intent());
        if invalid == 0 {

            ball.target = "other".into();
            ball.from = Some("local".into());
            ball.position.x += 40.0;
            engine.observe_return_target(&ball, "local", 6.0, now_ms + 20, now + Duration::from_millis(20));
            assert!(engine.opponent_reached);
            engine.ball_missing_since = Some(now);
            engine.sync_ball(1, now + Duration::from_millis(100));
            assert!(!engine.opponent_reached);
            assert!(engine.opponent_sample.is_none());

        }

    }

}

const __frames: &[Frame] = &[
    Frame {
        at_ms: 0,
        before_death_ms: -165,
        ball: Vec3 { x: -209.14197, y: 26.677652, z: -80.57773 },
        relative: Vec3 { x: 0.8039551, y: -0.54145813, z: -2.8899612 },
        reported: Vec3 { x: -20.778908, y: 2.9953485, z: -23.138386 },
        command: Vec3 { x: -54.177807, y: -0.20269646, z: -68.59103 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 13,
        before_death_ms: -152,
        ball: Vec3 { x: -209.41112, y: 26.713024, z: -80.903076 },
        relative: Vec3 { x: 0.5348053, y: -0.50608635, z: -3.2153091 },
        reported: Vec3 { x: -24.418903, y: 3.1025176, z: -28.15654 },
        command: Vec3 { x: -54.177807, y: -0.20269646, z: -68.59103 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 27,
        before_death_ms: -138,
        ball: Vec3 { x: -209.75702, y: 26.755287, z: -81.32129 },
        relative: Vec3 { x: 0.18890381, y: -0.46382332, z: -3.633522 },
        reported: Vec3 { x: -27.6034, y: 3.1962762, z: -32.546738 },
        command: Vec3 { x: -51.448517, y: -2.8699539, z: -68.36244 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 39,
        before_death_ms: -126,
        ball: Vec3 { x: -210.12172, y: 26.797632, z: -81.748795 },
        relative: Vec3 { x: -0.17579651, y: -0.42147827, z: -4.0610275 },
        reported: Vec3 { x: -27.995209, y: 3.2343671, z: -32.622097 },
        command: Vec3 { x: -58.195683, y: -1.6641504, z: -63.569786 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 48,
        before_death_ms: -117,
        ball: Vec3 { x: -210.3258, y: 26.824717, z: -81.92634 },
        relative: Vec3 { x: -0.3798828, y: -0.39439392, z: -4.238571 },
        reported: Vec3 { x: -24.504414, y: 3.3497465, z: -23.991259 },
        command: Vec3 { x: -58.195683, y: -1.6641504, z: -63.569786 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 57,
        before_death_ms: -108,
        ball: Vec3 { x: -210.49881, y: 26.853079, z: -82.00211 },
        relative: Vec3 { x: -0.55288696, y: -0.36603165, z: -4.3143463 },
        reported: Vec3 { x: -18.318779, y: 3.5541968, z: -8.69755 },
        command: Vec3 { x: -65.49532, y: -0.47945166, z: -57.48922 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 61,
        before_death_ms: -104,
        ball: Vec3 { x: -210.57191, y: 26.867771, z: -82.00038 },
        relative: Vec3 { x: -0.6259918, y: -0.35133934, z: -4.3126144 },
        reported: Vec3 { x: -14.527029, y: 3.679524, z: 0.67738724 },
        command: Vec3 { x: -65.49532, y: -0.47945166, z: -57.48922 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 65,
        before_death_ms: -100,
        ball: Vec3 { x: -210.64929, y: 26.886625, z: -81.95993 },
        relative: Vec3 { x: -0.70336914, y: -0.3324852, z: -4.2721634 },
        reported: Vec3 { x: -9.381092, y: 3.8496099, z: 13.40049 },
        command: Vec3 { x: -65.49532, y: -0.47945166, z: -57.48922 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 69,
        before_death_ms: -96,
        ball: Vec3 { x: -210.69919, y: 26.902124, z: -81.8962 },
        relative: Vec3 { x: -0.7532654, y: -0.31698608, z: -4.208435 },
        reported: Vec3 { x: -5.0876093, y: 3.9915204, z: 24.015944 },
        command: Vec3 { x: -65.49532, y: -0.47945166, z: -57.48922 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 75,
        before_death_ms: -90,
        ball: Vec3 { x: -210.75845, y: 26.930172, z: -81.71566 },
        relative: Vec3 { x: -0.8125305, y: -0.28893852, z: -4.027893 },
        reported: Vec3 { x: 2.4050722, y: 4.239172, z: 42.541267 },
        command: Vec3 { x: -73.58829, y: 0.7327401, z: -49.65548 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 81,
        before_death_ms: -84,
        ball: Vec3 { x: -210.77762, y: 26.951956, z: -81.52148 },
        relative: Vec3 { x: -0.83169556, y: -0.2671547, z: -3.8337097 },
        reported: Vec3 { x: 7.6589103, y: 4.4128246, z: 55.53115 },
        command: Vec3 { x: -73.58829, y: 0.7327401, z: -49.65548 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 92,
        before_death_ms: -73,
        ball: Vec3 { x: -210.77817, y: 26.964651, z: -81.38796 },
        relative: Vec3 { x: -0.8322449, y: -0.25445938, z: -3.7001953 },
        reported: Vec3 { x: 10.391094, y: 4.50313, z: 62.28636 },
        command: Vec3 { x: 61.87876, y: 4.090907, z: 59.132027 },
        local_target: true,
        from_local: false,
    },
];

const __acknowledged_departure_frames: &[Frame] = &[
    Frame {
        at_ms: 0,
        before_death_ms: -488,
        ball: Vec3 { x: -252.00043, y: 26.249777, z: -124.63696 },
        relative: Vec3 { x: 5.4248962, y: -0.96933556, z: 7.7211304 },
        reported: Vec3 { x: -0.048576117, y: 0.075953245, z: 3.3101847 },
        command: Vec3 { x: 13.501191, y: -7.429639, z: 40.085716 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 29,
        before_death_ms: -459,
        ball: Vec3 { x: -252.09132, y: 26.262941, z: -124.73709 },
        relative: Vec3 { x: 5.3339996, y: -0.95617104, z: 7.621002 },
        reported: Vec3 { x: -3.9927828, y: 0.5751735, z: -4.616771 },
        command: Vec3 { x: 11.724747, y: -6.926307, z: 35.574554 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 51,
        before_death_ms: -437,
        ball: Vec3 { x: -252.25615, y: 26.285982, z: -124.961876 },
        relative: Vec3 { x: 5.169174, y: -0.93313026, z: 7.3962173 },
        reported: Vec3 { x: -5.8460026, y: 0.8096702, z: -8.354077 },
        command: Vec3 { x: 8.215486, y: -5.855274, z: 26.539494 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 69,
        before_death_ms: -420,
        ball: Vec3 { x: -252.40553, y: 26.30595, z: -125.210754 },
        relative: Vec3 { x: 5.0197906, y: -0.91316223, z: 7.147339 },
        reported: Vec3 { x: -9.05883, y: 1.2161735, z: -14.839258 },
        command: Vec3 { x: 6.407561, y: -5.281092, z: 21.848597 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 91,
        before_death_ms: -398,
        ball: Vec3 { x: -252.64581, y: 26.337614, z: -125.63373 },
        relative: Vec3 { x: 4.7795105, y: -0.88149834, z: 6.724365 },
        reported: Vec3 { x: -12.318378, y: 1.6285881, z: -21.418743 },
        command: Vec3 { x: 4.653009, y: -4.706156, z: 17.267866 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 109,
        before_death_ms: -380,
        ball: Vec3 { x: -252.93372, y: 26.37552, z: -126.14104 },
        relative: Vec3 { x: 4.4916077, y: -0.8435917, z: 6.2170563 },
        reported: Vec3 { x: -13.234467, y: 1.7445424, z: -23.26736 },
        command: Vec3 { x: 2.8476017, y: -4.1080008, z: 12.5438175 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 129,
        before_death_ms: -360,
        ball: Vec3 { x: -253.3308, y: 26.42705, z: -126.85945 },
        relative: Vec3 { x: 4.094528, y: -0.79206276, z: 5.498642 },
        reported: Vec3 { x: -17.321682, y: 2.2626405, z: -31.506557 },
        command: Vec3 { x: -0.75274295, y: -2.888607, z: 3.0802834 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 151,
        before_death_ms: -338,
        ball: Vec3 { x: -253.764, y: 26.48293, z: -127.663155 },
        relative: Vec3 { x: 3.661316, y: -0.73618317, z: 4.6949387 },
        reported: Vec3 { x: -21.307318, y: 2.7678616, z: -39.540977 },
        command: Vec3 { x: -2.5895348, y: -2.259246, z: -1.7596067 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 345,
        before_death_ms: -143,
        ball: Vec3 { x: -254.70982, y: 26.9066, z: -128.3344 },
        relative: Vec3 { x: 2.7154999, y: -0.31251144, z: 4.023697 },
        reported: Vec3 { x: 14.618422, y: -5.7463713, z: 30.007448 },
        command: Vec3 { x: -44.428673, y: 49.575535, z: -15.31719 },
        local_target: true,
        from_local: false,
    },
];

const __curved_near_pass_frames: &[Frame] = &[
    Frame {
        at_ms: 0,
        before_death_ms: -947,
        ball: Vec3 { x: 15.772736, y: 25.674925, z: -7.612564 },
        relative: Vec3 { x: 15.772736, y: 25.674925, z: -7.612564 },
        reported: Vec3 { x: -109.55025, y: -96.075, z: 52.9039 },
        command: Vec3 { x: 21.884506, y: -70.94112, z: -272.62674 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 17,
        before_death_ms: -930,
        ball: Vec3 { x: 13.5466, y: 23.495638, z: -6.5380898 },
        relative: Vec3 { x: 13.5466, y: 23.495638, z: -6.5380898 },
        reported: Vec3 { x: -110.46548, y: -108.07738, z: 53.337357 },
        command: Vec3 { x: 30.41518, y: -69.09272, z: -269.03387 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 28,
        before_death_ms: -919,
        ball: Vec3 { x: 12.400238, y: 22.100855, z: -5.9855328 },
        relative: Vec3 { x: 12.400238, y: 22.100855, z: -5.9855328 },
        reported: Vec3 { x: -111.619385, y: -124.2547, z: 53.880375 },
        command: Vec3 { x: 39.444294, y: -67.00555, z: -264.8738 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 39,
        before_death_ms: -908,
        ball: Vec3 { x: 10.887299, y: 20.036482, z: -5.2566833 },
        relative: Vec3 { x: 10.887299, y: 20.036482, z: -5.2566833 },
        reported: Vec3 { x: -113.470764, y: -150.21031, z: 54.75161 },
        command: Vec3 { x: 49.169212, y: -64.62099, z: -260.01672 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 48,
        before_death_ms: -899,
        ball: Vec3 { x: 10.183807, y: 19.008013, z: -4.917845 },
        relative: Vec3 { x: 10.183807, y: 19.008013, z: -4.917845 },
        reported: Vec3 { x: -114.31051, y: -161.9831, z: 55.146782 },
        command: Vec3 { x: 49.169212, y: -64.62099, z: -260.01672 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 58,
        before_death_ms: -889,
        ball: Vec3 { x: 8.660095, y: 16.668814, z: -4.183792 },
        relative: Vec3 { x: 8.660095, y: 16.668814, z: -4.183792 },
        reported: Vec3 { x: -115.73997, y: -182.02353, z: 55.819466 },
        command: Vec3 { x: 59.4995, y: -61.936623, z: -254.43727 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 68,
        before_death_ms: -879,
        ball: Vec3 { x: 7.6767273, y: 15.09963, z: -3.709816 },
        relative: Vec3 { x: 7.6767273, y: 15.09963, z: -3.709816 },
        reported: Vec3 { x: -116.16171, y: -187.93619, z: 56.017937 },
        command: Vec3 { x: 69.49314, y: -59.155655, z: -248.5357 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 79,
        before_death_ms: -868,
        ball: Vec3 { x: 6.8888855, y: 13.239317, z: -3.4427986 },
        relative: Vec3 { x: 6.8888855, y: 13.239317, z: -3.4427986 },
        reported: Vec3 { x: -109.297264, y: -182.36853, z: 39.624485 },
        command: Vec3 { x: 69.49314, y: -59.155655, z: -248.5357 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 87,
        before_death_ms: -860,
        ball: Vec3 { x: 7.0574646, y: 12.353239, z: -3.7842674 },
        relative: Vec3 { x: 7.0574646, y: 12.353239, z: -3.7842674 },
        reported: Vec3 { x: -95.839676, y: -170.9363, z: 7.560528 },
        command: Vec3 { x: 80.51889, y: -55.946133, z: -241.62723 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 100,
        before_death_ms: -847,
        ball: Vec3 { x: 8.455414, y: 11.104773, z: -5.487362 },
        relative: Vec3 { x: 8.455414, y: 11.104773, z: -5.487362 },
        reported: Vec3 { x: -56.29895, y: -137.3464, z: -86.648926 },
        command: Vec3 { x: 80.51889, y: -55.946133, z: -241.62723 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 109,
        before_death_ms: -838,
        ball: Vec3 { x: 9.884796, y: 10.489832, z: -7.3737774 },
        relative: Vec3 { x: 9.884796, y: 10.489832, z: -7.3737774 },
        reported: Vec3 { x: -25.069622, y: -110.81705, z: -161.0557 },
        command: Vec3 { x: 91.66424, y: -52.506714, z: -234.1056 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 118,
        before_death_ms: -829,
        ball: Vec3 { x: 10.607025, y: 10.224627, z: -8.47892 },
        relative: Vec3 { x: 10.607025, y: 10.224627, z: -8.47892 },
        reported: Vec3 { x: -10.658545, y: -98.574814, z: -195.39145 },
        command: Vec3 { x: 91.66424, y: -52.506714, z: -234.1056 },
        local_target: false,
        from_local: true,
    },
    Frame {
        at_ms: 127,
        before_death_ms: -820,
        ball: Vec3 { x: 12.204163, y: 9.475264, z: -11.978319 },
        relative: Vec3 { x: 12.204163, y: 9.475264, z: -11.978319 },
        reported: Vec3 { x: 17.824554, y: -74.37838, z: -263.25507 },
        command: Vec3 { x: 103.871376, y: -48.58758, z: -225.44954 },
        local_target: false,
        from_local: true,
    },
];

fn replay_frames_with_closest(
    frames: &[Frame],
    outbound_motion_seen: bool,
    input_ack_state: InputAckState,
    pass_min_distance: f32,
    outbound_peak_distance: f32,
    outbound_velocity: Vec3,
    closest_player_distance: Option<f32>,
    opponent_contact: bool,
) -> Vec<(i64, bool, bool)> {

    let now = Instant::now();
    let (process, mut engine) = generation::return_fixture(now, 100.0, 1, 1.0);
    engine.motion.reset();
    engine.command.reset();
    engine.pass_generation = 5;
    engine.pass_phase = PassPhase::OutboundProof;
    engine.fired_generation = Some(5);
    engine.input_ack_state = input_ack_state;
    engine.last_local_target = false;
    engine.target_departed = true;
    engine.departure_proven = true;
    engine.outbound_motion_seen = outbound_motion_seen;
    engine.pass_min_distance = Some(pass_min_distance);
    engine.outbound_peak_distance = Some(outbound_peak_distance);
    engine.outbound_velocity = Some(outbound_velocity);
    // only return tails that reached the opponent may seed contact.
    if opponent_contact {
        observe_opponent_contact(
            &mut engine,
            &BallState {
                address: 0x7000,
                name: "ball".into(),
                target: "other".into(),
                from: Some("local".into()),
                position: frames[0].ball,
                reported_velocity: outbound_velocity,
                reported_velocity_valid: true,
                command_velocity: Some(outbound_velocity),
                radius: 1.5,
                snapshot_consistent: true,
            },
        );
    }
    let settings = AutoParrySettings { accuracy: 1.050_707, ..Default::default() };
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        input_allowed: true,
        closest_player_distance,
        ..Default::default()
    };
    let mut input = FakeInput::default();
    let mut dispatches = Vec::new();
    for frame in frames {

        let at = now + Duration::from_millis(frame.at_ms);
        engine.cache.last_ball_scan = Some(at);
        engine.cache.player.as_mut().unwrap().validated_at = at;
        engine.cooldown.local_player = 0x2000;
        engine.cooldown.gradient = Some(0xd000);
        engine.cooldown.resolved_at = Some(at);
        process.set(0xd000 + offsets::ui_gradient::offset() + size_of::<f32>(), 0.5_f32);
        let cached = engine.cache.ball.as_mut().unwrap();
        cached.validated_at = at;
        cached.target_resolved_at = at;
        cached.linear_velocity = Some(0xc000);
        cached.from_attribute = Some(0xe000);
        process.set(0xe000 + 0x18, if frame.from_local { *b"local" } else { *b"other" });
        process.set(0xe000 + 0x18 + offsets::misc::string_length(), 5_u64);
        process.set(0x8000 + offsets::primitive::position(), frame.ball);
        process.set(0xb000 + offsets::primitive::position(), sub(frame.ball, frame.relative));
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), frame.reported);
        process.set(0xc000 + offsets::linear_velocity::vector_velocity(), frame.command);
        process.set(0xa000 + 0x18, if frame.local_target { *b"local" } else { *b"other" });
        let telemetry =
            engine.evaluate(&process, 0x1000, 0x2000, None, Some(480.0), &settings, activity, 4.0, at).unwrap();
        assert_eq!(telemetry.pass_generation, engine.pass_generation);
        assert_eq!(telemetry.pass_phase, engine.pass_phase.as_str());
        if engine.has_intent() {

            dispatches.push((frame.before_death_ms, frame.local_target, telemetry.predictive_return));
            engine.dispatch_ready(telemetry, &settings, activity, &mut input, at);

        }

    }
    dispatches

}

fn replay_frames(
    frames: &[Frame],
    outbound_motion_seen: bool,
    input_ack_state: InputAckState,
    pass_min_distance: f32,
    outbound_peak_distance: f32,
    outbound_velocity: Vec3,
) -> Vec<(i64, bool, bool)> {

    replay_frames_with_closest(
        frames,
        outbound_motion_seen,
        input_ack_state,
        pass_min_distance,
        outbound_peak_distance,
        outbound_velocity,
        Some(22.952951),
        true,
    )

}

fn replay_with_departure(outbound_motion_seen: bool, input_ack_state: InputAckState) -> Vec<(i64, bool, bool)> {

    replay_frames(
        __frames,
        outbound_motion_seen,
        input_ack_state,
        2.7051039,
        4.3197584,
        Vec3 { x: -54.177807, y: -0.20269646, z: -68.59103 },
    )

}

fn replay() -> Vec<(i64, bool, bool)> {

    replay_with_departure(true, InputAckState::Cancelled)

}

#[test]
fn physical_return_dispatches_before_the_replicated_target_edge() {

    let dispatches = replay();
    assert_eq!(dispatches.len(), 1, "one return, one input: {dispatches:?}");
    assert!(
        dispatches[0].0 <= -96,
        "the replicated target edge is too late: {dispatches:?}"
    );
    assert!(!dispatches[0].1, "the replay must exercise pretarget input");
    assert!(dispatches[0].2, "the early input must carry return proof");

}

#[test]
fn acknowledged_origin_departure_waits_for_the_return_deadline() {

    let dispatches = replay_frames(
        __acknowledged_departure_frames,
        false,
        InputAckState::Acknowledged,
        8.410389,
        9.48604,
        Vec3 { x: 9.597455, y: -8.108467, z: 50.977154 },
    );
    assert_eq!(dispatches.len(), 1, "one return, one input: {dispatches:?}");
    assert!(
        (-200..0).contains(&dispatches[0].0),
        "the return must be handled before contact without a 380 ms preparry: {dispatches:?}"
    );

}

#[test]
fn separated_clash_return_predicts_before_the_target_edge() {

    let frames = [
        Frame {
            at_ms: 0,
            before_death_ms: -105,
            ball: Vec3 { x: -340.68, y: 27.336239, z: -105.19295 },
            relative: Vec3 { x: -5.748993, y: 0.11712837, z: 15.163132 },
            reported: Vec3 { x: 73.628845, y: -2.866186, z: -249.25595 },
            command: Vec3 { x: -105.69759, y: -28.089863, z: 361.92642 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 5,
            before_death_ms: -100,
            ball: Vec3 { x: -340.0456, y: 27.341219, z: -105.89369 },
            relative: Vec3 { x: -5.1145935, y: 0.12210846, z: 14.462387 },
            reported: Vec3 { x: 86.90184, y: -3.3389707, z: -301.33234 },
            command: Vec3 { x: -105.69759, y: -28.089863, z: 361.92642 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 10,
            before_death_ms: -95,
            ball: Vec3 { x: -339.41745, y: 27.34286, z: -106.7733 },
            relative: Vec3 { x: -4.48645, y: 0.12374878, z: 13.582779 },
            reported: Vec3 { x: 98.517136, y: -3.7527082, z: -346.90475 },
            command: Vec3 { x: -105.69759, y: -28.089863, z: 361.92642 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 16,
            before_death_ms: -89,
            ball: Vec3 { x: -338.21738, y: 27.333832, z: -109.126076 },
            relative: Vec3 { x: -3.286377, y: 0.1147213, z: 11.230003 },
            reported: Vec3 { x: 115.10197, y: -4.3434606, z: -411.97504 },
            command: Vec3 { x: -105.69759, y: -28.089863, z: 361.92642 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 33,
            before_death_ms: -72,
            ball: Vec3 { x: -336.70932, y: 27.276878, z: -114.2849 },
            relative: Vec3 { x: -1.7783203, y: 0.057767868, z: 6.0711823 },
            reported: Vec3 { x: 121.86734, y: -3.9265935, z: -428.05338 },
            command: Vec3 { x: 101.44147, y: 4.3179383, z: -435.1292 },
            local_target: true,
            from_local: false,
        },
    ];
    let dispatches = replay_frames(
        &frames,
        false,
        InputAckState::Acknowledged,
        13.400005,
        18.013535,
        Vec3 { x: -161.70, y: 149.48, z: 281.02 },
    );
    assert_eq!(dispatches.len(), 1, "one return, one input: {dispatches:?}");
    assert!(
        dispatches[0].0 <= -89,
        "the close return must beat the replicated target edge: {dispatches:?}"
    );
    assert!(!dispatches[0].1, "the replay must exercise pretarget input");
    assert!(dispatches[0].2, "the early input must carry return proof");

}

#[test]
fn post_parry_replication_lag_does_not_fire_a_duplicate() {

    let frames = [
        Frame {
            at_ms: 0,
            before_death_ms: -1_083,
            ball: Vec3 { x: -322.9609, y: 25.705246, z: -100.06812 },
            relative: Vec3 { x: 32.905396, y: -1.5138645, z: -32.996696 },
            reported: Vec3 { x: -195.72104, y: -2.0013738, z: 186.08968 },
            command: Vec3 { x: 145.71498, y: 1.7466993, z: 16.69108 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 14,
            before_death_ms: -1_069,
            ball: Vec3 { x: -325.69498, y: 25.689734, z: -97.459694 },
            relative: Vec3 { x: 30.171326, y: -1.529377, z: -30.388268 },
            reported: Vec3 { x: -195.54144, y: -1.8986197, z: 186.38515 },
            command: Vec3 { x: 145.71498, y: 1.7466993, z: 16.69108 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 29,
            before_death_ms: -1_054,
            ball: Vec3 { x: -328.47128, y: 25.694248, z: -94.79294 },
            relative: Vec3 { x: 27.39502, y: -1.5248623, z: -27.721512 },
            reported: Vec3 { x: -195.07745, y: -1.6334816, z: 187.14742 },
            command: Vec3 { x: 162.50633, y: 2.0274677, z: 8.3688135 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 35,
            before_death_ms: -1_048,
            ball: Vec3 { x: -329.66507, y: 25.69936, z: -93.64159 },
            relative: Vec3 { x: 26.201233, y: -1.5197506, z: -26.57016 },
            reported: Vec3 { x: -194.84097, y: -1.4983597, z: 187.53589 },
            command: Vec3 { x: 180.12062, y: 2.3214853, z: -0.090533055 },
            local_target: false,
            from_local: true,
        },
    ];
    let dispatches = replay_frames(
        &frames,
        false,
        InputAckState::Acknowledged,
        46.624443,
        46.624443,
        Vec3 { x: 145.71498, y: 1.7466993, z: 16.69108 },
    );
    assert!(
        dispatches.is_empty(),
        "the physical ball never completed an outbound turn: {dispatches:?}"
    );

}

#[test]
fn accepted_parry_contact_turn_does_not_fire_again() {

    let frames = [
        Frame {
            at_ms: 0,
            before_death_ms: -2_742,
            ball: Vec3 { x: -293.02304, y: 28.946136, z: -110.47006 },
            relative: Vec3 { x: 62.75284, y: 1.727026, z: -45.55268 },
            reported: Vec3 { x: 14.841389, y: 204.94287, z: 338.28088 },
            command: Vec3 { x: -102.58889, y: -3.4189982, z: 82.71696 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 66,
            before_death_ms: -2_676,
            ball: Vec3 { x: -322.6689, y: 26.386099, z: -90.2939 },
            relative: Vec3 { x: 33.106964, y: -0.8330116, z: -25.376518 },
            reported: Vec3 { x: -383.26315, y: -5.892459, z: 320.3304 },
            command: Vec3 { x: 9.799951, y: -0.8979804, z: -13.15711 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 161,
            before_death_ms: -2_581,
            ball: Vec3 { x: -351.56186, y: 26.215971, z: -66.783844 },
            relative: Vec3 { x: 4.21402, y: -1.0031395, z: -1.8664627 },
            reported: Vec3 { x: -130.25803, y: -1.7524062, z: 103.5385 },
            command: Vec3 { x: 151.02428, y: 2.293161, z: -133.52869 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 194,
            before_death_ms: -2_548,
            ball: Vec3 { x: -353.10507, y: 26.158737, z: -65.65219 },
            relative: Vec3 { x: 2.670807, y: -1.0603733, z: -0.7348099 },
            reported: Vec3 { x: -38.036438, y: -1.9624662, z: 27.66138 },
            command: Vec3 { x: 208.34535, y: 3.5883338, z: -182.38676 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 202,
            before_death_ms: -2_540,
            ball: Vec3 { x: -353.15924, y: 26.152203, z: -65.62838 },
            relative: Vec3 { x: 2.6166382, y: -1.0669079, z: -0.71099854 },
            reported: Vec3 { x: -30.136684, y: -1.7862878, z: 20.925274 },
            command: Vec3 { x: 236.70776, y: 4.228683, z: -206.56346 },
            local_target: false,
            from_local: true,
        },
    ];
    let dispatches = replay_frames(
        &frames,
        false,
        InputAckState::Acknowledged,
        93.2,
        93.2,
        Vec3 { x: 9.799951, y: -0.8979804, z: -13.15711 },
    );
    assert!(
        dispatches.is_empty(),
        "the accepted parry's own contact turn is not a new return: {dispatches:?}"
    );

}

#[test]
fn inbound_contact_deceleration_does_not_prove_an_outbound_leg() {

    let relative = Vec3 { x: 10.0, y: 0.0, z: 0.0 };
    let mut motion = external2_state::estimate(Vec3 { x: -5.0, y: 0.0, z: 0.0 }, 100.0, -1.0, 0.01);
    motion.relative = relative;
    motion.latest.closing = 100.0;
    motion.latest.speed = 100.0;
    motion.relative_speed = 100.0;
    let ball = BallState {
        address: 1,
        name: String::new(),
        target: "other".to_string(),
        from: Some("local".to_string()),
        position: relative,
        reported_velocity: Vec3 { x: -100.0, y: 0.0, z: 0.0 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: 100.0, y: 0.0, z: 0.0 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let mut engine = AutoParryEngine {
        pass_generation: 8,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(8),
        target_departed: true,
        departure_proven: true,
        block_cooldown_known: true,
        input_ack_state: InputAckState::Acknowledged,
        ..Default::default()
    };
    engine.sync_origin_return(&ball, "local", relative, Some(motion));
    observe_opponent_contact(&mut engine, &ball);
    assert!(engine.origin_departed);
    assert!(!engine.sync_predictive_return(
        &ball,
        "local",
        motion,
        CurveResult::default(),
        CollisionGeometry::sphere(8.0),
        Some(5.0),
        0.120,
    ));

}

#[test]
fn distant_self_curve_with_a_nearby_bot_does_not_spend_parry() {

    let relative = Vec3 { x: 37.118713, y: -1.3380928, z: -29.192123 };
    let physical = Vec3 { x: -311.22037, y: 3.145276, z: 221.21388 };
    let mut motion = external2_state::estimate(physical, 382.0, 1.0, 0.01);
    motion.relative = relative;
    motion.player_velocity = Vec3::default();
    motion.latest.closing = closing(relative, physical);
    motion.distinct_segments = 3;
    let ball = BallState {
        address: 1,
        name: String::new(),
        target: "other".to_string(),
        from: Some("local".to_string()),
        position: relative,
        reported_velocity: physical,
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: 61.742313, y: -0.5832733, z: -35.6147 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let mut engine = AutoParryEngine {
        pass_generation: 8,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(8),
        target_departed: true,
        departure_proven: true,
        outbound_motion_seen: true,
        pass_min_distance: Some(47.0),
        outbound_peak_distance: Some(55.0),
        block_cooldown_known: true,
        input_ack_state: InputAckState::Acknowledged,
        ..Default::default()
    };
    observe_opponent_contact(&mut engine, &ball);
    assert!(!engine.sync_predictive_return(
        &ball,
        "local",
        motion,
        CurveResult::default(),
        CollisionGeometry::sphere(8.0),
        Some(21.26526),
        0.120,
    ));
    assert_eq!(engine.pass_generation, 8);

}

#[test]
fn observed_return_arms_before_a_delayed_target_even_during_cooldown() {

    let relative = Vec3 { x: 23.89064, y: -2.0402794, z: 7.626938 };
    let observed = Vec3 { x: -349.4891, y: 27.689993, z: -114.303734 };
    let mut motion = external2_state::estimate(observed, 367.0, -9.5, 0.020);
    motion.relative = relative;
    motion.latest.closing = closing(relative, observed);
    let ball = BallState {
        address: 1,
        name: String::new(),
        target: "other".to_string(),
        from: Some("local".to_string()),
        position: relative,
        reported_velocity: Vec3 { x: -26.566116, y: -88.92827, z: -65.59125 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: 386.25748, y: -12.65694, z: 137.18253 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    let curve = CurveResult { valid: true, dot: 0.999957, ..Default::default() };
    let mut engine = AutoParryEngine {
        pass_generation: 219,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(219),
        target_departed: true,
        departure_proven: true,
        outbound_motion_seen: true,
        pass_min_distance: Some(0.9707793),
        outbound_peak_distance: Some(36.003662),
        block_cooldown_known: false,
        block_cooldown_active: true,
        input_ack_state: InputAckState::Acknowledged,
        ..Default::default()
    };
    observe_opponent_contact(&mut engine, &ball);
    assert!(!engine.sync_predictive_return(
        &ball,
        "local",
        motion,
        curve,
        CollisionGeometry::sphere(8.0),
        Some(126.0074),
        0.120,
    ));
    assert_eq!(engine.pass_generation, 219);
    assert!(engine.sync_predictive_return(
        &ball,
        "local",
        motion,
        curve,
        CollisionGeometry::sphere(8.0),
        Some(31.122719),
        0.120,
    ));
    assert_eq!(engine.pass_generation, 220);

    let mut unacknowledged = AutoParryEngine {
        pass_generation: 219,
        pass_phase: PassPhase::OutboundProof,
        fired_generation: Some(219),
        target_departed: true,
        departure_proven: true,
        outbound_motion_seen: true,
        pass_min_distance: Some(0.9707793),
        outbound_peak_distance: Some(36.003662),
        block_cooldown_known: true,
        input_ack_state: InputAckState::Cancelled,
        ..Default::default()
    };
    observe_opponent_contact(&mut unacknowledged, &ball);
    assert!(!unacknowledged.sync_predictive_return(
        &ball,
        "local",
        motion,
        curve,
        CollisionGeometry::sphere(8.0),
        Some(31.122719),
        0.120,
    ));

}

#[test]
fn recorded_inbound_return_keeps_the_observed_opponent_reach() {

    let relative = Vec3 { x: 9.619843, y: -0.12921333, z: -13.771511 };
    let observed = Vec3 { x: -311.22205, y: 2.2661493, z: 476.83618 };
    let mut motion = external2_state::estimate(observed, length(observed), 1.0, 0.017);
    motion.relative = relative;
    motion.player_velocity = Vec3::default();
    motion.latest.closing = closing(relative, observed);
    motion.distinct_segments = 3;
    let ball = BallState {
        address: 1,
        name: String::new(),
        target: "other".to_string(),
        from: Some("local".to_string()),
        position: relative,
        reported_velocity: Vec3 { x: -318.18134, y: 4.2357183, z: 457.6022 },
        reported_velocity_valid: true,
        command_velocity: Some(Vec3 { x: 303.63327, y: -16.888224, z: -346.1437 }),
        radius: 1.5,
        snapshot_consistent: true,
    };
    for (peak, expected) in [(39.04081, true), (16.799185, false)] {

        let mut engine = AutoParryEngine {
            pass_generation: 433,
            pass_phase: PassPhase::OutboundProof,
            fired_generation: Some(433),
            target_departed: true,
            departure_proven: true,
            outbound_motion_seen: true,
            pass_min_distance: Some(8.606463),
            outbound_peak_distance: Some(peak),
            input_ack_state: InputAckState::Acknowledged,
            ..Default::default()
        };
        observe_opponent_contact(&mut engine, &ball);
        assert_eq!(
            engine.sync_predictive_return(
                &ball,
                "local",
                motion,
                CurveResult { valid: true, dot: 0.99949753, ..Default::default() },
                CollisionGeometry::sphere(8.0),
                Some(39.130478),
                0.120,
            ),
            expected,
            "opponent reach for outbound peak {peak}"
        );
        assert_eq!(engine.pass_generation, if expected { 434 } else { 433 });

    }

}

#[test]
fn predictive_near_self_loop_keeps_the_delayed_edge_spent() {

    let now = Instant::now();
    let relative = Vec3 { x: 13.673935, y: -1.5043182, z: 7.535968 };
    let observed = Vec3 { x: -207.7174, y: 1.2682439, z: 78.48684 };
    let mut incoming = external2_state::estimate(observed, closing(relative, observed), -1.90, 0.013);
    incoming.relative = relative;
    let edge_relative = Vec3 { x: -7.700424, y: -1.501915, z: 12.00243 };
    let edge_velocity = Vec3 { x: -370.79623, y: 0.8213019, z: 60.274548 };
    let mut outgoing = external2_state::estimate(edge_velocity, closing(edge_relative, edge_velocity), 3.08, 0.017);
    outgoing.relative = edge_relative;
    for reached_opponent in [false, true] {

        let mut engine = AutoParryEngine {
            tracked_ball: Some(1),
            pass_generation: 111,
            fired_generation: Some(111),
            predictive_generation: Some(111),
            pass_phase: PassPhase::OutboundProof,
            departure_proven: true,
            outbound_motion_seen: true,
            target_departed: true,
            pass_min_distance: Some(0.151),
            outbound_peak_distance: Some(18.366587),
            origin_outbound: Some(edge_velocity),
            cooldown_outbound: Some(edge_velocity),
            ..Default::default()
        };
        if reached_opponent {

            let ball = BallState {
                address: 1,
                name: "ball".into(),
                target: "selected".into(),
                from: Some("local".into()),
                position: Vec3 { x: 62.549, y: 0.0, z: 0.0 },
                reported_velocity: observed,
                reported_velocity_valid: true,
                command_velocity: None,
                radius: 1.5,
                snapshot_consistent: true,
            };
            observe_opponent_contact(&mut engine, &ball);
            engine.outbound_peak_distance = Some(62.549);

        }
        assert_eq!(
            engine.hold_predictive_return(false, Some(incoming), now),
            !reached_opponent,
        );
        let edge_at = now + Duration::from_millis(85);
        let held = engine.hold_predictive_return(true, Some(outgoing), edge_at);
        if !held {
            engine.sync_target_pass(true, length(edge_relative), edge_at);
        }
        assert_eq!(held, !reached_opponent);
        assert_eq!(engine.pass_generation, if reached_opponent { 112 } else { 111 });
        if !reached_opponent {

            assert!(engine.last_local_target);
            assert_eq!(engine.fired_generation, Some(111));
            let mut input = FakeInput::default();
            let result = engine.dispatch_ready(
                BallTelemetryDto::default(),
                &AutoParrySettings::default(),
                FeatureActivity { external2_mode: true, ..Default::default() },
                &mut input,
                edge_at,
            );
            assert_eq!(result.decision, "duplicate_generation");
            assert_eq!(input.parries, 0);
            let mut ball = BallState {
                address: 1,
                name: "ball".into(),
                target: "local".into(),
                from: Some("selected".into()),
                position: edge_relative,
                reported_velocity: edge_velocity,
                reported_velocity_valid: true,
                command_velocity: Some(scale(edge_velocity, -1.0)),
                radius: 1.5,
                snapshot_consistent: true,
            };
            assert!(!engine.sync_origin_return(&ball, "local", edge_relative, Some(outgoing)));
            assert_eq!(engine.pass_generation, 111);
            assert!(engine.origin_outbound.is_none());
            assert!(engine.cooldown_outbound.is_none());

            // a subsequent actual role cycle still opens the next parry.
            ball.target = "selected".into();
            ball.from = Some("local".into());
            ball.command_velocity = Some(edge_velocity);
            assert!(!engine.sync_origin_return(&ball, "local", edge_relative, Some(outgoing)));
            ball.target = "local".into();
            ball.from = Some("selected".into());
            ball.command_velocity = Some(scale(edge_velocity, -1.0));
            assert!(engine.sync_origin_return(&ball, "local", edge_relative, Some(incoming)));
            assert_eq!(engine.pass_generation, 112);

        }

    }

}

#[test]
fn recorded_predictive_press_keeps_its_acknowledgement_until_evidence_changes() {

    let now = Instant::now();
    let relative = Vec3 { x: 48.20468, y: -1.2767582, z: 6.8709836 };
    let observed = Vec3 { x: -765.1053, y: 18.161415, z: -108.01863 };
    for invalid in 0..8 {

        let mut engine = AutoParryEngine {
            tracked_ball: Some(1),
            pass_generation: 42,
            pass_phase: PassPhase::Committed,
            fired_generation: Some(42),
            predictive_generation: Some(42),
            input_ack_state: InputAckState::PendingPrimary,
            last_action_sequence: Some(267),
            last_action_at: Some(now),
            ..Default::default()
        };
        let mut ball = BallState {
            address: 1,
            name: String::new(),
            target: "selected".to_string(),
            from: Some("local".to_string()),
            position: Vec3 { x: -283.20166, y: 25.942352, z: -7.544391 },
            reported_velocity: Vec3::default(),
            reported_velocity_valid: true,
            command_velocity: Some(Vec3 { x: 34.492012, y: 4.4272027, z: 170.25865 }),
            radius: 1.5,
            snapshot_consistent: true,
        };
        let mut motion = external2_state::estimate(observed, 178.93723, -10.0, 0.016);
        motion.relative = relative;
        motion.observation_age_ms = 4.1211;
        let mut curve = CurveResult {
            valid: true,
            dot: 0.9999954,
            sample_age_ms: 4.1211,
            ..Default::default()
        };
        match invalid {

            1 => engine.predictive_generation = Some(41),
            2 => ball.address = 2,
            3 => ball.snapshot_consistent = false,
            4 => motion.observation_age_ms = 81.0,
            5 => curve.sample_age_ms = 81.0,
            6 => {

                motion.observed_ball_velocity = scale(observed, -1.0);
                motion.latest.closing = -178.93723;
                curve.dot = -0.9999954;

            }
            7 => curve.rejected = true,
            _ => {}

        }
        let next = now + Duration::from_millis(3);
        engine.hold_predictive_return(false, Some(motion), next);
        let predictive = engine.sync_predictive_return(
            &ball,
            "local",
            motion,
            curve,
            CollisionGeometry::sphere(8.0),
            Some(23.47997),
            0.120,
        );
        assert_eq!(predictive, invalid == 0, "invalid case {invalid}");
        engine.recover_unaccepted_pass(
            true,
            ball.snapshot_consistent,
            predictive,
            48.708645,
            178.93723,
            false,
            Some(0.057566757),
            next,
        );
        assert_eq!(engine.pass_generation, 42);
        assert_eq!(engine.fired_generation, Some(42));
        assert_eq!(
            engine.input_ack_state,
            if invalid == 0 { InputAckState::PendingPrimary } else { InputAckState::Cancelled },
        );
        let mut input = FakeInput::default();
        let result = engine.dispatch_ready(
            BallTelemetryDto::default(),
            &AutoParrySettings::default(),
            FeatureActivity { external2_mode: true, ..Default::default() },
            &mut input,
            next,
        );
        assert_eq!(result.decision, "duplicate_generation");
        assert_eq!(input.parries, 0);

    }

}

#[test]
fn coherent_return_uses_the_live_lead_before_the_delayed_target() {

    let relative = Vec3 { x: 0.3030243, y: -2.4266891, z: -73.17781 };
    let observed = Vec3 { x: 4.0736704, y: -49.296955, z: 982.98315 };
    let command = Vec3 { x: 4.215794, y: 58.570213, z: 1315.3278 };
    let now = Instant::now();
    for invalid in 0..15 {

        let mut engine = AutoParryEngine {
            tracked_ball: Some(1),
            pass_generation: 291,
            fired_generation: Some(291),
            pass_phase: PassPhase::OutboundProof,
            target_departed: true,
            departure_proven: true,
            outbound_motion_seen: true,
            outbound_peak_distance: Some(149.56155),
            input_ack_state: InputAckState::Cancelled,
            last_action_sequence: Some(42),
            last_input_receipt: Some(InputReceipt {
                sequence: 42,
                requested: 1,
                sent: 1,
                started_at_ms: 0,
                completed_at_ms: 0,
                completed_at: Some(now),
                dispatch_ms: 1.0,
                permit_us: 0,
                ownership_us: 0,
                send_us: 1_000,
                partial: false,
            }),
            ..Default::default()
        };
        let mut ball = BallState {
            address: 1,
            name: "ball".into(),
            target: "opponent".into(),
            from: Some("local".into()),
            position: relative,
            reported_velocity: observed,
            reported_velocity_valid: true,
            command_velocity: Some(command),
            radius: 1.5,
            snapshot_consistent: true,
        };
        let mut motion = external2_state::estimate(observed, length(observed), -12.0, 0.017);
        observe_opponent_contact(&mut engine, &ball);
        motion.relative = relative;
        motion.latest.closing = closing(relative, observed);
        motion.distinct_segments = 3;
        let mut curve = CurveResult { valid: true, dot: 0.99356204, ..Default::default() };
        match invalid {

            1 => engine.input_ack_state = InputAckState::Acknowledged,
            2 => engine.outbound_motion_seen = false,
            3 => engine.outbound_peak_distance = Some(70.0),
            4 => engine.last_action_sequence = Some(41),
            5 => ball.snapshot_consistent = false,
            6 => ball.from = Some("third_player".into()),
            7 => motion.observation_age_ms = 36.0,
            8 => curve.sample_age_ms = 36.0,
            9 => ball.command_velocity = Some(Vec3 { x: 1_315.0, y: 0.0, z: 0.0 }),
            10 => motion.distinct_segments = 1,
            11 => ball.command_velocity = Some(scale(command, -1.0)),
            12 => engine.opponent_reached = false,
            _ => {}

        }
        let armed = engine.sync_predictive_return(
            &ball,
            "local",
            motion,
            curve,
            CollisionGeometry::sphere(8.0),
            Some(113.97108),
            0.085640724,
        );
        assert_eq!(armed, invalid <= 1 || invalid == 11 || invalid >= 13, "captured return case {invalid}");
        assert_eq!(engine.pass_generation, if armed { 292 } else { 291 });
        if armed {

            assert!(engine.predictive_return);
            // the first valid return can arrive before its trajectory is dispatchable.
            assert!(!engine.hold_predictive_return(false, Some(motion), now));
            if invalid == 13 {
                motion.observation_age_ms = 81.0;
            } else if invalid == 14 {
                ball.target = "third_player".into();
            }
            let retained = engine.sync_predictive_return(
                &ball,
                "local",
                motion,
                curve,
                CollisionGeometry::sphere(8.0),
                Some(113.97108),
                0.085640724,
            );
            if invalid >= 13 {

                assert!(!retained);
                assert_eq!(engine.pending_return_generation, None);
                assert_eq!(engine.pass_generation, 292);
                continue;

            }
            assert!(retained);
            assert_eq!(engine.pass_generation, 292);
            assert_eq!(engine.pending_return_generation, Some(292));
            engine.fired_generation = Some(292);
            engine.predictive_generation = Some(292);
            engine.pass_phase = PassPhase::Committed;
            assert!(engine.hold_predictive_return(true, Some(motion), now));
            assert_eq!(engine.pass_generation, 292);
            let mut input = FakeInput::default();
            let duplicate = engine.dispatch_ready(
                BallTelemetryDto::default(),
                &AutoParrySettings::default(),
                FeatureActivity { external2_mode: true, ..Default::default() },
                &mut input,
                now,
            );
            assert_eq!(duplicate.decision, "duplicate_generation");
            assert_eq!(input.parries, 0);

        }

    }

}

#[test]
fn live_delayed_return_fires_on_the_first_observed_intersection() {

    let frames = [
        Frame {
            at_ms: 0,
            before_death_ms: -72,
            ball: Vec3 { x: -247.98598, y: 27.306488, z: -133.21658 },
            relative: Vec3 { x: 27.920639, y: 0.08737755, z: 8.76532 },
            reported: Vec3 { x: 379.5217, y: -138.4015, z: 116.07274 },
            command: Vec3 { x: 467.90485, y: -16.526196, z: 87.73661 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 12,
            before_death_ms: -60,
            ball: Vec3 { x: -241.63951, y: 25.439611, z: -131.0795 },
            relative: Vec3 { x: 34.267105, y: -1.779499, z: 10.902405 },
            reported: Vec3 { x: 365.38165, y: -155.31384, z: 120.5742 },
            command: Vec3 { x: 499.4436, y: -0.8714059, z: 156.23561 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 30,
            before_death_ms: -42,
            ball: Vec3 { x: -243.00653, y: 24.465014, z: -131.40834 },
            relative: Vec3 { x: 32.900085, y: -2.754097, z: 10.573563 },
            reported: Vec3 { x: 224.66628, y: -131.4804, z: 53.737892 },
            command: Vec3 { x: 499.4436, y: -0.8714059, z: 156.23561 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 42,
            before_death_ms: -30,
            ball: Vec3 { x: -252.01598, y: 25.178831, z: -134.35497 },
            relative: Vec3 { x: 23.89064, y: -2.0402794, z: 7.626938 },
            reported: Vec3 { x: -26.566116, y: -88.92827, z: -65.59125 },
            command: Vec3 { x: 386.25748, y: -12.65694, z: 137.18253 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 61,
            before_death_ms: -11,
            ball: Vec3 { x: -264.26398, y: 26.363771, z: -138.85132 },
            relative: Vec3 { x: 11.642639, y: -0.85533905, z: 3.1305847 },
            reported: Vec3 { x: -282.33392, y: -45.60797, z: -187.0746 },
            command: Vec3 { x: 386.25748, y: -12.65694, z: 137.18253 },
            local_target: false,
            from_local: true,
        },
    ];
    let dispatches = replay_frames_with_closest(
        &frames,
        true,
        InputAckState::Acknowledged,
        0.9707793,
        36.003662,
        Vec3 { x: 499.4436, y: -0.8714059, z: 156.23561 },
        Some(31.122719),
        true,
    );
    assert_eq!(dispatches, vec![(-30, false, true)]);

}

#[test]
fn unacknowledged_departure_does_not_replace_missing_motion_proof() {

    let dispatches = replay_frames(
        __acknowledged_departure_frames,
        false,
        InputAckState::Cancelled,
        8.410389,
        9.48604,
        Vec3 { x: 9.597455, y: -8.108467, z: 50.977154 },
    );
    assert!(
        dispatches
            .iter()
            .all(|(_, local_target, predictive)| *local_target || !*predictive),
        "an unacknowledged departure cannot trigger pretarget input: {dispatches:?}"
    );

}

#[test]
fn distant_target_cannot_trigger_a_pretarget_return() {

    let dispatches = replay_frames_with_closest(
        __frames,
        true,
        InputAckState::Cancelled,
        2.7051039,
        4.3197584,
        Vec3 { x: -54.177807, y: -0.20269646, z: -68.59103 },
        Some(43.07504),
        true,
    );
    assert!(
        dispatches
            .iter()
            .all(|(_, local_target, predictive)| *local_target || !*predictive),
        "a remote target cannot make a physical crossing consume our block: {dispatches:?}"
    );

}

#[test]
fn curved_near_pass_does_not_spend_parry_before_the_target_edge() {

    let dispatches = replay_frames(
        __curved_near_pass_frames,
        false,
        InputAckState::Acknowledged,
        31.079447,
        31.079447,
        Vec3 { x: 21.884506, y: -70.94112, z: -272.62674 },
    );
    assert!(
        dispatches.is_empty(),
        "a curved pass above another target cannot spend our parry: {dispatches:?}"
    );

}

#[test]
fn wide_self_loop_does_not_spend_parry_without_a_target_edge() {

    let frames = [
        Frame {
            at_ms: 0,
            before_death_ms: -1_070,
            ball: Vec3 { x: -315.26706, y: 27.17479, z: -112.803185 },
            relative: Vec3 { x: 11.742126, y: -0.04432106, z: 14.538033 },
            reported: Vec3 { x: 107.03593, y: 0.72218513, z: 175.72495 },
            command: Vec3 { x: -126.29815, y: -0.24425139, z: 228.88698 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 4,
            before_death_ms: -1_066,
            ball: Vec3 { x: -315.31924, y: 27.160109, z: -112.86637 },
            relative: Vec3 { x: 11.689941, y: -0.059001923, z: 14.474846 },
            reported: Vec3 { x: 91.105515, y: 0.9065649, z: 154.14023 },
            command: Vec3 { x: -125.346, y: 0.45972088, z: 246.06844 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 8,
            before_death_ms: -1_062,
            ball: Vec3 { x: -315.56458, y: 27.132313, z: -113.20662 },
            relative: Vec3 { x: 11.444611, y: -0.086797714, z: 14.134598 },
            reported: Vec3 { x: 60.64991, y: 1.2590603, z: 112.87477 },
            command: Vec3 { x: -125.346, y: 0.45972088, z: 246.06844 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 12,
            before_death_ms: -1_058,
            ball: Vec3 { x: -315.7974, y: 27.114342, z: -113.53597 },
            relative: Vec3 { x: 11.211792, y: -0.10476875, z: 13.805244 },
            reported: Vec3 { x: 40.65963, y: 1.4904294, z: 85.789154 },
            command: Vec3 { x: -125.346, y: 0.45972088, z: 246.06844 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 14,
            before_death_ms: -1_056,
            ball: Vec3 { x: -316.19696, y: 27.089617, z: -114.10294 },
            relative: Vec3 { x: 10.812225, y: -0.12949371, z: 13.238274 },
            reported: Vec3 { x: 12.6469345, y: 1.8146504, z: 47.833694 },
            command: Vec3 { x: -125.346, y: 0.45972088, z: 246.06844 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 19,
            before_death_ms: -1_051,
            ball: Vec3 { x: -316.9608, y: 27.052822, z: -115.18244 },
            relative: Vec3 { x: 10.048401, y: -0.16628838, z: 12.158775 },
            reported: Vec3 { x: -30.596443, y: 2.3151524, z: -10.758415 },
            command: Vec3 { x: -111.12791, y: -8.12474, z: 185.92412 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 22,
            before_death_ms: -1_048,
            ball: Vec3 { x: -317.25165, y: 27.04114, z: -115.59092 },
            relative: Vec3 { x: 9.757538, y: -0.17797089, z: 11.750298 },
            reported: Vec3 { x: -44.879818, y: 2.4804692, z: -30.111511 },
            command: Vec3 { x: -111.12791, y: -8.12474, z: 185.92412 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 31,
            before_death_ms: -1_039,
            ball: Vec3 { x: -318.38635, y: 27.004614, z: -117.166046 },
            relative: Vec3 { x: 8.622833, y: -0.21449661, z: 10.175171 },
            reported: Vec3 { x: -92.63699, y: 3.0332143, z: -94.819534 },
            command: Vec3 { x: -116.39976, y: -5.1114025, z: 205.2404 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 57,
            before_death_ms: -1_013,
            ball: Vec3 { x: -323.44238, y: 27.0038, z: -123.41141 },
            relative: Vec3 { x: 3.566803, y: -0.21531105, z: 3.9298096 },
            reported: Vec3 { x: -175.3658, y: 3.9024346, z: -199.86703 },
            command: Vec3 { x: -122.410736, y: -1.8646606, z: 226.6069 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 65,
            before_death_ms: -1_005,
            ball: Vec3 { x: -324.88632, y: 27.02177, z: -124.07557 },
            relative: Vec3 { x: 2.1228638, y: -0.19734001, z: 3.265648 },
            reported: Vec3 { x: -170.42523, y: 3.3957105, z: -157.3022 },
            command: Vec3 { x: -127.46876, y: 0.6107781, z: 243.02534 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 81,
            before_death_ms: -989,
            ball: Vec3 { x: -326.9637, y: 27.02607, z: -123.433815 },
            relative: Vec3 { x: 0.04547119, y: -0.19304085, z: 3.907402 },
            reported: Vec3 { x: -157.31781, y: 2.0513606, z: -44.37681 },
            command: Vec3 { x: -134.17328, y: -0.9174925, z: 194.48619 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 97,
            before_death_ms: -973,
            ball: Vec3 { x: -329.378, y: 27.006094, z: -120.60027 },
            relative: Vec3 { x: -2.368805, y: -0.21301651, z: 6.740944 },
            reported: Vec3 { x: -138.61784, y: 0.13341439, z: 116.73066 },
            command: Vec3 { x: -134.17328, y: -0.9174925, z: 194.48619 },
            local_target: false,
            from_local: true,
        },
        Frame {
            at_ms: 106,
            before_death_ms: -964,
            ball: Vec3 { x: -330.15768, y: 26.996765, z: -119.35216 },
            relative: Vec3 { x: -3.1484985, y: -0.22234535, z: 7.9890594 },
            reported: Vec3 { x: -133.5337, y: -0.38803577, z: 160.53247 },
            command: Vec3 { x: -132.86707, y: -0.17761496, z: 210.9343 },
            local_target: false,
            from_local: true,
        },
    ];
    let dispatches = replay_frames_with_closest(
        &frames,
        true,
        InputAckState::Acknowledged,
        0.62290907,
        18.687801,
        Vec3 { x: 147.07262, y: 0.2587975, z: 229.9722 },
        Some(22.952951),
        false,
    );
    assert!(
        dispatches.is_empty(),
        "a wide non-target loop cannot consume the next block: {dispatches:?}"
    );

}
