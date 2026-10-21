use super::*;
use crate::games::bladeball::auto_parry::tests::FakeProcess;
use crate::games::bladeball::auto_parry::tests::generation::return_fixture;
use crate::games::bladeball::auto_parry::{InputAckState, PassPhase};
use crate::offsets;
use crate::shared::math::Vec3;
use std::sync::atomic::{AtomicBool, Ordering};

fn install_target_attribute(process: &FakeProcess) {

    process.set(0x7000 + 0x38, 0xd000_usize);
    process.set(0xd000, 0xd100_usize);
    process.set(0xd008, 0xd110_usize);
    process.set(0xd100, 0xd200_usize);
    process.set(0xd200, 0xa000_usize);
    process.set(0xd208, 0xa058_usize);
    process.set(0xa000, 0xe000_usize);
    process.set(0xe008, *b"target");
    process.set(0xe008 + offsets::misc::string_length(), 6_u64);

}

#[test]
fn fury_waiting_slot_reads_once_and_due_slot_revalidates_terminal_counter() {

    use std::sync::atomic::AtomicUsize;

    struct CounterProcess {
        inner: FakeProcess,
        reads: AtomicUsize,
        finish_on_second_read: AtomicBool,
    }

    impl crate::process::ProcessIo for CounterProcess {
        fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), crate::process::ProcessError> {

            if address == 0xf000 + offsets::gui_object::visible()
                && self.reads.fetch_add(1, Ordering::Relaxed) > 0
                && self.finish_on_second_read.load(Ordering::Relaxed)
            {
                self.inner.set(0xf000 + offsets::gui_object::text(), *b"35");
            }
            crate::process::ProcessIo::read_bytes(&self.inner, address, buffer)

        }
    }

    let now = Instant::now();
    let (process, mut auto_parry) = return_fixture(now, 5.0, 1, 1.0);
    install_target_attribute(&process);
    auto_parry.cooldown.local_player = 0x2000;
    auto_parry.cooldown.gradient = Some(0x11000);
    auto_parry.cooldown.resolved_at = Some(now);
    auto_parry.cooldown.ability_name = Some("Slashes of Fury".to_string());
    auto_parry.cache.slashes_fury_scope = (0x7000, 0x3000, 0x2000);
    auto_parry.cache.slashes_fury_label = Some(0xf000);
    auto_parry.cache.slashes_fury_label_root = Some(0x7000);
    auto_parry.cache.slashes_fury_label_parents = vec![(0xf000, 0x7000), (0x7000, 0x6000)];
    process.set(0xf000 + offsets::instance::parent(), 0x7000_usize);
    process.set(0x7000 + offsets::instance::parent(), 0x6000_usize);
    process.set(0xf000 + offsets::gui_object::visible(), 1_u8);
    process.set(0xf000 + offsets::gui_object::text(), *b"10");
    process.set(0xf000 + offsets::gui_object::text() + offsets::misc::string_length(), 2_u64);
    process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3::default());
    let process = CounterProcess {
        inner: process,
        reads: AtomicUsize::new(0),
        finish_on_second_read: AtomicBool::new(false),
    };
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        auto_parry,
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_spam.slashes_fury = true;
    settings.auto_spam.slashes_fury_rps = 60;
    settings.auto_parry.preparry_enabled = false;
    settings.auto_parry.kill_pre_parry = false;
    let mut rows = Vec::new();
    for millis in [0, 1, 20] {

        process.reads.store(0, Ordering::Relaxed);
        process.finish_on_second_read.store(millis == 20, Ordering::Relaxed);
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(60.0),
                &settings,
                CombatActivity { auto_parry: true, ..Default::default() },
                CombatGuards::default(),
                &PlayerRosterSnapshot::default(),
                Some(20.0),
                true,
                2.0,
                now + Duration::from_millis(millis),
            )
            .unwrap();
        rows.push((result.ball, process.reads.load(Ordering::Relaxed)));

    }
    assert_eq!(rows[0].0.decision, "slashes_fury_spam");
    assert_eq!(rows[0].1, 2, "the initial burst must revalidate");
    assert_eq!(rows[1].0.decision, "slashes_fury_waiting_for_slot");
    assert_eq!(
        rows[1].1, 1,
        "a future slot only needs the normal counter observation"
    );
    assert_eq!(rows[2].0.slashes_fury_counter, Some(35));
    assert_eq!(
        rows[2].1, 2,
        "a due slot must observe a newly terminal counter"
    );
    assert_eq!(calls.lock().unwrap().external2_spam, [1]);

}

#[test]
fn pending_primary_does_not_repeat_when_character_feedback_is_missing() {

    pending_parry_preserves_primary(false);

}

#[test]
fn pending_rescue_does_not_repeat_block_outside_a_close_exchange() {

    pending_parry_preserves_primary(true);

}

