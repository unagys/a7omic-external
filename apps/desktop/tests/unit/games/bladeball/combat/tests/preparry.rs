use super::super::preparry::*;
use super::*;
use crate::services::players::{PlayerKey, PlayerSnapshot};
use crate::shared::math::Vec3;

fn vector(x: f32) -> Vec3 {

    Vec3 { x, y: 0.0, z: 0.0 }

}

fn fixture(x: f32, now_ms: u64) -> (BallTelemetryDto, PlayerRosterSnapshot) {

    let ball = BallTelemetryDto {
        ball_id: Some("0000000000000010".into()),
        local_player: Some("local".into()),
        target: Some("opponent".into()),
        from: Some("third".into()),
        real_ball: true,
        local_alive: true,
        snapshot_consistent: true,
        block_cooldown_known: true,
        position: Some(vector(x)),
        relative_position: Some(vector(x)),
        observed_ball_velocity: Some(vector(-500.0)),
        player_velocity: Some(vector(0.0)),
        reported_velocity_valid: true,
        reported_velocity_trusted: true,
        ball_radius: Some(1.0),
        observation_age_ms: Some(0.0),
        replication_interval_ms: Some(10.0),
        required_lead_ms: Some(70.0),
        derived_speed: Some(500.0),
        pass_generation: 1,
        ..Default::default()
    };
    let roster = PlayerRosterSnapshot {
        sequence: now_ms,
        updated_at_ms: now_ms,
        sample_time: None,
        players: Arc::from([PlayerSnapshot {
            key: PlayerKey { player_address: 2, generation: 1 },
            character_address: 22,
            name: "opponent".into(),
            health: 100.0,
            position: Some(vector(4.0)),
            root_velocity: Some(vector(0.0)),
            updated_at_ms: now_ms,
            ..Default::default()
        }]),
    };
    (ball, roster)

}

fn ready(now: Instant) -> (Preparry, BallTelemetryDto) {

    let mut preparry = Preparry::default();
    let (first, roster) = fixture(12.0, 1000);
    assert!(!preparry.observe(&first, &roster, Some(11), 70.0, 1000, now));
    let (second, roster) = fixture(7.0, 1010);
    assert!(
        preparry.observe(
            &second,
            &roster,
            Some(11),
            70.0,
            1010,
            now + Duration::from_millis(10)
        ),
        "{}",
        preparry.reason
    );
    (preparry, second)

}

#[test]
fn preparry_predicts_from_two_distinct_samples_without_local_origin_or_cursor() {

    let (preparry, ball) = ready(Instant::now());
    let context = preparry.pending.unwrap();
    assert_eq!(context.target, "opponent");
    assert_eq!(context.contact_ms, 0.0);
    assert!((context.return_ms - 2.0).abs() < 0.01);
    assert!(!ball.local_target);
    assert!(!ball.predictive_return);

}

#[test]
fn ready_preparry_dispatches_before_a_due_spam_slot() {

    let now = Instant::now();
    for external2 in [false, true] {

        let (preparry, ball) = ready(now);
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine { preparry, ..Default::default() };
        engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
        engine.auto_spam.rate = 100;
        engine.auto_spam.last_tick = Some(now);
        let mut settings = AppSettings::default();
        settings.auto_spam.rps = 100;
        let owner = choose_owner(false, true, false, false, false, false, engine.preparry.pending.is_some());
        let sent = engine.dispatch_owner(
            ball,
            owner,
            None,
            false,
            external2,
            source_parry_window,
            &settings,
            FeatureActivity {
                input_allowed: true,
                auto_parry: true,
                external2_mode: external2,
                ..Default::default()
            },
            Some(4.0),
            now + Duration::from_millis(10),
        );
        assert_eq!(owner, CombatOwner::AutoParry);
        assert_eq!(sent.decision, "preparry_submitted");
        assert!(engine.preparry.blocks());
        let calls = calls.lock().unwrap();
        assert_eq!(calls.single + calls.external2_single, 1);
        assert!(calls.spam.is_empty());
        assert!(calls.external2_spam.is_empty());

    }

}

