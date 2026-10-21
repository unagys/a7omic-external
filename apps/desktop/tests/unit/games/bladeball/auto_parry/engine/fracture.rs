use super::*;

fn sample(now: Instant, count: u8) -> FractureSample {

    FractureSample { model: 1, player: 2, label: 3, count, observed: now }

}

fn player() -> PlayerState {

    PlayerState {
        name: "local".into(),
        model: 1,
        alive: true,
        position: Some(Vec3::default()),
        collider_size: None,
        collider_rotation: None,
        fallback_radius: 1.0,
    }

}

fn ball(address: usize, x: f32, target: &str, speed: f32) -> BallState {

    BallState {
        address,
        name: "ball".into(),
        target: target.into(),
        from: None,
        position: Vec3 { x, y: 0.0, z: 0.0 },
        reported_velocity: Vec3 { x: speed, y: 0.0, z: 0.0 },
        reported_velocity_valid: true,
        command_velocity: None,
        radius: 4.0,
        snapshot_consistent: true,
    }

}

fn held(guard: &FractureGuard, now: Instant) -> bool {

    let mut reducer = DribbleReducer::default();
    let mut assessment = reducer.update(
        DribbleObservation {
            scope: DribbleScope { local_model: 1, ball_address: 10, ball_generation: 1 },
            observed_at: now,
            ball_position: Vec3::default(),
            measured_velocity: None,
            local_position: Vec3::default(),
            target: Some("local"),
            local_target: true,
            snapshot_consistent: true,
            partial_read: false,
            discontinuity: false,
            input_allowed: true,
            ability_key_down: false,
            ability_state_known: true,
            ability_ready: false,
            ability_active: true,
            ability_name: Some("Fracture"),
        },
        DribbleConfig {
            support_mode: DribbleSupportMode::HeuristicOnly,
            ..Default::default()
        },
    );
    assert!(!assessment.hold_parry, "the primary cooldown cannot identify a secondary use");
    guard.apply(&mut assessment);
    assessment.hold_parry

}

#[test]
fn secondary_charge_holds_all_balls_until_physical_deflection() {

    let start = Instant::now();
    let mut guard = FractureGuard::default();
    let player = player();
    guard.observe(1, Some(sample(start, 2)), start);
    guard.motion(&player, &ball(10, 30.0, "local", -40.0), 1, start);
    assert!(!held(&guard, start));

    let used = start + Duration::from_millis(20);
    guard.observe(1, Some(sample(used, 1)), used);
    guard.motion(&player, &ball(10, 29.2, "local", -40.0), 1, used);
    guard.motion(&player, &ball(11, 28.0, "local", -40.0), 2, used);
    assert!(held(&guard, used), "charge use during the main cooldown must own input for both balls");

    let charging = used + Duration::from_millis(20);
    guard.observe(1, Some(sample(charging, 1)), charging);
    guard.motion(&player, &ball(10, 28.4, "local", -40.0), 1, charging);
    guard.motion(&player, &ball(11, 27.2, "local", -40.0), 2, charging);
    assert!(held(&guard, charging));

    let deflected = charging + Duration::from_millis(20);
    guard.observe(1, Some(sample(deflected, 1)), deflected);
    guard.motion(&player, &ball(10, 29.2, "opponent", 44.0), 1, deflected);
    guard.motion(&player, &ball(11, 26.4, "local", -40.0), 2, deflected);
    assert!(!held(&guard, deflected), "the other incoming ball needs normal parry after charge releases");

}

#[test]
fn charge_refund_or_first_sample_does_not_claim_input() {

    let now = Instant::now();
    let mut guard = FractureGuard::default();
    for (index, count) in [0, 1, 1, 2].into_iter().enumerate() {

        let at = now + Duration::from_millis(index as u64 * 10);
        guard.observe(1, Some(sample(at, count)), at);
        assert!(!held(&guard, at));

    }

}

#[test]
fn worker_publication_after_frame_start_still_holds_charge() {

    let frame = Instant::now();
    let player = player();
    let scope = FractureScope { player: 2, gui: 3, hotbar: 4 };
    let activity = FeatureActivity { input_allowed: true, ..Default::default() };
    let mut engine = AutoParryEngine::default();
    engine.cooldown.ability_name = Some("Fracture".into());
    engine.cache.parry_reader = Some(ParryReader::with_fracture(sample(frame, 2), scope));
    engine.update_fracture(2, &player, &[], activity, frame);
    assert_eq!(engine.fracture.count(), Some(2));

    let published = Instant::now();
    assert!(published > frame);
    engine.cache.parry_reader = Some(ParryReader::with_fracture(sample(published, 1), scope));
    engine.update_fracture(2, &player, &[], activity, frame);
    assert_eq!(engine.fracture.count(), Some(1), "a result published during the current frame is fresh");
    assert!(held(&engine.fracture, published), "the secondary charge must keep input ownership");

}

#[test]
fn missing_stale_or_replaced_counter_cannot_manufacture_a_use() {

    let start = Instant::now();
    for case in 0..5 {

        let mut guard = FractureGuard::default();
        guard.observe(1, Some(sample(start, 2)), start);
        let at = start + Duration::from_millis(20);
        let mut next = sample(at, 1);
        match case {

            0 => guard.observe(1, None, start + Duration::from_millis(10)),
            1 => next.label = 4,
            2 => next.observed = start - Duration::from_millis(1),
            3 => next.observed = start + Duration::from_millis(100),
            _ => next.model = 9,

        }
        guard.observe(1, Some(next), at);
        assert!(!held(&guard, at), "invalid counter transition: {case}");

    }
    let mut guard = FractureGuard::default();
    guard.observe(1, Some(sample(start, 2)), start);
    let late = start + Duration::from_millis(100);
    guard.observe(1, Some(sample(late, 1)), late);
    assert!(!held(&guard, late));

}

#[test]
fn metadata_handoff_or_reused_ball_cannot_release_charge() {

    let start = Instant::now();
    for case in 0..4 {

        let mut guard = FractureGuard::default();
        guard.observe(1, Some(sample(start, 2)), start);
        guard.motion(&player(), &ball(10, 30.0, "local", -40.0), 1, start);
        let used = start + Duration::from_millis(10);
        guard.observe(1, Some(sample(used, 1)), used);
        let mut outbound = ball(10, 31.0, "opponent", 44.0);
        let generation = if case == 0 { 2 } else { 1 };
        match case {

            1 => outbound.position.x = 29.5,
            2 => outbound.reported_velocity_valid = false,
            3 => outbound.snapshot_consistent = false,
            _ => {}

        }
        guard.motion(&player(), &outbound, generation, used);
        assert!(held(&guard, used), "unconfirmed deflection: {case}");

    }

}

#[test]
fn unchanged_count_does_not_renew_a_charge_and_respawn_clears_it() {

    let start = Instant::now();
    for respawn in [false, true] {

        let mut guard = FractureGuard::default();
        guard.observe(1, Some(sample(start, 2)), start);
        let used = start + Duration::from_millis(10);
        guard.observe(1, Some(sample(used, 1)), used);
        assert!(held(&guard, used));
        let at = if respawn {
            used + Duration::from_millis(10)
        } else {
            used + Duration::from_secs(4)
        };
        let model = if respawn { 9 } else { 1 };
        guard.observe(model, Some(FractureSample { model, ..sample(at, 1) }), at);
        assert!(!held(&guard, at));

    }

}