fn pending_parry_preserves_primary(rescue: bool) {

    let now = Instant::now();
    let (process, auto_parry) = return_fixture(now, 98.60495, 1, 1.0);
    install_target_attribute(&process);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        auto_parry,
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_spam.rps = 100;
    settings.auto_spam.max_spam_distance = 30.0;
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        cooldown_protection: rescue,
        ..Default::default()
    };
    engine.auto_parry.fired_generation = None;
    if rescue {

        engine.auto_parry.block_cooldown_known = true;
        engine.auto_parry.block_cooldown_active = true;
        engine.auto_parry.cooldown_rescue_allowed = true;
        engine.auto_parry.cooldown.block_progress_at = Some(now);
        engine.auto_parry.cooldown_rescue_key = Some(55);

    }
    engine.auto_parry.humanizer_multiplier = Some(1.8159829);
    let parry_model = engine.auto_parry.tracked_player_model.unwrap();
    engine.auto_parry.parry_sample = Some(crate::games::bladeball::auto_parry::ParrySample {
        model: parry_model,
        started: now - Duration::from_millis(1),
        observed: now - Duration::from_millis(1),
        parrying: Some(false),
    });
    let mut ball = engine.auto_parry.dispatch_ready(
        BallTelemetryDto {
            ball_id: Some(format!("{:016x}", 0x7000)),
            pass_generation: 7,
            real_ball: true,
            local_alive: true,
            local_target: true,
            local_player: Some("local".into()),
            target: Some("local".into()),
            from: Some("other".into()),
            snapshot_consistent: true,
            block_cooldown_known: true,
            block_cooldown_active: true,
            distance: Some(98.60495),
            relative_position: Some(Vec3 { x: -62.82724, y: 74.8861, z: 12.95163 }),
            observed_ball_velocity: Some(Vec3 { x: 224.0864, y: -84.31339, z: -46.068226 }),
            observation_age_ms: Some(0.0),
            game_fps: Some(100.0),
            ping_ms: Some(40.0),
            required_lead_ms: Some(90.0),
            ..Default::default()
        },
        &settings.auto_parry,
        activity,
        &mut engine.input,
        now,
    );
    let sequence = ball.action_sequence;
    let receipt = ball.input_receipt.unwrap();
    let action_at = engine.auto_parry.last_action_at;
    ball.return_confirmed = true;
    ball.block_input_active = Some(true);
    assert!(engine.pending_parry_spam(&ball, &settings));
    ball.block_input_active = Some(false);
    let combat_activity = CombatActivity { auto_spam: true, ..Default::default() };
    for elapsed in 0..=400 {

        let at = now + Duration::from_millis(elapsed);
        ball.block_input_active = (elapsed % 2 == 0).then_some(false);
        let decision = engine.spam_decision(
            0x1000,
            &mut ball,
            None,
            &settings,
            combat_activity,
            CombatGuards::default(),
            false,
            at,
        );
        assert!(!decision.ready);
        assert_eq!(decision.reason, "spam_waiting_for_next_pass");
        let previous_pulses = calls.lock().unwrap().external2_spam.len();
        ball = engine.dispatch_cps_spam(ball, &settings, activity, at, Duration::from_millis(500));
        assert_eq!(calls.lock().unwrap().external2_spam.len(), previous_pulses);
        assert_eq!(engine.auto_parry.pass_generation, 7);
        assert_eq!(engine.auto_parry.fired_generation, Some(7));
        assert_eq!(engine.auto_parry.humanizer_multiplier, Some(1.8159829));
        assert_eq!(engine.auto_parry.last_action_at, action_at);
        assert_eq!(engine.auto_parry.last_action_sequence, sequence);
        assert_eq!(ball.action_sequence, sequence);
        assert_eq!(ball.input_receipt.unwrap().sequence, receipt.sequence);
        assert_eq!(
            engine.auto_parry.input_ack_state.as_str(),
            if rescue {
                "cooldown_q_pending"
            } else {
                "input_unconfirmed"
            }
        );
        assert_eq!(
            engine.auto_parry.last_input_key,
            Some(if rescue {
                55
            } else {
                settings.auto_parry.game_parry_key
            })
        );

    }
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert!(calls.lock().unwrap().external2_spam.is_empty());

    let accepted = crate::games::bladeball::auto_parry::ParrySample {
        model: parry_model,
        started: action_at.unwrap() + Duration::from_millis(401),
        observed: action_at.unwrap() + Duration::from_millis(402),
        parrying: Some(true),
    };
    // stale or missing feedback cannot create acceptance or authorize a second normal input.
    let mut stale = accepted;
    stale.started = action_at.unwrap();
    engine.auto_parry.observe_parry_input(stale);
    assert!(engine.pending_parry_spam(&ball, &settings));
    stale = accepted;
    stale.model += 1;
    engine.auto_parry.observe_parry_input(stale);
    assert!(engine.pending_parry_spam(&ball, &settings));
    stale = accepted;
    stale.parrying = None;
    engine.auto_parry.observe_parry_input(stale);
    assert!(engine.pending_parry_spam(&ball, &settings));
    engine.auto_parry.observe_parry_input(accepted);
    assert!(!engine.pending_parry_spam(&ball, &settings));
    assert_eq!(engine.auto_parry.parry_accepted_sequence, sequence);
    assert_eq!(engine.auto_parry.pass_phase.as_str(), "committed");
    assert_eq!(
        engine.auto_parry.input_ack_state.as_str(),
        if rescue {
            "cooldown_q_pending"
        } else {
            "input_unconfirmed"
        }
    );
    assert_eq!(engine.auto_parry.humanizer_multiplier, Some(1.8159829));
    let sent_before = calls.lock().unwrap().external2_spam.len();
    ball = engine.dispatch_cps_spam(
        ball,
        &settings,
        activity,
        now + Duration::from_millis(420),
        Duration::from_millis(500),
    );
    assert_eq!(calls.lock().unwrap().external2_spam.len(), sent_before);
    assert_eq!(engine.auto_parry.last_action_sequence, sequence);
    assert_eq!(engine.auto_parry.parry_accepted_sequence, sequence);

    if !rescue {

        // an old acknowledgement cannot authorize a second normal parry on the same pass.
        engine.auto_parry.pass_phase = PassPhase::OutboundProof;
        engine.auto_parry.input_ack_state = InputAckState::Acknowledged;
        ball.relative_position = Some(Vec3 { x: -2.7005005, y: 17.497526, z: 55.198364 });
        ball.observed_ball_velocity = Some(Vec3 { x: 15.726701, y: -62.489307, z: -219.4009 });
        ball.distance = Some(57.968227);
        ball.conservative_tti_ms = Some(124.558105);
        ball.send_deadline_ms = Some(178.24304);
        let mut distant = ball.clone();
        distant.conservative_tti_ms = Some(400.0);
        assert!(!engine.pending_parry_spam(&distant, &settings));
        distant.conservative_tti_ms = None;
        assert!(!engine.pending_parry_spam(&distant, &settings));
        let at = now + Duration::from_millis(440);
        let decision = engine.spam_decision(
            0x1000,
            &mut ball,
            None,
            &settings,
            combat_activity,
            CombatGuards::default(),
            false,
            at,
        );
        assert!(!decision.ready);
        let sent_before = calls.lock().unwrap().external2_spam.len();
        ball = engine.dispatch_cps_spam(ball, &settings, activity, at, Duration::from_millis(500));
        assert_eq!(calls.lock().unwrap().external2_spam.len(), sent_before);
        assert_eq!(engine.auto_parry.last_action_sequence, sequence);
        assert_eq!(engine.auto_parry.pass_generation, 7);
        assert_eq!(engine.auto_parry.pass_phase, PassPhase::OutboundProof);
        assert_eq!(
            engine.auto_parry.input_ack_state,
            InputAckState::Acknowledged
        );

    }

    for invalid in 0..8 {

        let mut changed = ball.clone();
        match invalid {

            0 => changed.local_target = false,
            1 => changed.snapshot_consistent = false,
            2 => changed.observation_age_ms = Some(50.1),
            3 => changed.ability_takeover_active = true,
            4 => changed.slashes_fury_active = true,
            5 => changed.pass_generation += 1,
            6 => changed.ball_id = Some("0000000000008000".into()),
            _ => {
                changed.observed_ball_velocity = Some(Vec3 {
                    x: -224.0864,
                    y: 84.31339,
                    z: 46.068226,
                })
            }

        }
        assert!(
            !engine
                .spam_decision(
                    0x1000,
                    &mut changed,
                    None,
                    &settings,
                    combat_activity,
                    CombatGuards::default(),
                    false,
                    now,
                )
                .ready,
            "invalid repeat {invalid}"
        );

    }
    assert!(
        !engine
            .revalidate_parry(
                &process,
                0x1000,
                0x2000,
                &mut ball.clone(),
                false,
                &settings,
                None,
                now,
            )
            .unwrap()
    );
    // restore the original pending state after the rejected dispatch cancelled it.
    engine.auto_parry.fired_generation = None;
    engine.auto_parry.cooldown_rescue_generation = None;
    engine.auto_parry.parry_sample = Some(crate::games::bladeball::auto_parry::ParrySample {
        model: parry_model,
        started: now,
        observed: now,
        parrying: Some(false),
    });
    ball = engine.auto_parry.dispatch_ready(ball, &settings.auto_parry, activity, &mut engine.input, now);
    assert!(engine.pending_parry_spam(&ball, &settings));
    if !rescue {

        let primary = engine.auto_parry.last_input_receipt.unwrap();
        let primary_at = engine.auto_parry.last_action_at.unwrap();
        let singles = calls.lock().unwrap().external2_single;
        let mut contact = ball.clone();
        contact.current_contact = true;
        contact.distance = Some(3.941645);
        contact.relative_position = Some(Vec3 { x: -0.63, y: -3.45, z: -1.79 });
        contact.observed_ball_velocity = None;
        contact.observation_age_ms = Some(320.0);
        contact.block_input_active = Some(false);
        contact.block_input_age_ms = Some(4.0);
        engine.auto_parry.parry_sample = Some(crate::games::bladeball::auto_parry::ParrySample {
            model: parry_model,
            started: primary_at + Duration::from_millis(1),
            observed: primary_at + Duration::from_millis(2),
            parrying: Some(false),
        });
        for elapsed in [30, 40] {

            let at = now + Duration::from_millis(elapsed);
            let decision = engine.spam_decision(
                0x1000,
                &mut contact,
                None,
                &settings,
                combat_activity,
                CombatGuards::default(),
                false,
                at,
            );
            assert!(decision.ready);
            assert_eq!(decision.reason, "pending_primary_spam");
            let sent = calls.lock().unwrap().external2_spam.len();
            contact = engine.dispatch_cps_spam(contact, &settings, activity, at, Duration::from_millis(500));
            assert_eq!(calls.lock().unwrap().external2_spam.len(), sent + 1);
            assert_eq!(calls.lock().unwrap().external2_single, singles);
            assert_eq!(engine.auto_parry.last_action_at, Some(primary_at));
            assert_eq!(
                engine.auto_parry.last_action_sequence,
                Some(primary.sequence)
            );
            assert_eq!(
                engine.auto_parry.last_input_receipt.unwrap().sequence,
                primary.sequence
            );
            assert_eq!(engine.auto_parry.pass_generation, 7);
            assert_eq!(engine.auto_parry.fired_generation, Some(7));
            assert_eq!(engine.auto_parry.humanizer_multiplier, Some(1.8159829));

        }
        let mut inbound = contact.clone();
        inbound.current_contact = false;
        inbound.distance = Some(21.088467);
        inbound.relative_position = Some(Vec3 { x: 21.088467, y: 0.0, z: 0.0 });
        inbound.observed_ball_velocity = Some(Vec3 { x: -119.281494, y: 0.0, z: 0.0 });
        inbound.observation_age_ms = Some(2.0913);
        inbound.return_confirmed = true;
        inbound.deadline_ready = Some(true);
        inbound.closing_speed = Some(119.281494);
        inbound.physical_tti_ms = Some(50.034103);
        inbound.required_lead_ms = Some(107.0913);
        for invalid in 0..3 {

            let mut changed = inbound.clone();
            match invalid {

                0 => changed.return_confirmed = false,
                1 => changed.physical_tti_ms = Some(108.0),
                _ => changed.observation_age_ms = Some(50.1),

            }
            assert!(
                !engine
                    .spam_decision(
                        0x1000,
                        &mut changed,
                        None,
                        &settings,
                        combat_activity,
                        CombatGuards::default(),
                        false,
                        now + Duration::from_millis(50),
                    )
                    .ready
            );

        }
        assert!(
            engine
                .spam_decision(
                    0x1000,
                    &mut inbound,
                    None,
                    &settings,
                    combat_activity,
                    CombatGuards::default(),
                    false,
                    now + Duration::from_millis(50),
                )
                .ready
        );
        let sent = calls.lock().unwrap().external2_spam.len();
        engine.auto_spam.rate = 12;
        engine.auto_spam.last_tick = Some(now + Duration::from_millis(40));
        engine.auto_spam.debt_nanos = 0;
        inbound = engine.dispatch_cps_spam(
            inbound,
            &settings,
            FeatureActivity { humanizer: true, ..activity },
            now + Duration::from_millis(50),
            Duration::from_millis(500),
        );
        assert_eq!(calls.lock().unwrap().external2_spam.len(), sent + 1);
        assert_eq!(calls.lock().unwrap().external2_single, singles);
        assert_eq!(inbound.action_sequence, Some(primary.sequence));
        assert_eq!(engine.auto_parry.last_action_at, Some(primary_at));
        assert_eq!(engine.auto_parry.pass_generation, 7);
        assert_eq!(engine.auto_parry.humanizer_multiplier, Some(1.8159829));
        for feedback in [None, Some(true)] {

            contact.block_input_active = feedback;
            assert!(!engine.pending_parry_spam(&contact, &settings));

        }
        contact.block_input_active = Some(false);
        contact.block_input_age_ms = Some(50.1);
        assert!(!engine.pending_parry_spam(&contact, &settings));

    }
    process.set(0xa000 + 0x18, *b"other");
    assert!(
        !engine
            .revalidate_parry(
                &process, 0x1000, 0x2000, &mut ball, true, &settings, None, now,
            )
            .unwrap()
    );
    assert!(!engine.pending_parry_spam(&ball, &settings));

}