#[test]
fn preparry_rejects_a_slow_command_even_when_the_position_estimate_is_fast() {

    let now = Instant::now();
    let (mut preparry, mut ball) = ready(now);
    ball.command_speed = Some(50.0);
    ball.command_velocity = Some(vector(-50.0));
    assert_eq!(preparry_guard(&ball), Some("below_minimum_speed"));
    let (_, roster) = fixture(12.0, 1010);
    assert!(!preparry.observe(
        &ball,
        &roster,
        Some(11),
        70.0,
        1010,
        now + Duration::from_millis(10)
    ));
    assert!(preparry.pending.is_none());

}

#[test]
fn preparry_waits_for_physical_departure_after_a_local_parry() {

    let now = Instant::now();
    let (mut preparry, mut ball) = ready(now);
    ball.from = ball.local_player.clone();
    ball.pass_phase = "outbound_proof".into();
    ball.input_ack_reason = "local_departure_with_outbound_command".into();
    assert_eq!(preparry_guard(&ball), Some("waiting_for_departure"));
    let (_, roster) = fixture(12.0, 1010);
    assert!(!preparry.observe(&ball, &roster, Some(11), 70.0, 1010, now));
    assert!(preparry.pending.is_none());

    ball.outbound_motion_seen = true;
    assert!(preparry_guard(&ball).is_none());
    ball.from = Some("third".into());
    ball.outbound_motion_seen = false;
    assert!(preparry_guard(&ball).is_none());

}

#[test]
fn preparry_rearms_after_a_physical_local_departure_with_clamped_timing_speed() {

    let now = Instant::now();
    let (preparry, ball) = ready(now);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine { preparry, ..Default::default() };
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls }), now);
    let mut ball = engine.dispatch_preparry(ball, &AppSettings::default(), false, now + Duration::from_millis(10));
    ball.local_target = true;
    ball.target = ball.local_player.clone();
    ball.from = Some("opponent".into());
    ball.position = Some(vector(2.0));
    ball.relative_position = ball.position;
    ball.closing_speed = Some(500.0);
    let rally = engine.observe_rally(&ball, now);
    engine.preparry.observe_lifecycle(&ball, Some(11), &rally);
    assert!(engine.preparry.blocks());

    ball.local_target = false;
    ball.target = Some("opponent".into());
    ball.from = ball.local_player.clone();
    ball.closing_speed = Some(0.0);
    let rally = engine.observe_rally(&ball, now);
    engine.preparry.observe_lifecycle(&ball, Some(11), &rally);
    assert!(engine.preparry.blocks(), "a label flip is not a new physical exchange");

    ball.position = Some(vector(12.0));
    ball.relative_position = ball.position;
    ball.observed_ball_velocity = Some(vector(500.0));
    let rally = engine.observe_rally(&ball, now);
    engine.preparry.observe_lifecycle(&ball, Some(11), &rally);
    assert!(!engine.preparry.blocks(), "outward motion releases only the completed exchange");

}

#[test]
fn preparry_rejects_duplicate_stale_missed_and_untrusted_motion() {

    let now = Instant::now();
    for case in 0..13 {

        let mut preparry = Preparry::default();
        let (first, roster) = fixture(12.0, 1000);
        preparry.observe(&first, &roster, Some(11), 70.0, 1000, now);
        let (mut ball, mut roster) = fixture(7.0, 1010);
        match case {

            0 => ball.position = first.position,
            1 => ball.observation_age_ms = Some(51.0),
            2 => ball.reported_velocity_trusted = false,
            3 => ball.observed_ball_velocity = Some(vector(-100.0)),
            4 => Arc::make_mut(&mut roster.players)[0].position = Some(vector(9.0)),
            5 => ball.observed_ball_velocity = Some(vector(500.0)),
            6 => ball.position = Some(vector(-100.0)),
            7 => ball.curve_detected = true,
            8 => ball.freeze_active = true,
            9 => ball.local_target = true,
            10 => Arc::make_mut(&mut roster.players)[0].name = "unrelated".into(),
            11 => Arc::make_mut(&mut roster.players)[0].root_velocity = Some(vector(500.0)),
            12 => ball.dribble_active = true,
            _ => unreachable!(),

        }
        assert!(
            !preparry.observe(
                &ball,
                &roster,
                Some(11),
                70.0,
                1010,
                now + Duration::from_millis(10)
            ),
            "case {case}"
        );
        assert!(preparry.pending.is_none());

    }

}