#[test]
fn pending_cooldown_return_spams_before_contact_and_stops_on_acceptance() {

    let now = Instant::now();
    let (_, auto_parry) = return_fixture(now, 122.90535, 1, 1.0);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        auto_parry,
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_spam.rps = 100;
    settings.auto_spam.max_spam_distance = 30.0;
    engine.auto_parry.fired_generation = None;
    let model = engine.auto_parry.tracked_player_model.unwrap();
    engine.auto_parry.parry_sample = Some(crate::games::bladeball::auto_parry::ParrySample {
        model,
        started: now - Duration::from_millis(1),
        observed: now - Duration::from_millis(1),
        parrying: Some(false),
    });
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let mut ball = engine.auto_parry.dispatch_ready(
        BallTelemetryDto {
            ball_id: Some(format!("{:016x}", 0x7000)),
            pass_generation: 7,
            real_ball: true,
            local_alive: true,
            local_target: true,
            local_player: Some("local".into()),
            target: Some("local".into()),
            from: Some("other".into()),
            snapshot_consistent: true,
            distance: Some(122.90535),
            return_confirmed: true,
            relative_position: Some(Vec3 { x: -7.0018616, y: 95.2148, z: -77.40053 }),
            observed_ball_velocity: Some(Vec3 { x: 18.79818, y: -120.19048, z: 207.40924 }),
            command_velocity: Some(Vec3 { x: 34.204727, y: -546.28925, z: 378.04077 }),
            observation_age_ms: Some(0.0),
            closing_speed: Some(663.2329),
            conservative_tti_ms: Some(138.09329),
            send_deadline_ms: Some(197.5033),
            deadline_ready: Some(true),
            ..Default::default()
        },
        &settings.auto_parry,
        activity,
        &mut engine.input,
        now,
    );
    let primary = ball.input_receipt.unwrap();
    let action_at = engine.auto_parry.last_action_at.unwrap();
    engine.auto_parry.block_cooldown_known = true;
    engine.auto_parry.block_cooldown_active = true;
    engine.auto_parry.parry_sample = Some(crate::games::bladeball::auto_parry::ParrySample {
        model,
        started: action_at + Duration::from_millis(1),
        observed: action_at + Duration::from_millis(2),
        parrying: Some(false),
    });
    ball.block_cooldown_known = true;
    ball.block_cooldown_active = true;
    ball.block_cooldown_progress_age_ms = Some(0.8064);
    ball.block_cooldown_remaining_ms = Some(541.0334);
    ball.block_input_active = Some(false);
    ball.block_input_age_ms = Some(3.4782);
    let combat_activity = CombatActivity { auto_spam: true, ..Default::default() };
    for invalid in 0..9 {

        let mut changed = ball.clone();
        match invalid {

            0 => changed.block_cooldown_progress_age_ms = None,
            1 => changed.block_cooldown_remaining_ms = Some(100.0),
            2 => changed.return_confirmed = false,
            3 => changed.block_input_active = Some(true),
            4 => changed.block_input_age_ms = Some(50.1),
            5 => changed.observation_age_ms = Some(35.1),
            6 => changed.conservative_tti_ms = Some(220.0),
            7 => {
                changed.observed_ball_velocity = Some(Vec3 {
                    x: -18.79818,
                    y: 120.19048,
                    z: -207.40924,
                })
            }
            _ => {
                changed.command_velocity = Some(Vec3 {
                    x: -34.204727,
                    y: 546.28925,
                    z: -378.04077,
                })
            }

        }
        assert!(
            !engine
                .spam_decision(
                    0x1000,
                    &mut changed,
                    None,
                    &settings,
                    combat_activity,
                    CombatGuards::default(),
                    false,
                    now + Duration::from_millis(20),
                )
                .ready,
            "invalid cooldown repeat {invalid}"
        );

    }
    for elapsed in [30, 40] {

        let at = now + Duration::from_millis(elapsed);
        let decision = engine.spam_decision(
            0x1000,
            &mut ball,
            None,
            &settings,
            combat_activity,
            CombatGuards::default(),
            false,
            at,
        );
        assert!(decision.ready);
        assert_eq!(decision.reason, "pending_primary_spam");
        ball = engine.dispatch_cps_spam(ball, &settings, activity, at, Duration::from_millis(500));
        assert!(!ball.current_contact);
        assert_eq!(ball.action_sequence, Some(primary.sequence));
        assert_eq!(engine.auto_parry.last_action_at, Some(action_at));
        assert_eq!(engine.auto_parry.pass_generation, 7);

    }
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert_eq!(calls.lock().unwrap().external2_spam, [1, 1]);
    engine.auto_parry.observe_parry_input(crate::games::bladeball::auto_parry::ParrySample {
        model,
        started: action_at + Duration::from_millis(41),
        observed: action_at + Duration::from_millis(42),
        parrying: Some(true),
    });
    assert_eq!(
        engine.auto_parry.parry_accepted_sequence,
        Some(primary.sequence)
    );
    assert!(
        !engine
            .spam_decision(
                0x1000,
                &mut ball,
                None,
                &settings,
                combat_activity,
                CombatGuards::default(),
                false,
                now + Duration::from_millis(50),
            )
            .ready
    );
    engine.dispatch_cps_spam(
        ball.clone(),
        &settings,
        activity,
        now + Duration::from_millis(50),
        Duration::from_millis(500),
    );
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert_eq!(calls.lock().unwrap().external2_spam, [1, 1]);

    // the other ball can activate the character while this return is still inbound.
    engine.auto_parry.observe_parry_input(crate::games::bladeball::auto_parry::ParrySample {
        model,
        started: action_at + Duration::from_millis(43),
        observed: action_at + Duration::from_millis(44),
        parrying: Some(false),
    });
    ball.active_ball_count = 2;
    assert!(engine.pending_parry_spam(&ball, &settings));
    assert!(engine.spam_decision(
        0x1000, &mut ball, None, &settings, combat_activity, CombatGuards::default(), false,
        now + Duration::from_millis(60),
    ).ready);
    ball = engine.dispatch_cps_spam(
        ball,
        &settings,
        activity,
        now + Duration::from_millis(60),
        Duration::from_millis(500),
    );
    assert_eq!(calls.lock().unwrap().external2_spam, [1, 1, 1]);
    assert_eq!(ball.action_sequence, Some(primary.sequence));
    assert_eq!(engine.auto_parry.last_action_at, Some(action_at));

    let mut departing = ball.clone();
    departing.observed_ball_velocity =
        ball.observed_ball_velocity.map(|velocity| Vec3 { x: -velocity.x, y: -velocity.y, z: -velocity.z });
    assert!(!engine.pending_parry_spam(&departing, &settings));
    engine.auto_parry.input_ack_state = crate::games::bladeball::auto_parry::InputAckState::Acknowledged;
    assert!(!engine.pending_parry_spam(&ball, &settings));

}

#[test]
fn camera_restore_progresses_while_manual_spam_owns_the_updates() {

    let now = Instant::now();
    let (process, auto_parry) = return_fixture(now, 32.0, 1, 1.0);
    install_target_attribute(&process);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        auto_parry,
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    engine.auto_parry.pass_generation = 7;
    engine.auto_parry.fired_generation = None;
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_parry.kill_pre_parry = false;
    let mut telemetry = BallTelemetryDto {
        conservative_tti_ms: Some(400.0),
        preferred_lead_ms: Some(200.0),
        ..Default::default()
    };
    for elapsed in [0, 25, 50, 75, 100, 125] {

        telemetry.conservative_tti_ms = Some(400.0 - elapsed as f32 * 1.35);
        engine.auto_parry.prepare_curve(
            &mut telemetry,
            &settings.auto_parry,
            &mut engine.input,
            Some((1, 1, -1)),
            true,
            now + Duration::from_millis(elapsed),
        );

    }
    let sent = engine.auto_parry.dispatch_ready(
        telemetry,
        &settings.auto_parry,
        FeatureActivity {
            auto_parry: true,
            auto_curve: true,
            external2_mode: true,
            input_allowed: true,
            ..Default::default()
        },
        &mut engine.input,
        now + Duration::from_millis(140),
    );
    assert_eq!(
        sent.auto_curve_result.as_deref(),
        Some("camera_prepared_before_parry")
    );

    for elapsed in [200, 220] {

        let frame_now = now + Duration::from_millis(elapsed);
        engine.auto_parry.cache.ball.as_mut().unwrap().target_resolved_at = frame_now;
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(240.0),
                &settings,
                CombatActivity { manual_spam: true, ..Default::default() },
                CombatGuards::default(),
                &PlayerRosterSnapshot::default(),
                Some(20.0),
                true,
                2.0,
                frame_now,
            )
            .unwrap();
        assert_eq!(result.combat.owner, CombatOwner::ManualSpam);

    }
    assert!(calls.lock().unwrap().camera_moves >= 2);

}