#[test]
fn preparry_waits_when_a_return_can_be_observed_or_deadline_is_not_open() {

    let now = Instant::now();
    for (cadence, lead, reason) in [(1.0, 70.0, "wait_for_return"), (10.0, 1.0, "before_preparry_window")] {

        let mut preparry = Preparry::default();
        let (first, roster) = fixture(12.0, 1000);
        preparry.observe(&first, &roster, Some(11), lead, 1000, now);
        let (mut ball, roster) = fixture(7.0, 1010);
        ball.replication_interval_ms = Some(cadence);
        assert!(!preparry.observe(
            &ball,
            &roster,
            Some(11),
            lead,
            1010,
            now + Duration::from_millis(10)
        ));
        assert_eq!(preparry.reason, reason);

    }

}

#[test]
fn preparry_accepts_contact_with_a_target_touching_the_local_character() {

    for target_x in [0.0, 2.0, 3.0] {

        let now = Instant::now();
        let mut preparry = Preparry::default();
        let (first, mut roster) = fixture(target_x + 8.0, 1000);
        Arc::make_mut(&mut roster.players)[0].position = Some(vector(target_x));
        assert!(!preparry.observe(&first, &roster, Some(11), 70.0, 1000, now));
        let (second, mut roster) = fixture(target_x + 3.0, 1010);
        Arc::make_mut(&mut roster.players)[0].position = Some(vector(target_x));
        assert!(
            preparry.observe(
                &second,
                &roster,
                Some(11),
                70.0,
                1010,
                now + Duration::from_millis(10),
            ),
            "target {target_x}: {}",
            preparry.reason
        );
        let context = preparry.pending.unwrap();
        assert_eq!(context.contact_ms, 0.0);
        assert_eq!(context.return_ms, 0.0);
        assert!(context.deadline > context.sampled_at + Duration::from_millis(1));

    }

}

#[test]
fn preparry_waits_for_actual_ball_contact_even_inside_the_latency_window() {

    for age in [0.0, 2.0] {

        let now = Instant::now();
        let mut preparry = Preparry::default();
        let (mut first, roster) = fixture(12.5, 1000);
        first.observation_age_ms = Some(age);
        preparry.observe(&first, &roster, Some(11), 70.0, 1000, now);
        let (mut second, roster) = fixture(7.5, 1010);
        second.observation_age_ms = Some(age);
        assert!(!preparry.observe(
            &second,
            &roster,
            Some(11),
            70.0,
            1010,
            now + Duration::from_millis(10),
        ));
        assert_eq!(preparry.reason, "waiting_for_contact");

    }

}

#[test]
fn preparry_rejects_fast_contact_when_the_target_is_not_touching_local() {

    let now = Instant::now();
    let mut preparry = Preparry::default();
    let (first, mut roster) = fixture(14.0, 1000);
    Arc::make_mut(&mut roster.players)[0].position = Some(vector(6.0));
    preparry.observe(&first, &roster, Some(11), 70.0, 1000, now);
    let (second, mut roster) = fixture(9.0, 1010);
    Arc::make_mut(&mut roster.players)[0].position = Some(vector(6.0));
    assert!(!preparry.observe(
        &second,
        &roster,
        Some(11),
        70.0,
        1010,
        now + Duration::from_millis(10),
    ));
    assert_eq!(preparry.reason, "target_too_far");

}