#[test]
fn cancelled_camera_restore_retries_when_input_returns() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let allowed = Arc::new(AtomicBool::new(false));
    let guard = allowed.clone();
    let mut engine = CombatEngine {
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    engine.input.guard = Some(Arc::new(move || guard.load(Ordering::SeqCst)));
    engine.auto_parry.retry_restore(-12, 0, now);
    let mut ball = BallTelemetryDto::default();

    engine.restore_camera(&mut ball, now);
    assert_eq!(
        ball.auto_curve_restore_result.as_deref(),
        Some("camera_restore_cancelled")
    );
    assert!(engine.auto_parry.pending_restore.is_some());
    assert_eq!(calls.lock().unwrap().camera_moves, 0);

    allowed.store(true, Ordering::SeqCst);
    engine.restore_camera(&mut ball, now + Duration::from_millis(1));
    assert_eq!(
        ball.auto_curve_restore_result.as_deref(),
        Some("camera_restored")
    );
    assert!(engine.auto_parry.pending_restore.is_none());
    assert_eq!(calls.lock().unwrap().camera_moves, 1);

}

#[test]
fn repeated_observations_keep_a_deadline_retry_distinct_from_primary_submission() {

    let now = Instant::now();
    let (process, auto_parry) = return_fixture(now, 32.0, 1, 1.0);
    install_target_attribute(&process);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        auto_parry,
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_parry.kill_pre_parry = false;
    settings.auto_parry.preparry_enabled = false;
    settings.auto_parry.accuracy = 0.0;
    let activity = CombatActivity { auto_parry: true, humanizer: true, ..Default::default() };
    let mut observations = Vec::new();
    for (tick, distance) in [32.0, 30.0, 27.0, 24.0, 20.0, 16.0, 12.0].into_iter().enumerate() {

        let frame_now = now + Duration::from_millis(tick as u64 * 16);
        engine.auto_parry.cache.ball.as_mut().unwrap().target_resolved_at = frame_now;
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -200.0, y: 0.0, z: 0.0 });
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(240.0),
                &settings,
                activity,
                CombatGuards::default(),
                &PlayerRosterSnapshot::default(),
                Some(20.0),
                true,
                2.0,
                frame_now,
            )
            .unwrap();
        observations.push((
            result.ball.decision,
            result.ball.physical_turn_hold,
            result.ball.timing_candidate,
            result.combat.auto_parry_candidate,
            result.combat.owner_before_revalidation,
            result.combat.owner,
            result.ball.input_receipt.map(|receipt| receipt.sequence),
            result.ball.deadline_retry,
            result.ball.pass_generation,
        ));

    }
    assert_eq!(observations[0].0, "source_wait_timing");
    assert_eq!(observations[0].2, Some(false));
    let sent_index = observations
        .iter()
        .position(|row| row.6 == Some(1))
        .expect("the threat should produce one input receipt");
    assert_eq!(observations[sent_index].2, Some(true));
    assert!(observations[sent_index].3);
    assert_eq!(observations[sent_index].4, CombatOwner::AutoParry);
    assert_eq!(observations[sent_index].5, CombatOwner::AutoParry);
    let retries: Vec<_> = observations
        .iter()
        .enumerate()
        .skip(sent_index + 1)
        .filter(|(_, row)| row.5 == CombatOwner::AutoParry)
        .collect();
    assert_eq!(retries.len(), 1, "one last attempt after an unconfirmed primary: {observations:?}");
    let (retry_index, retry) = retries[0];
    assert!(retry.7, "a spent pass needs explicit deadline retry evidence");
    assert_eq!(retry.6, Some(2));
    assert_eq!(retry.8, observations[sent_index].8, "a retry must keep the original pass");
    assert!(observations.iter().enumerate().skip(sent_index + 1)
        .all(|(index, row)| index == retry_index || row.5 == CombatOwner::None));
    assert_eq!(calls.lock().unwrap().external2_single, 2);

}