#[test]
fn preparry_revalidation_requires_contact_speed_and_nearby_target_together() {

    let (preparry, ball) = ready(Instant::now());
    let context = preparry.pending.unwrap();
    let position = ball.position.unwrap();
    let opponent = context.opponent_position;
    assert!(contact_matches(
        &context,
        position,
        vector(-500.0),
        vector(0.0),
        opponent
    ));
    for (position, velocity, local, target) in [
        (vector(7.1), vector(-500.0), vector(0.0), opponent),
        (position, vector(-100.0), vector(0.0), opponent),
        (position, vector(500.0), vector(0.0), opponent),
        (position, vector(-500.0), vector(-1.0), opponent),
        (position, vector(-500.0), vector(0.0), vector(f32::NAN)),
    ] {
        assert!(!contact_matches(
            &context, position, velocity, local, target
        ));
    }
    assert!(contact_matches(
        &context,
        opponent,
        vector(-500.0),
        opponent,
        opponent
    ));

}

#[test]
fn preparry_holds_a_command_curve_before_the_physical_direction_updates() {

    let now = Instant::now();
    let mut preparry = Preparry::default();
    let (first, roster) = fixture(12.0, 1000);
    preparry.observe(&first, &roster, Some(11), 70.0, 1000, now);
    let (mut second, roster) = fixture(7.0, 1010);
    second.command_velocity = Some(Vec3 { x: 0.0, y: 0.0, z: 500.0 });
    assert!(!preparry.observe(
        &second,
        &roster,
        Some(11),
        70.0,
        1010,
        now + Duration::from_millis(10),
    ));
    assert_eq!(preparry.reason, "uncertain_command");

}

#[test]
fn preparry_estimates_return_speed_from_physical_position_changes() {

    let now = Instant::now();
    let mut preparry = Preparry::default();
    for (step, x) in [(0, 12.0), (10, 7.0)] {

        let (mut ball, roster) = fixture(x, 1000 + step);
        ball.observed_ball_velocity = Some(vector(-600.0));
        preparry.observe(&ball, &roster, Some(11), 70.0, 1000 + step, now + Duration::from_millis(step));

    }
    let context = preparry.pending.unwrap();
    assert_eq!(context.velocity, vector(-500.0));
    assert!((context.return_ms - 2.0).abs() < 0.01);

}

#[test]
fn preparry_uses_the_target_body_shape_and_rejects_aged_contact() {

    for age in [0.0, 11.0] {

        let now = Instant::now();
        let mut preparry = Preparry::default();
        for (step, x) in [(0, 7.0), (10, 2.0)] {

            let (mut ball, mut roster) = fixture(x, 1000 + step);
            ball.observation_age_ms = Some(age);
            let target = &mut Arc::make_mut(&mut roster.players)[0];
            target.position = Some(vector(2.0));
            target.part_rotations.insert(
                "HumanoidRootPart".into(),
                crate::shared::math::Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
            );
            target.part_sizes.insert("HumanoidRootPart".into(), Vec3 { x: 2.0, y: 2.0, z: 1.0 });
            let ready =
                preparry.observe(&ball, &roster, Some(11), 70.0, 1000 + step, now + Duration::from_millis(step));
            if step == 10 {

                assert_eq!(ready, age == 0.0, "{}", preparry.reason);
                if ready {

                    let context = preparry.pending.as_ref().unwrap();
                    assert!(contact_matches(
                        &context,
                        vector(2.0),
                        vector(-500.0),
                        vector(0.0),
                        vector(2.0)
                    ));
                    assert!(!contact_matches(
                        &context,
                        Vec3 {
                            x: 2.0,
                            y: 0.0,
                            z: 1.6
                        },
                        vector(-500.0),
                        vector(0.0),
                        vector(2.0)
                    ));

                }

            }

        }

    }

}

#[test]
fn preparry_dispatches_once_in_both_modes_and_binds_the_late_local_target() {

    let now = Instant::now();
    for external2 in [false, true] {
        for parry_type in [ParryType::Keyboard, ParryType::Mouse] {

            let (preparry, ball) = ready(now);
            let calls = Arc::new(Mutex::new(FakeCalls::default()));
            let mut engine = CombatEngine { preparry, ..Default::default() };
            engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
            let mut settings = AppSettings::default();
            settings.auto_parry.parry_type = parry_type;
            let mut sent = engine.dispatch_preparry(ball, &settings, external2, now + Duration::from_millis(10));
            assert_eq!(sent.decision, "preparry_submitted");
            assert_eq!(sent.target.as_deref(), Some("opponent"));
            assert!(!sent.local_target);
            engine.clear_input();
            assert!(engine.preparry.blocks());
            sent.local_target = true;
            sent.target = sent.local_player.clone();
            sent.from = Some("opponent".into());
            sent.pass_phase = "tracking".into();
            sent.closing_speed = Some(500.0);
            let rally = engine.observe_rally(&sent, now);
            engine.preparry.bind_return(&mut engine.action_ledger, &rally);
            assert!(
                engine
                    .action_ledger
                    .reserve_primary(&rally, CombatOwner::Triggerbot)
                    .is_err()
            );
            for owner in [CombatOwner::AutoParry, CombatOwner::Triggerbot, CombatOwner::KillPreParry] {

                let result = engine.dispatch_owner(
                    sent.clone(),
                    owner,
                    None,
                    false,
                    external2,
                    Duration::from_millis(500),
                    &settings,
                    FeatureActivity::default(),
                    Some(6.0),
                    now,
                );
                assert_eq!(result.decision, "preparry_already_submitted");

            }
            if external2 {

                engine.state.cursor_target_distance = Some(6.0);
                sent.distance = Some(7.0);
                sent.block_cooldown_known = true;
                sent.block_cooldown_active = true;
                let result = engine.dispatch_owner(
                    sent.clone(),
                    CombatOwner::AutoSpam,
                    None,
                    false,
                    true,
                    Duration::from_millis(500),
                    &settings,
                    FeatureActivity { input_allowed: true, ..Default::default() },
                    Some(6.0),
                    now + Duration::from_millis(20),
                );
                assert_eq!(result.decision, "cps_spam");

            }
            let calls = calls.lock().unwrap();
            assert_eq!(calls.single + calls.external2_single, 1);
            assert!(calls.spam.is_empty());
            assert_eq!(calls.external2_spam.is_empty(), !external2);

        }
    }

}

#[test]
fn preparry_busy_is_uncommitted_but_opaque_failure_is_consumed() {

    let now = Instant::now();
    for (busy, failed) in [(true, false), (false, true)] {

        let (preparry, ball) = ready(now);
        let calls = Arc::new(Mutex::new(FakeCalls {
            single_sent: busy.then_some(0),
            fail: failed,
            ..Default::default()
        }));
        let mut engine = CombatEngine { preparry, ..Default::default() };
        engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls }), now);
        let result = engine.dispatch_preparry(ball, &AppSettings::default(), false, now + Duration::from_millis(10));
        assert_eq!(engine.preparry.blocks(), failed);
        assert_eq!(
            result.decision,
            if busy {
                "preparry_input_busy"
            } else {
                "preparry_submission_unknown"
            }
        );

    }

}

#[test]
fn humanizer_does_not_change_the_actual_urgent_preparry_deadline() {

    let mut engine = AutoParryEngine::default();
    let (ball, _) = fixture(12.0, 1000);
    for external2_mode in [false, true] {
        for accuracy in [0.0, 0.98, 1.5] {

            let settings = crate::settings::AutoParrySettings { accuracy, ..Default::default() };
            let activity = FeatureActivity { humanizer: true, external2_mode, ..Default::default() };
            engine.humanizer_distance = 0.0;
            let base = engine.preparry_lead(&ball, &settings, activity);
            engine.humanizer_distance = 20.0;
            assert_eq!(engine.preparry_lead(&ball, &settings, activity), base);

        }
    }

}