#[test]
fn due_primary_is_not_stranded_by_a_future_spam_slot() {

    let now = Instant::now();
    let (process, auto_parry) = return_fixture(now, 32.0, 1, 1.0);
    install_target_attribute(&process);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        auto_parry,
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::Modern,
        ..Default::default()
    };
    settings.auto_spam.rps = 10;
    settings.auto_parry.kill_pre_parry = false;
    settings.auto_parry.preparry_enabled = false;
    settings.auto_parry.accuracy = 0.0;
    engine.record_recent_parries(now, 3, source_parry_window);

    let mut overlap = false;
    for (tick, distance) in [32.0, 30.0, 27.0, 24.0, 20.0, 16.0, 12.0].into_iter().enumerate() {

        let frame_now = now + Duration::from_millis(tick as u64 * 16);
        engine.auto_spam.rate = settings.auto_spam.rps;
        engine.auto_spam.last_tick = Some(frame_now);
        engine.auto_spam.debt_nanos = 0;
        engine.auto_parry.cache.ball.as_mut().unwrap().target_resolved_at = frame_now;
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -200.0, y: 0.0, z: 0.0 });
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(240.0),
                &settings,
                CombatActivity {
                    auto_parry: true,
                    auto_spam: true,
                    humanizer: true,
                    ..Default::default()
                },
                CombatGuards::default(),
                &PlayerRosterSnapshot::default(),
                Some(20.0),
                true,
                2.0,
                frame_now,
            )
            .unwrap();
        if result.combat.auto_parry_candidate && result.combat.auto_spam_candidate {

            overlap = true;
            assert!(
                result
                    .combat
                    .auto_spam_next_slot_ms
                    .is_some_and(|ms| ms > 0.0)
            );
            assert_eq!(result.combat.owner, CombatOwner::AutoParry);
            assert_eq!(
                result.ball.input_receipt.map(|receipt| receipt.sent),
                Some(1)
            );
            break;

        }

    }

    assert!(
        overlap,
        "the scripted threat must overlap the two candidates"
    );
    assert_eq!(calls.lock().unwrap().single, 1);

}