#[test]
fn preparry_label_flicker_and_policy_changes_do_not_rearm_but_a_real_third_player_departure_does() {

    let now = Instant::now();
    let (preparry, ball) = ready(now);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine { preparry, ..Default::default() };
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls }), now);
    let mut ball = engine.dispatch_preparry(ball, &AppSettings::default(), false, now + Duration::from_millis(10));
    assert!(engine.preparry.blocks());
    engine.preparry.cancel("disabled");
    ball.target = Some("third".into());
    ball.from = Some("opponent".into());
    let rally = engine.observe_rally(&ball, now);
    engine.preparry.observe_lifecycle(&ball, Some(11), &rally);
    assert!(
        engine.preparry.blocks(),
        "labels alone cannot release the committed attempt"
    );
    ball.position = Some(vector(-2.0));
    let rally = engine.observe_rally(&ball, now);
    engine.preparry.observe_lifecycle(&ball, Some(11), &rally);
    assert!(
        !engine.preparry.blocks(),
        "a confirmed departure to a third player ends this encounter"
    );

}

#[test]
fn preparry_preserves_submission_on_missing_reads_and_resets_on_character_replacement() {

    let now = Instant::now();
    let (preparry, ball) = ready(now);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine { preparry, ..Default::default() };
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls }), now);
    let ball = engine.dispatch_preparry(ball, &AppSettings::default(), false, now + Duration::from_millis(10));
    let rally = engine.observe_rally(&ball, now);
    let missing = BallTelemetryDto::default();
    let missing_rally = engine.observe_rally(&missing, now);
    engine.preparry.observe_lifecycle(&missing, None, &missing_rally);
    assert!(engine.preparry.blocks());
    let recovered_rally = engine.observe_rally(&ball, now);
    engine.preparry.observe_lifecycle(&ball, Some(11), &recovered_rally);
    assert!(
        engine.preparry.blocks(),
        "missing reads must preserve the committed encounter"
    );
    engine.preparry.observe_lifecycle(&ball, Some(12), &rally);
    assert!(!engine.preparry.blocks());

}

#[test]
fn preparry_final_send_rejects_changed_target_and_expired_context() {

    let now = Instant::now();
    for case in 0..6 {

        let (preparry, mut ball) = ready(now);
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine { preparry, ..Default::default() };
        engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
        let mut send_at = now + Duration::from_millis(10);
        match case {

            0 => ball.target = Some("third".into()),
            1 => send_at += Duration::from_millis(50),
            2 => ball.ball_id = Some("replacement".into()),
            3 => {

                ball.local_target = true;
                ball.target = ball.local_player.clone();

            }
            4 => ball.block_input_active = Some(true),
            5 => ball.from = ball.local_player.clone(),
            _ => unreachable!(),

        }
        engine.dispatch_preparry(ball, &AppSettings::default(), false, send_at);
        assert_eq!(calls.lock().unwrap().single, 0, "case {case}");
        assert!(!engine.preparry.blocks());

    }

}

#[test]
fn preparry_dispatches_with_active_or_unknown_block_cooldown() {

    for known in [true, false] {

        let now = Instant::now();
        let (preparry, mut ball) = ready(now);
        ball.block_cooldown_known = known;
        ball.block_cooldown_active = true;
        assert!(preparry_guard(&ball).is_none());
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine { preparry, ..Default::default() };
        engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
        let sent = engine.dispatch_preparry(ball, &AppSettings::default(), false, now + Duration::from_millis(10));
        assert_eq!(calls.lock().unwrap().single, 1);
        assert_eq!(sent.decision, "preparry_submitted");

    }

}

#[test]
fn preparry_missing_cache_does_not_scan_the_process() {

    struct NoReads;
    impl ProcessIo for NoReads {
        fn read_bytes(&self, _: usize, _: &mut [u8]) -> Result<(), crate::process::ProcessError> {

            panic!("preparry must not discover missing process objects");

        }
    }
    let mut engine = AutoParryEngine::default();
    assert!(
        engine
            .preparry_snapshot(&NoReads, 1, 2, 3, Instant::now())
            .unwrap()
            .is_none()
    );

}