#[test]
fn armed_fury_does_not_hide_a_due_auto_parry() {

    let now = Instant::now();
    let (process, auto_parry) = return_fixture(now, 32.0, 1, 1.0);
    install_target_attribute(&process);
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        auto_parry,
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    let ball_id = format!(
        "{:016x}",
        engine.auto_parry.cache.ball.as_ref().unwrap().address
    );
    let armed = BallTelemetryDto {
        ball_id: Some(ball_id),
        real_ball: true,
        local_alive: true,
        local_target: true,
        slashes_fury_triggered: true,
        ..Default::default()
    };
    assert!(!engine.slashes_fury.observe(true, true, &armed, now));
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_parry.kill_pre_parry = false;
    settings.auto_parry.preparry_enabled = false;
    settings.auto_parry.accuracy = 0.0;
    let mut parried = false;
    for (tick, distance) in [32.0, 30.0, 27.0, 24.0, 20.0, 16.0, 12.0].into_iter().enumerate() {

        let frame_now = now + Duration::from_millis(tick as u64 * 16);
        engine.auto_parry.cache.ball.as_mut().unwrap().target_resolved_at = frame_now;
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -200.0, y: 0.0, z: 0.0 });
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(240.0),
                &settings,
                CombatActivity { auto_parry: true, humanizer: true, ..Default::default() },
                CombatGuards::default(),
                &PlayerRosterSnapshot::default(),
                Some(20.0),
                true,
                2.0,
                frame_now,
            )
            .unwrap();
        assert!(!engine.slashes_fury.blocks_auto_parry());
        assert!(engine.slashes_fury.blocks_normal_spam());
        if result.combat.owner == CombatOwner::AutoParry {

            assert_eq!(
                result.ball.input_receipt.map(|receipt| receipt.sent),
                Some(2)
            );
            parried = true;
            break;

        }

    }
    assert!(parried);
    let calls = calls.lock().unwrap();
    assert_eq!(calls.external2_single, 1);
    assert!(calls.external2_spam.is_empty());

}

#[test]
fn one_down_event_stays_unknown_across_later_observations() {

    let now = Instant::now();
    let (process, auto_parry) = return_fixture(now, 32.0, 1, 1.0);
    install_target_attribute(&process);
    let calls = Arc::new(Mutex::new(FakeCalls { single_sent: Some(1), ..Default::default() }));
    let mut engine = CombatEngine {
        auto_parry,
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    let mut settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    settings.auto_parry.kill_pre_parry = false;
    settings.auto_parry.preparry_enabled = false;
    let mut submitted = None;
    for (tick, distance) in [32.0, 30.0, 27.0, 24.0].into_iter().enumerate() {

        let frame_now = now + Duration::from_millis(tick as u64 * 16);
        engine.auto_parry.cache.ball.as_mut().unwrap().target_resolved_at = frame_now;
        process.set(0x8000 + offsets::primitive::position(), Vec3 { x: distance, y: 0.0, z: 0.0 });
        process.set(0x8000 + offsets::primitive::assembly_linear_velocity(), Vec3 { x: -200.0, y: 0.0, z: 0.0 });
        let result = engine
            .update(
                &process,
                0x1000,
                0x2000,
                Some(15.0),
                Some(240.0),
                &settings,
                CombatActivity { auto_parry: true, humanizer: true, ..Default::default() },
                CombatGuards::default(),
                &PlayerRosterSnapshot::default(),
                Some(20.0),
                true,
                2.0,
                frame_now,
            )
            .unwrap();
        if result.ball.input_receipt.is_some_and(|receipt| receipt.sent == 1) {
            submitted = Some((result.ball.input_receipt.unwrap(), result.combat));
        }

    }
    let (receipt, combat) = submitted.expect("the scripted threat should submit once");
    assert!(receipt.partial);
    assert_eq!(combat.primary_ledger_state, "submission_unknown");
    assert_eq!(combat.primary_ledger_reason, "input_partial");
    assert_eq!(calls.lock().unwrap().external2_single, 1);

}
