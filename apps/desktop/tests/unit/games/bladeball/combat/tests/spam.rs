#[test]
fn configured_maximum_distance_caps_both_spam_windows() {

    let mut settings = AppSettings::default();
    settings.auto_spam.min_spam_distance = 33.0;
    settings.auto_spam.max_spam_distance = 30.0;
    settings.auto_spam.spam_threshold = 1.5;
    let mut ball = BallTelemetryDto {
        stable_speed: Some(1000.0),
        distance: Some(30.0),
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &settings);
    assert_eq!(windows, Some((30.0, 30.0)));
    assert!(auto_spam_distance_ready(&ball, Some(30.0), windows));
    assert!(!auto_spam_distance_ready(&ball, Some(30.01), windows));
    ball.distance = Some(30.01);
    assert!(!auto_spam_distance_ready(&ball, Some(10.0), windows));
    settings.auto_spam.max_spam_distance = 0.0;
    assert_eq!(auto_spam_windows(&ball, &settings), Some((0.0, 0.0)));

}

#[test]
fn close_class_spam_rejects_target_other_gap() {

    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: false,
        snapshot_consistent: true,
        distance: Some(4.0),
        derived_speed: Some(220.0),
        pass_phase: "outbound_proof".to_string(),
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &settings);

    assert!(!class_spam_ready(&ball, Some(8.0), windows, true));
    assert!(class_spam_ready(
        &BallTelemetryDto {
            local_target: true,
            ..ball.clone()
        },
        Some(8.0),
        windows,
        true
    ));
    assert!(!class_spam_ready(&ball, Some(45.0), windows, true));
    assert!(!class_spam_ready(&ball, Some(8.0), None, true));
    assert!(!class_spam_ready(&ball, Some(8.0), windows, false));

}

#[test]
fn contact_rescue_is_delayed_and_bounded() {

    let start = Instant::now();
    let ball = BallTelemetryDto {
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        clash_ready: true,
        distance: Some(3.0),
        conservative_tti_ms: Some(0.0),
        pass_phase: "committed".to_string(),
        pass_generation: 12,
        ..Default::default()
    };
    let rescue = ClashRescue {
        generation: Some(12),
        action_at: Some(start),
        seeded: true,
        completed_generation: None,
    };

    assert!(!clash_rescue_ready(
        rescue,
        &ball,
        Some(12.0),
        true,
        start + Duration::from_millis(13),
    ));
    assert!(clash_rescue_ready(
        rescue,
        &ball,
        Some(12.0),
        true,
        start + contact_rescue_delay,
    ));
    assert!(clash_rescue_ready(
        ClashRescue {
            completed_generation: Some(12),
            ..rescue
        },
        &ball,
        Some(12.0),
        true,
        start + contact_rescue_delay,
    ));
    assert!(!clash_rescue_ready(
        rescue,
        &ball,
        Some(12.0),
        true,
        start + contact_rescue_window + Duration::from_millis(1),
    ));
    assert!(!clash_rescue_ready(
        rescue,
        &BallTelemetryDto {
            pass_phase: "outbound_proof".to_string(),
            ..ball
        },
        Some(12.0),
        true,
        start + contact_rescue_delay,
    ));

}

#[test]
fn close_high_speed_clash_gets_one_rescue_before_contact() {

    let start = Instant::now();
    let ball = BallTelemetryDto {
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(30.0),
        stable_speed: Some(330.0),
        conservative_tti_ms: Some(40.0),
        pass_phase: "committed".to_string(),
        pass_generation: 7,
        ..Default::default()
    };
    let rescue = ClashRescue {
        generation: Some(7),
        action_at: Some(start),
        seeded: true,
        completed_generation: None,
    };

    assert!(clash_rescue_seed(&ball, Some(12.0)));
    assert!(clash_rescue_ready(
        rescue,
        &ball,
        Some(12.0),
        true,
        start + contact_rescue_delay,
    ));
    assert!(!clash_rescue_seed(&ball, Some(16.0)));

}

#[test]
fn source_auto_spam_requires_two_recent_parries_and_both_distances() {

    let ball = BallTelemetryDto {
        local_alive: true,
        real_ball: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(38.0),
        speed: Some(200.0),
        ping_ms: Some(50.0),
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &AppSettings::default());

    assert!(!source_auto_spam_ready(&ball, Some(20.0), windows, 1));
    assert!(source_auto_spam_ready(&ball, Some(20.0), windows, 2));
    assert!(!source_auto_spam_ready(&ball, Some(50.0), windows, 2));
    assert!(!source_auto_spam_ready(
        &BallTelemetryDto {
            local_target: false,
            ..ball.clone()
        },
        Some(20.0),
        windows,
        2,
    ));
    assert!(!source_auto_spam_ready(
        &BallTelemetryDto {
            distance: Some(80.0),
            ..ball
        },
        Some(20.0),
        windows,
        2,
    ));

}

#[test]
fn high_speed_cooldown_return_waits_instead_of_wasting_a_parry() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 75;
    engine.auto_parry.block_cooldown_known = true;
    engine.auto_parry.block_cooldown_active = true;
    let settings = AppSettings::default();
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        input_allowed: true,
        ..Default::default()
    };
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        block_cooldown_known: true,
        block_cooldown_active: true,
        distance: Some(56.71),
        speed: Some(802.60),
        stable_speed: Some(1_771.81),
        closing_speed: Some(796.06),
        conservative_tti_ms: Some(67.81),
        pass_phase: "armed".to_string(),
        pass_generation: 75,
        ..Default::default()
    };
    let windows = auto_spam_windows(&ball, &settings);

    assert_eq!(windows, Some((70.0, 70.0)));
    assert!(source_auto_spam_ready(&ball, Some(38.47), windows, 2));
    assert!(!auto_spam_can_own(true, true, &ball));
    let mut decision = SourceSpamDecision::default();
    engine.spam_turn(&mut decision, &ball, Some(38.47), &settings);
    assert!(!decision.ready);
    assert_eq!(decision.reason, "spam_blocked_by_cooldown");
    let first = engine.dispatch_auto_spam(ball.clone(), &settings, activity, Some(38.47), now, source_parry_window);
    let second = engine.dispatch_auto_spam(
        first.clone(),
        &settings,
        activity,
        Some(38.47),
        now + Duration::from_millis(4),
        source_parry_window,
    );

    assert_ne!(first.decision, "clash_spam");
    assert_eq!(first.input_key, None);
    assert_eq!(second.action_sequence, first.action_sequence);
    assert_eq!(calls.lock().unwrap().external2_single, 0);

}

#[test]
fn confirmed_cooldown_clash_return_gets_one_input_per_generation() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 531;
    engine.auto_parry.block_cooldown_known = true;
    engine.auto_parry.block_cooldown_active = true;
    engine.record_recent_parries(now, 1, source_parry_window);
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 300;
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        input_allowed: true,
        ..Default::default()
    };
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_available: false,
        distance: Some(40.0),
        speed: Some(1_000.0),
        stable_speed: Some(900.0),
        command_speed: Some(1_000.0),
        closing_speed: Some(950.0),
        approach_dot: Some(0.99),
        time_to_impact_ms: Some(38.0),
        conservative_tti_ms: Some(38.0),
        pass_phase: "armed".to_string(),
        pass_generation: 531,
        ..Default::default()
    };
    let mut decision = SourceSpamDecision::default();

    engine.spam_turn(&mut decision, &ball, Some(41.0), &settings);

    assert!(decision.ready);
    assert_eq!(decision.reason, "cooldown_clash_return");
    let first = engine.dispatch_auto_spam(ball, &settings, activity, Some(41.0), now, source_parry_window);
    assert_eq!(first.decision, "clash_spam");
    assert_eq!(calls.lock().unwrap().external2_single, 1);

    engine.dispatch_auto_spam(
        first,
        &settings,
        activity,
        Some(41.0),
        now + Duration::from_millis(4),
        source_parry_window,
    );
    assert_eq!(calls.lock().unwrap().external2_single, 1);

}

#[test]
fn long_cooldown_return_keeps_the_last_sent_input_as_clash_evidence() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 532;
    engine.auto_parry.block_cooldown_known = true;
    engine.auto_parry.block_cooldown_active = true;
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 300;
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        input_allowed: true,
        ..Default::default()
    };
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_available: false,
        distance: Some(31.254_946),
        speed: Some(290.620_57),
        stable_speed: Some(284.023_62),
        command_speed: Some(290.620_57),
        closing_speed: Some(292.696_75),
        approach_dot: Some(0.999_999_9),
        time_to_impact_ms: Some(63.832_58),
        conservative_tti_ms: Some(63.832_58),
        pass_phase: "armed".to_string(),
        pass_generation: 532,
        action_sequence: Some(33),
        input_receipt: Some(InputReceipt {
            sequence: 33,
            requested: 1,
            sent: 1,
            started_at_ms: 1,
            completed_at_ms: 2,
            completed_at: None,
            dispatch_ms: 0.65,
            permit_us: 1,
            ownership_us: 0,
            send_us: 638,
            partial: false,
        }),
        ..Default::default()
    };
    let mut decision = SourceSpamDecision::default();

    assert!(engine.recent_parries.is_empty());
    engine.spam_turn(&mut decision, &ball, Some(11.542_405), &settings);

    assert!(decision.ready);
    assert_eq!(decision.reason, "cooldown_clash_return");
    let first = engine.dispatch_auto_spam(ball, &settings, activity, Some(11.542_405), now, source_parry_window);
    assert_eq!(first.decision, "clash_spam");
    assert_eq!(calls.lock().unwrap().external2_single, 1);

    engine.dispatch_auto_spam(
        first,
        &settings,
        activity,
        Some(11.542_405),
        now + Duration::from_millis(4),
        source_parry_window,
    );
    assert_eq!(calls.lock().unwrap().external2_single, 1);

}

#[test]
fn external2_auto_spam_falls_back_to_recent_parries() {

    assert!(source_spam_ready(false, true, true));
    assert!(source_spam_ready(true, false, true));
    assert!(!source_spam_ready(false, true, false));
    assert!(!source_spam_ready(false, false, true));

}

#[test]
fn target_flicker_with_an_outbound_command_cannot_open_clash_spam() {

    let ball = BallTelemetryDto {
        local_alive: true,
        real_ball: true,
        local_target: true,
        snapshot_consistent: true,
        pass_phase: "armed".to_string(),
        relative_position: Some(crate::shared::math::Vec3 { x: -1.698_074_3, y: -1.403_801, z: -15.771_515 }),
        command_velocity: Some(crate::shared::math::Vec3 { x: 122.163_96, y: -4.690_812, z: -41.877_81 }),
        command_velocity_valid: true,
        speed: Some(129.227_66),
        closing_speed: Some(51.048_12),
        distance: Some(15.924_66),
        time_to_impact_ms: Some(73.395_805),
        ..Default::default()
    };

    assert!(!inbound_clash_ready(&ball));

}

#[test]
fn terminal_spam_requires_an_overdue_input_and_a_real_inbound_origin() {

    let now = Instant::now();
    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        local_player: Some("local".to_string()),
        from: Some("other".to_string()),
        local_alive: true,
        real_ball: true,
        local_target: true,
        snapshot_consistent: true,
        block_cooldown_known: true,
        block_cooldown_active: false,
        cooldown_rescue_available: false,
        reported_velocity_valid: true,
        command_velocity_valid: true,
        speed: Some(926.09),
        stable_speed: Some(876.68),
        derived_speed: Some(876.68),
        command_speed: Some(926.09),
        closing_speed: Some(938.58),
        approach_dot: Some(0.999_999_94),
        distance: Some(93.52),
        time_to_impact_ms: Some(65.59),
        conservative_tti_ms: Some(65.59),
        pass_phase: "outbound_proof".to_string(),
        pass_generation: 66,
        action_sequence: Some(65),
        input_ack_state: "input_acknowledged".to_string(),
        input_receipt: Some(InputReceipt {
            sequence: 65,
            requested: 1,
            sent: 1,
            started_at_ms: 1,
            completed_at_ms: 2,
            completed_at: Some(now - Duration::from_millis(18)),
            dispatch_ms: 0.49,
            permit_us: 2,
            ownership_us: 0,
            send_us: 469,
            partial: false,
        }),
        ..Default::default()
    };

    assert!(terminal_spam_ready(&ball, now, &settings.auto_spam.tuning,));
    assert!(terminal_spam_ready(
        &BallTelemetryDto {
            block_cooldown_active: true,
            speed: Some(425.893),
            command_speed: Some(425.893),
            stable_speed: Some(136.609),
            derived_speed: Some(136.609),
            closing_speed: Some(420.0),
            approach_dot: Some(0.9528),
            distance: Some(31.047),
            time_to_impact_ms: Some(63.3),
            conservative_tti_ms: Some(63.3),
            input_receipt: Some(InputReceipt {
                completed_at: Some(now - Duration::from_millis(726)),
                ..ball.input_receipt.unwrap()
            }),
            ..ball.clone()
        },
        now,
        &settings.auto_spam.tuning,
    ));
    assert!(terminal_spam_ready(
        &BallTelemetryDto {
            speed: Some(119.92),
            stable_speed: Some(53.28),
            derived_speed: Some(53.28),
            command_speed: Some(119.92),
            closing_speed: Some(96.18),
            distance: Some(1.98),
            time_to_impact_ms: Some(0.0),
            conservative_tti_ms: Some(0.0),
            ..ball.clone()
        },
        now,
        &settings.auto_spam.tuning,
    ));
    for blocked in [
        BallTelemetryDto { from: Some("local".to_string()), ..ball.clone() },
        BallTelemetryDto { local_target: false, ..ball.clone() },
        BallTelemetryDto { cooldown_rescue_available: true, ..ball.clone() },
        BallTelemetryDto {
            conservative_tti_ms: Some(71.0),
            time_to_impact_ms: Some(71.0),
            ..ball.clone()
        },
        BallTelemetryDto {
            input_receipt: Some(InputReceipt {
                completed_at: Some(now - Duration::from_millis(17)),
                ..ball.input_receipt.unwrap()
            }),
            ..ball.clone()
        },
        BallTelemetryDto {
            approach_dot: Some(-0.9),
            closing_speed: Some(-900.0),
            ..ball.clone()
        },
    ] {
        assert!(!terminal_spam_ready(
            &blocked,
            now,
            &settings.auto_spam.tuning,
        ));
    }

}

#[test]
fn terminal_spam_repeats_at_the_configured_rate_until_departure() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 66;
    engine.auto_parry.fired_generation = Some(66);
    engine.auto_parry.block_cooldown_known = true;
    engine.auto_parry.block_cooldown_active = true;
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 300;
    let activity = FeatureActivity {
        auto_parry: true,
        external2_mode: true,
        cooldown_protection: true,
        input_allowed: true,
        ..Default::default()
    };
    let ball = BallTelemetryDto {
        local_player: Some("local".to_string()),
        from: Some("other".to_string()),
        local_alive: true,
        real_ball: true,
        local_target: true,
        snapshot_consistent: true,
        block_cooldown_known: true,
        block_cooldown_active: true,
        cooldown_rescue_available: false,
        reported_velocity_valid: true,
        command_velocity_valid: true,
        speed: Some(926.09),
        stable_speed: Some(876.68),
        derived_speed: Some(876.68),
        command_speed: Some(926.09),
        closing_speed: Some(938.58),
        approach_dot: Some(0.999_999_94),
        distance: Some(93.52),
        time_to_impact_ms: Some(65.59),
        conservative_tti_ms: Some(65.59),
        pass_phase: "outbound_proof".to_string(),
        pass_generation: 66,
        action_sequence: Some(65),
        input_ack_state: "input_acknowledged".to_string(),
        input_receipt: Some(InputReceipt {
            sequence: 65,
            requested: 1,
            sent: 1,
            started_at_ms: 1,
            completed_at_ms: 2,
            completed_at: Some(now - Duration::from_millis(18)),
            dispatch_ms: 0.49,
            permit_us: 2,
            ownership_us: 0,
            send_us: 469,
            partial: false,
        }),
        ..Default::default()
    };

    let first = engine.dispatch_auto_spam(ball, &settings, activity, Some(12.0), now, source_parry_window);
    assert_eq!(first.decision, "terminal_spam");
    assert_eq!(first.action_sequence, Some(65));
    assert_eq!(calls.lock().unwrap().external2_spam, vec![1]);

    let limited = engine.dispatch_auto_spam(
        first,
        &settings,
        activity,
        Some(12.0),
        now + Duration::from_millis(2),
        source_parry_window,
    );
    assert_eq!(calls.lock().unwrap().external2_spam, vec![1]);

    let repeated = engine.dispatch_auto_spam(
        limited,
        &settings,
        activity,
        Some(12.0),
        now + Duration::from_millis(4),
        source_parry_window,
    );
    assert_eq!(repeated.decision, "terminal_spam");
    assert_eq!(repeated.action_sequence, Some(65));
    assert_eq!(calls.lock().unwrap().external2_spam, vec![1, 1]);

    let departed = BallTelemetryDto {
        from: Some("local".to_string()),
        local_target: false,
        ..repeated
    };
    engine.dispatch_auto_spam(
        departed,
        &settings,
        activity,
        Some(12.0),
        now + Duration::from_millis(8),
        source_parry_window,
    );
    assert_eq!(calls.lock().unwrap().external2_spam, vec![1, 1]);

}

#[test]
fn source_parry_counter_expires_after_half_a_second() {

    let start = Instant::now();
    let mut engine = CombatEngine::default();
    engine.record_recent_parries(start, 3, source_parry_window);
    assert_eq!(engine.recent_parries.len(), 3);

    engine.prune_recent_parries(start + Duration::from_millis(499), source_parry_window);
    assert_eq!(engine.recent_parries.len(), 3);
    engine.prune_recent_parries(start + source_parry_window, source_parry_window);
    assert!(engine.recent_parries.is_empty());

}

#[test]
fn acknowledged_outbound_overlap_opens_one_early_standoff_guard() {

    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        local_alive: true,
        real_ball: true,
        local_target: true,
        snapshot_consistent: true,
        block_cooldown_known: true,
        block_cooldown_active: false,
        pass_phase: "outbound_proof".to_string(),
        input_ack_state: "input_acknowledged".to_string(),
        relative_position: Some(crate::shared::math::Vec3 { x: 5.166_229_2, y: -0.084_800_72, z: -2.224_243_2 }),
        command_velocity: Some(crate::shared::math::Vec3 { x: 133.624_79, y: -5.077_068, z: -66.199_34 }),
        command_velocity_valid: true,
        stable_speed: Some(160.550_14),
        closing_speed: Some(178.794_83),
        approach_dot: Some(0.999_937_4),
        distance: Some(5.625_333_3),
        ..Default::default()
    };
    let windows = Some((45.45, 30.3));

    assert!(outbound_overlap_ready(
        &ball,
        Some(27.994_162),
        windows,
        2,
        &settings.auto_spam.tuning,
    ));
    for blocked in [
        BallTelemetryDto { block_cooldown_active: true, ..ball.clone() },
        BallTelemetryDto {
            input_ack_state: "input_unconfirmed".to_string(),
            ..ball.clone()
        },
        BallTelemetryDto { approach_dot: Some(-0.99), ..ball.clone() },
    ] {
        assert!(!outbound_overlap_ready(
            &blocked,
            Some(27.994_162),
            windows,
            2,
            &settings.auto_spam.tuning,
        ));
    }
    assert!(!outbound_overlap_ready(
        &ball,
        Some(31.0),
        windows,
        2,
        &settings.auto_spam.tuning,
    ));

}

#[test]
fn urgent_low_speed_outbound_overlap_opens_before_the_captured_return() {

    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        local_alive: true,
        real_ball: true,
        local_target: false,
        snapshot_consistent: true,
        block_cooldown_known: true,
        block_cooldown_active: false,
        pass_phase: "outbound_proof".to_string(),
        input_ack_state: "input_acknowledged".to_string(),
        relative_position: Some(crate::shared::math::Vec3 { x: -3.606_170_7, y: -0.515_136_7, z: -5.471_695 }),
        command_velocity: Some(crate::shared::math::Vec3 { x: -35.141_193, y: -1.623_209_1, z: -56.642_433 }),
        command_velocity_valid: true,
        speed: Some(66.677_605),
        stable_speed: Some(54.462_498),
        derived_speed: Some(54.462_498),
        command_speed: Some(66.677_605),
        closing_speed: Some(63.120_72),
        approach_dot: Some(0.994_192_6),
        distance: Some(6.573_376_7),
        time_to_impact_ms: Some(24.983_286),
        conservative_tti_ms: Some(24.983_286),
        ..Default::default()
    };
    let windows = Some((45.449_997, 30.3));

    assert!(outbound_overlap_ready(
        &ball,
        Some(11.567_01),
        windows,
        4,
        &settings.auto_spam.tuning,
    ));
    assert!(!outbound_overlap_ready(
        &BallTelemetryDto {
            time_to_impact_ms: Some(90.0),
            conservative_tti_ms: Some(90.0),
            ..ball
        },
        Some(11.567_01),
        windows,
        4,
        &settings.auto_spam.tuning,
    ));

}

#[test]
fn swept_physical_return_opens_before_the_delayed_target_edge() {

    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        local_alive: true,
        real_ball: true,
        local_target: false,
        snapshot_consistent: true,
        clash_ready: true,
        block_cooldown_known: true,
        block_cooldown_active: false,
        pass_phase: "outbound_proof".to_string(),
        input_ack_state: "input_acknowledged".to_string(),
        relative_position: Some(crate::shared::math::Vec3 { x: -1.468_719_5, y: -0.069_469_45, z: -4.165_451 }),
        observed_ball_velocity: Some(crate::shared::math::Vec3 { x: 33.223_79, y: -0.671_084_1, z: 85.134_25 }),
        player_velocity: Some(crate::shared::math::Vec3::default()),
        command_velocity: Some(crate::shared::math::Vec3 { x: -29.172_05, y: -2.381_924_9, z: -87.454_796 }),
        command_velocity_valid: true,
        reported_velocity_valid: true,
        speed: Some(92.222_69),
        stable_speed: Some(91.389_88),
        derived_speed: Some(91.389_88),
        command_speed: Some(92.222_69),
        closing_speed: Some(45.307_934),
        approach_dot: Some(-0.928_199_47),
        distance: Some(4.417_346),
        time_to_impact_ms: Some(0.0),
        conservative_tti_ms: Some(0.0),
        swept_contact: true,
        current_contact: true,
        ..Default::default()
    };
    let windows = Some((45.449_997, 30.3));

    assert!(outbound_overlap_ready(
        &ball,
        Some(14.811_899),
        windows,
        4,
        &settings.auto_spam.tuning,
    ));
    assert!(!outbound_overlap_ready(
        &BallTelemetryDto {
            observed_ball_velocity: ball.command_velocity,
            ..ball
        },
        Some(14.811_899),
        windows,
        4,
        &settings.auto_spam.tuning,
    ));

}

#[test]
fn captured_target_departure_waits_for_the_physical_turn() {

    let settings = AppSettings::default();
    let departure = BallTelemetryDto {
        local_player: Some("7IAN_DDANGKONG".to_string()),
        from: Some("7IAN_DDANGKONG".to_string()),
        local_alive: true,
        real_ball: true,
        local_target: false,
        snapshot_consistent: true,
        block_cooldown_known: true,
        block_cooldown_active: false,
        pass_phase: "committed".to_string(),
        relative_position: Some(crate::shared::math::Vec3 { x: -6.691_864, y: -1.499_425_9, z: -4.936_048_5 }),
        command_velocity: Some(crate::shared::math::Vec3 { x: 14.882_627, y: -51.010_01, z: 0.129_754_22 }),
        command_velocity_valid: true,
        speed: Some(53.055_72),
        stable_speed: Some(51.405_08),
        derived_speed: Some(51.405_08),
        command_speed: Some(53.055_72),
        closing_speed: Some(53.606_91),
        approach_dot: Some(0.998_820_66),
        distance: Some(8.449_491),
        time_to_impact_ms: Some(66.269_775),
        conservative_tti_ms: Some(66.269_775),
        input_ack_state: "input_acknowledged".to_string(),
        ..Default::default()
    };
    let windows = Some((45.45, 30.3));

    assert!(!outbound_overlap_ready(
        &departure,
        Some(0.302_044_5),
        windows,
        3,
        &settings.auto_spam.tuning,
    ));

    let physical_return = BallTelemetryDto {
        relative_position: Some(crate::shared::math::Vec3 { x: 1.084_045_4, y: -0.044_113_16, z: -1.876_245_5 }),
        observed_ball_velocity: Some(crate::shared::math::Vec3 { x: -74.738_464, y: 0.567_998_4, z: 128.563_02 }),
        player_velocity: Some(crate::shared::math::Vec3::default()),
        command_velocity: Some(crate::shared::math::Vec3 { x: 12.135_001, y: -1.807_140_8, z: -18.430_05 }),
        reported_velocity_valid: true,
        speed: Some(22.140_253),
        stable_speed: Some(148.709_82),
        derived_speed: Some(148.709_82),
        command_speed: Some(22.140_253),
        closing_speed: Some(148.709_82),
        approach_dot: Some(0.957_613_5),
        distance: Some(2.167_348_1),
        time_to_impact_ms: Some(0.0),
        conservative_tti_ms: Some(0.0),
        swept_contact: true,
        pass_phase: "outbound_proof".to_string(),
        outbound_motion_seen: true,
        input_ack_state: "input_recovery_cancelled".to_string(),
        ..departure.clone()
    };
    assert!(outbound_overlap_ready(
        &physical_return,
        Some(0.302_043),
        windows,
        3,
        &settings.auto_spam.tuning,
    ));

    for blocked in [
        BallTelemetryDto { from: Some("other".to_string()), ..physical_return.clone() },
        BallTelemetryDto { outbound_motion_seen: false, ..physical_return.clone() },
        BallTelemetryDto { block_cooldown_active: true, ..physical_return.clone() },
        BallTelemetryDto {
            observed_ball_velocity: physical_return.command_velocity,
            approach_dot: Some(-0.95),
            closing_speed: Some(0.0),
            ..physical_return.clone()
        },
    ] {
        assert!(!outbound_overlap_ready(
            &blocked,
            Some(0.302_043),
            windows,
            3,
            &settings.auto_spam.tuning,
        ));
    }

}
use super::*;

#[test]
fn fixed_cps_spam_ignores_ack_and_cooldown_but_stops_on_target_loss() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.state.cursor_target_distance = Some(1.0);
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let mut ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        block_cooldown_active: true,
        distance: Some(1.0),
        input_ack_state: "input_acknowledged".to_string(),
        pass_generation: 1,
        ..Default::default()
    };
    for ms in 0..=1_000 {

        engine.dispatch_cps_spam(
            ball.clone(),
            &settings,
            activity,
            now + Duration::from_millis(ms),
            source_parry_window,
        );
        assert_eq!(
            calls.lock().unwrap().external2_spam.len(),
            (ms / 10 + 1) as usize
        );

    }
    ball.local_target = false;
    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now + Duration::from_secs(2), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 101);
    ball.local_target = true;
    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now + Duration::from_secs(3), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 102);
    settings.auto_spam.rps = 50;
    for ms in 0..=1_000 {
        engine.dispatch_cps_spam(
            ball.clone(),
            &settings,
            activity,
            now + Duration::from_secs(4) + Duration::from_millis(ms),
            source_parry_window,
        );
    }
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 152);
    assert!(
        calls
            .lock()
            .unwrap()
            .external2_spam
            .iter()
            .all(|&count| count == 1)
    );

}

#[test]
fn cps_spam_tracks_its_first_input_until_the_physical_response() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 7;
    engine.state.cursor_target_distance = Some(1.0);
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let mut ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(17.0),
        pass_generation: 7,
        action_sequence: Some(99),
        ..Default::default()
    };
    let old = engine.dispatch_single(CombatOwner::AutoParry, ParryType::Keyboard, 70, true);
    let SingleDispatchOutcome::Submitted(receipt) = old else {
        panic!("expected the earlier primary receipt");
    };
    engine.auto_parry.last_input_receipt = Some(receipt);
    ball.input_receipt = Some(receipt);
    for ms in [0, 10, 20] {

        ball =
            engine.dispatch_cps_spam(ball, &settings, activity, now + Duration::from_millis(ms), source_parry_window);
        assert_eq!(engine.auto_parry.input_ack_state.as_str(), "input_unconfirmed");
        assert_eq!(engine.auto_parry.last_action_at, Some(now));
        assert_eq!(engine.auto_parry.last_action_sequence, Some(1));
        assert_eq!(ball.action_sequence, Some(1));
        assert!(ball.input_receipt.is_none());
        assert!(engine.auto_parry.last_input_receipt.is_none());
        assert_eq!(ball.input_ack_reason, "awaiting_spam_physical_evidence");

    }
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 3);
    assert_eq!(engine.auto_parry.committed_distance, Some(17.0));

}

#[test]
fn cursor_target_switch_and_parry_handoff_keep_the_press_period() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.state.cursor_target_distance = Some(1.0);
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(1.0),
        ..Default::default()
    };
    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now, source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    engine.auto_spam.pause();
    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now + Duration::from_millis(1), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    let held = engine.dispatch_owner(
        ball.clone(),
        CombatOwner::AutoParry,
        None,
        false,
        true,
        source_parry_window,
        &settings,
        activity,
        None,
        now + Duration::from_millis(2),
    );
    assert_eq!(held.decision, "spam_handoff_wait");
    assert_eq!(calls.lock().unwrap().external2_single, 0);
    engine.dispatch_cps_spam(ball, &settings, activity, now + Duration::from_millis(10), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 2);

}

#[test]
fn cursor_preparry_fires_once_before_the_target_edge_then_keeps_cadence() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.set_cursor_target(
        1,
        11,
        Some(crate::games::bladeball::target::CursorTarget {
            player_address: 2,
            character_address: 22,
            generation: 1,
            name: "opponent".into(),
            position: None,
            projected: true,
            screen: crate::shared::math::Vec2::default(),
            cursor: crate::shared::math::Vec2::default(),
            view_center: crate::shared::math::Vec2::default(),
            screen_distance: 0.0,
            sampled_at_ms: 1,
        }),
    );
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    engine.auto_parry.pass_generation = 4;
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let base = BallTelemetryDto {
        ball_id: Some("ball".into()),
        local_player: Some("local".into()),
        local_alive: true,
        real_ball: true,
        snapshot_consistent: true,
        pass_generation: 4,
        ..Default::default()
    };
    let mut local = BallTelemetryDto {
        target: Some("local".into()),
        local_target: true,
        ..base.clone()
    };
    assert!(
        !engine
            .cursor_spam(&mut local, Some(8.0), &settings, now)
            .ready
    );

    let mut outbound = BallTelemetryDto {
        target: Some("opponent".into()),
        from: Some("local".into()),
        pass_phase: "outbound_proof".into(),
        reported_velocity_valid: true,
        observation_age_ms: Some(0.0),
        distance: Some(20.0),
        relative_position: Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 }),
        observed_ball_velocity: Some(crate::shared::math::Vec3 { x: 300.0, y: 0.0, z: 0.0 }),
        closing_speed: Some(-300.0),
        ..base.clone()
    };
    assert!(
        !engine
            .cursor_spam(
                &mut outbound,
                Some(8.0),
                &settings,
                now + Duration::from_millis(5)
            )
            .ready
    );

    let mut predicted = BallTelemetryDto {
        pass_phase: "armed".into(),
        observed_ball_velocity: Some(crate::shared::math::Vec3 { x: -1_000.0, y: 0.0, z: 0.0 }),
        closing_speed: Some(1_000.0),
        stable_speed: Some(1_000.0),
        approach_dot: Some(1.0),
        swept_contact: true,
        predicted_miss: Some(0.0),
        conservative_tti_ms: Some(24.0),
        required_lead_ms: Some(36.0),
        ..outbound
    };
    let decision = engine.cursor_spam(&mut predicted, Some(8.0), &settings, now + Duration::from_millis(6));
    assert!(decision.ready);
    assert!(decision.predictive_return);
    assert_eq!(decision.reason, "cursor_preparry");
    assert!(!predicted.local_target);

    let sent = engine.dispatch_cps_spam(
        predicted.clone(),
        &settings,
        activity,
        now + Duration::from_millis(6),
        source_parry_window,
    );
    assert_eq!(sent.decision, "cursor_preparry");
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    assert!(engine.cursor_clash.turn_handled(&predicted));
    assert_eq!(engine.auto_parry.fired_generation, Some(4));
    assert!(engine.auto_parry.hold_predictive_return(
        false,
        None,
        now + Duration::from_micros(6_500),
    ));
    assert!(
        engine
            .auto_parry
            .hold_predictive_return(true, None, now + Duration::from_millis(7),)
    );
    assert_eq!(engine.auto_parry.pass_generation, 4);
    assert_eq!(engine.auto_parry.fired_generation, Some(4));

    let mut target_edge = BallTelemetryDto {
        target: Some("local".into()),
        local_target: true,
        ..predicted
    };
    assert!(
        engine
            .cursor_spam(
                &mut target_edge,
                Some(8.0),
                &settings,
                now + Duration::from_millis(7)
            )
            .ready
    );
    engine.dispatch_cps_spam(
        target_edge.clone(),
        &settings,
        activity,
        now + Duration::from_millis(7),
        source_parry_window,
    );
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    engine.dispatch_cps_spam(target_edge, &settings, activity, now + Duration::from_millis(16), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 2);

}

#[test]
fn preparry_after_departure_owns_a_new_generation_even_when_input_is_busy() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls { partial_events: Some(0), ..Default::default() }));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.auto_parry.pass_generation = 94;
    engine.state.cursor_target_distance = Some(1.0);
    let mut ball = BallTelemetryDto {
        ball_id: Some("ball".into()),
        local_player: Some("local".into()),
        from: Some("local".into()),
        target: Some("opponent".into()),
        real_ball: true,
        local_alive: true,
        predictive_return: true,
        snapshot_consistent: true,
        distance: Some(3.590_735),
        pass_generation: 94,
        ..Default::default()
    };
    engine.auto_parry.record_spam_parry(&mut ball, 159, 70, now);
    engine.auto_parry.cancel_pending();
    engine.auto_parry.sync_command_pass(
        crate::shared::math::Vec3 { x: 6.4, y: 0.0, z: 0.0 },
        Some(crate::shared::math::Vec3 { x: 60.0, y: 0.0, z: 0.0 }),
        false,
    );
    engine.auto_parry.outbound_motion_seen = true;
    assert_eq!(engine.auto_parry.pass_phase.as_str(), "outbound_proof");
    engine.cursor_clash.force_predicted("ball");
    // cursor_spam publishes the new prediction after the previous input's telemetry.
    ball.predictive_return = true;
    engine.auto_parry.predictive_return = true;
    assert_eq!(auto_parry_target_guard(&ball), None);
    let settings = AppSettings::default();
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let unsent = engine.dispatch_cps_spam(ball, &settings, activity, now, source_parry_window);
    assert_eq!(unsent.pass_generation, 95);
    assert_eq!(engine.auto_parry.fired_generation, None);
    assert_eq!(engine.auto_spam.last_tick, None);
    calls.lock().unwrap().partial_events = None;
    let sent =
        engine.dispatch_cps_spam(unsent, &settings, activity, now + Duration::from_millis(1), source_parry_window);
    assert_eq!(sent.pass_generation, 95);
    assert_eq!(engine.auto_parry.fired_generation, Some(95));
    assert_eq!(engine.auto_parry.input_ack_state.as_str(), "input_unconfirmed");
    assert_ne!(sent.action_sequence, Some(159));
    assert!(engine.auto_parry.hold_predictive_return(true, None, now + Duration::from_millis(2)));
    assert_eq!(engine.auto_parry.pass_generation, 95);
    assert_eq!(engine.auto_parry.input_ack_state.as_str(), "input_unconfirmed");
    assert_eq!(calls.lock().unwrap().external2_single, 0);

}

#[test]
fn incomplete_preparry_does_not_consume_the_turn_or_scheduler_slot() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls { partial_events: Some(0), ..Default::default() }));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.cursor_clash.force_predicted("ball");
    engine.state.cursor_target_distance = Some(1.0);
    let settings = AppSettings::default();
    engine.auto_parry.pass_generation = 8;
    let ball = BallTelemetryDto {
        ball_id: Some("ball".into()),
        real_ball: true,
        local_alive: true,
        predictive_return: true,
        snapshot_consistent: true,
        distance: Some(1.0),
        pass_generation: 8,
        ..Default::default()
    };
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };

    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now, source_parry_window);
    assert!(!engine.cursor_clash.turn_handled(&ball));
    assert_eq!(engine.auto_spam.last_tick, None);

    calls.lock().unwrap().partial_events = None;
    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now + Duration::from_millis(1), source_parry_window);
    assert!(engine.cursor_clash.turn_handled(&ball));
    assert_eq!(engine.auto_parry.fired_generation, Some(8));

}

#[test]
fn preparry_fires_before_a_future_cps_slot_then_spam_resumes_at_the_selected_rate() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.cursor_clash.force_predicted_deadline("ball", now, 15.0);
    engine.state.cursor_target_distance = Some(1.0);
    engine.auto_spam.rate = 100;
    engine.auto_spam.last_tick = Some(now);
    engine.auto_parry.pass_generation = 9;
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    let ball = BallTelemetryDto {
        ball_id: Some("ball".into()),
        real_ball: true,
        local_alive: true,
        predictive_return: true,
        snapshot_consistent: true,
        distance: Some(1.0),
        pass_generation: 9,
        ..Default::default()
    };
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };

    let sent = engine.dispatch_cps_spam(
        ball.clone(),
        &settings,
        activity,
        now + Duration::from_millis(1),
        source_parry_window,
    );
    assert_eq!(sent.decision, "cursor_preparry");
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    assert!(engine.cursor_clash.turn_handled(&ball));
    assert!(engine.cursor_clash.deadline_advanced());

    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now + Duration::from_millis(10), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    engine.dispatch_cps_spam(ball, &settings, activity, now + Duration::from_millis(11), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 2);

}

#[test]
fn preparry_owns_a_due_cps_slot_without_a_second_input_on_the_same_update() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.cursor_clash.force_predicted_deadline("ball", now, 15.0);
    engine.state.cursor_target_distance = Some(1.0);
    engine.auto_spam.rate = 100;
    engine.auto_spam.last_tick = Some(now);
    engine.auto_parry.pass_generation = 9;
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    let ball = BallTelemetryDto {
        ball_id: Some("ball".into()),
        real_ball: true,
        local_alive: true,
        predictive_return: true,
        snapshot_consistent: true,
        distance: Some(1.0),
        pass_generation: 9,
        ..Default::default()
    };
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let at = now + Duration::from_millis(10);
    let sent = engine.dispatch_cps_spam(ball.clone(), &settings, activity, at, source_parry_window);
    assert_eq!(sent.decision, "cursor_preparry");
    assert!(!engine.cursor_clash.deadline_advanced());
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    engine.dispatch_cps_spam(ball.clone(), &settings, activity, at, source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    engine.dispatch_cps_spam(ball, &settings, activity, at + Duration::from_millis(10), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 2);

}

#[test]
fn preparry_advances_once_when_the_next_cps_slot_misses_the_deadline() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    engine.cursor_clash.force_predicted_deadline("ball", now, 4.0);
    engine.state.cursor_target_distance = Some(1.0);
    engine.auto_spam.rate = 100;
    engine.auto_spam.last_tick = Some(now);
    engine.auto_parry.pass_generation = 10;
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    let ball = BallTelemetryDto {
        ball_id: Some("ball".into()),
        real_ball: true,
        local_alive: true,
        predictive_return: true,
        snapshot_consistent: true,
        distance: Some(1.0),
        pass_generation: 10,
        ..Default::default()
    };
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };

    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now + Duration::from_millis(1), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);
    assert!(engine.cursor_clash.deadline_advanced());

    engine.dispatch_cps_spam(ball.clone(), &settings, activity, now + Duration::from_millis(2), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 1);

    engine.dispatch_cps_spam(ball, &settings, activity, now + Duration::from_millis(11), source_parry_window);
    assert_eq!(calls.lock().unwrap().external2_spam.len(), 2);

}

#[test]
fn a_previous_pass_spam_input_cannot_delay_a_new_pass_parry() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    let settings = AppSettings::default();
    engine.auto_rate.record(now, 1);
    engine.last_auto_spam_pass = Some((engine.auto_parry.ball_generation, 4));

    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        pass_generation: 5,
        pass_phase: "armed".into(),
        ..Default::default()
    };
    engine.auto_parry.queue_intent(ball.clone());
    let result = engine.dispatch_owner(
        ball,
        CombatOwner::AutoParry,
        None,
        false,
        true,
        source_parry_window,
        &settings,
        FeatureActivity {
            auto_parry: true,
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        },
        None,
        now + Duration::from_millis(1),
    );

    assert_ne!(result.decision, "spam_handoff_wait");

}

#[test]
fn different_ball_spam_cannot_delay_a_same_numbered_pass_parry() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine =
        CombatEngine::with_input(Box::new(FakeInput { calls: calls.clone() }), AutoParryEngine::default(), now);
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 10;
    engine.auto_parry.sync_ball(0x1000, now);
    let first_pass = engine.auto_parry.pass_generation;
    let first_ball_generation = engine.auto_parry.ball_generation;
    assert!(engine.dispatch_spam(CombatOwner::AutoSpam, 1, ParryType::Keyboard, settings.auto_parry.game_parry_key,
        true, first_pass, now, source_parry_window).is_some());
    engine.auto_parry.sync_ball(0x2000, now + Duration::from_millis(1));
    assert_eq!(engine.auto_parry.pass_generation, first_pass);
    assert_ne!(engine.auto_parry.ball_generation, first_ball_generation);
    let ball = BallTelemetryDto {
        ball_id: Some("0000000000002000".into()),
        target: Some("local".into()),
        local_player: Some("local".into()),
        from: Some("opponent".into()),
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        pass_generation: first_pass,
        pass_phase: "armed".into(),
        target_state: "incoming".into(),
        would_fire: true,
        closing_speed: Some(400.0),
        ..Default::default()
    };
    let ready = engine.auto_parry.queue_intent(ball);
    let result = engine.dispatch_owner(
        ready,
        CombatOwner::AutoParry,
        None,
        false,
        true,
        source_parry_window,
        &settings,
        FeatureActivity {
            auto_parry: true,
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        },
        None,
        now + Duration::from_millis(1),
    );
    assert_ne!(result.decision, "spam_handoff_wait");
    assert_eq!(calls.lock().unwrap().external2_single, 1);
    assert!(result.input_receipt.is_some_and(|receipt| receipt.sent > 0 && !receipt.partial));

}

#[test]
fn different_ball_spam_cannot_mark_a_same_numbered_pass_departing() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::with_input(Box::new(FakeInput { calls }), AutoParryEngine::default(), now);
    engine.auto_parry.sync_ball(0x1000, now);
    let first_pass = engine.auto_parry.pass_generation;
    let first_ball_generation = engine.auto_parry.ball_generation;
    assert!(engine.dispatch_spam(CombatOwner::AutoSpam, 1, ParryType::Keyboard, 0x46, true, first_pass, now, source_parry_window).is_some());
    let ball = BallTelemetryDto {
        pass_generation: first_pass,
        relative_position: Some(crate::shared::math::Vec3 { x: 12.0, y: 0.0, z: 0.0 }),
        observed_ball_velocity: Some(crate::shared::math::Vec3 { x: 200.0, y: 0.0, z: 0.0 }),
        distance: Some(12.0),
        pass_min_distance: Some(10.0),
        ..Default::default()
    };
    assert!(engine.spam_departing(&ball));
    engine.auto_parry.sync_ball(0x2000, now + Duration::from_millis(1));
    assert_eq!(engine.auto_parry.pass_generation, first_pass);
    assert_ne!(engine.auto_parry.ball_generation, first_ball_generation);
    assert!(!engine.spam_departing(&ball));

}

#[test]
fn unsent_spam_retries_without_spending_its_rate_slot() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        input: InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now),
        ..Default::default()
    };
    engine.state.cursor_target_distance = Some(1.0);
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    let activity = FeatureActivity {
        input_allowed: true,
        external2_mode: true,
        ..Default::default()
    };
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(1.0),
        ..Default::default()
    };
    for (ms, busy, attempts) in [
        (0, true, 1),
        (1, false, 2),
        (2, false, 2),
        (10, false, 2),
        (11, true, 3),
        (12, false, 4),
        (13, false, 4),
        (20, false, 4),
        (21, false, 5),
    ] {

        calls.lock().unwrap().partial_events = busy.then_some(0);
        engine.dispatch_cps_spam(
            ball.clone(),
            &settings,
            activity,
            now + Duration::from_millis(ms),
            source_parry_window,
        );
        assert_eq!(
            calls.lock().unwrap().external2_spam.len(),
            attempts,
            "at {ms} ms"
        );

    }
    assert!(
        calls
            .lock()
            .unwrap()
            .external2_spam
            .iter()
            .all(|count| *count == 1)
    );

}

#[test]
fn refine_normal_spam_retries_an_unsent_pulse_on_the_next_update() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls { partial_events: Some(0), ..Default::default() }));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 100;
    engine.auto_spam.tick(true, 100, now);
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        ..Default::default()
    };
    let activity = FeatureActivity { input_allowed: true, ..Default::default() };
    for (elapsed, busy, attempts) in [(10, true, 1), (11, false, 2), (12, false, 2)] {

        calls.lock().unwrap().partial_events = busy.then_some(0);
        engine.dispatch_owner(
            ball.clone(),
            CombatOwner::AutoSpam,
            None,
            false,
            false,
            source_parry_window,
            &settings,
            activity,
            Some(4.0),
            now + Duration::from_millis(elapsed),
        );
        assert_eq!(
            calls.lock().unwrap().spam.len(),
            attempts,
            "at {elapsed} ms"
        );

    }

}

#[test]
fn cursor_cps_keeps_the_normalized_device_and_does_not_duplicate_a_recent_parry() {

    for requested_device in [ParryType::Keyboard, ParryType::Mouse] {

        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine::default();
        engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
        engine.state.cursor_target_distance = Some(1.0);
        let mut settings = AppSettings::default();
        settings.auto_spam.rps = 100;
        settings.auto_spam.parry_type = requested_device;
        settings.auto_spam.apply(Default::default()).unwrap();
        let device = settings.auto_spam.parry_type;
        assert_eq!(device, ParryType::Keyboard);
        let activity = FeatureActivity {
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        };
        let ball = BallTelemetryDto {
            real_ball: true,
            local_alive: true,
            local_target: true,
            snapshot_consistent: true,
            distance: Some(1.0),
            input_receipt: Some(InputReceipt {
                sequence: 1,
                requested: 2,
                sent: 2,
                started_at_ms: 0,
                completed_at_ms: 0,
                completed_at: Some(now),
                dispatch_ms: 0.0,
                permit_us: 0,
                ownership_us: 0,
                send_us: 0,
                partial: false,
            }),
            ..Default::default()
        };
        for ms in 0..=1000 {

            engine.dispatch_cps_spam(
                ball.clone(),
                &settings,
                activity,
                now + Duration::from_millis(ms),
                source_parry_window,
            );
            assert_eq!(
                calls.lock().unwrap().external2_spam.len(),
                (ms / 10) as usize
            );

        }
        let calls = calls.lock().unwrap();
        assert_eq!(calls.external2_single, 0);
        assert!(calls.external2_spam.iter().all(|pulses| *pulses == 1));
        assert!(
            calls
                .external2_spam_types
                .iter()
                .all(|actual| *actual == device)
        );

    }

}

#[test]
fn cps_spam_requires_contact_on_entry_without_throttling_an_active_burst() {

    let settings = AppSettings::default();
    let mut engine = CombatEngine::default();
    engine.auto_parry.block_cooldown_known = true;
    let ball = BallTelemetryDto {
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        pass_phase: "armed".to_string(),
        decision: "awaiting_physical_turn".to_string(),
        distance: Some(20.317),
        speed: Some(138.873),
        conservative_tti_ms: Some(104.677),
        block_cooldown_active: true,
        ..Default::default()
    };
    let mut decision = SourceSpamDecision { ready: true, reason: "ready", ..Default::default() };
    engine.spam_turn(&mut decision, &ball, Some(25.0), &settings);
    assert!(!decision.ready);
    assert_eq!(decision.reason, "spam_waiting_for_contact");

    engine.state.owner = CombatOwner::AutoSpam;
    decision.ready = true;
    decision.reason = "ready";
    engine.spam_turn(&mut decision, &ball, Some(25.0), &settings);
    assert!(decision.ready);

    decision.ready = false;
    decision.reason = "wrong_target";
    engine.spam_turn(&mut decision, &ball, Some(25.0), &settings);
    assert!(!decision.ready);

}

#[test]
fn spam_pauses_on_physical_departure_despite_stale_inbound_estimate() {

    let mut engine = CombatEngine::default();
    engine.last_auto_spam_pass = Some((engine.auto_parry.ball_generation, 284));
    let mut ball = BallTelemetryDto {
        pass_generation: 284,
        local_target: true,
        distance: Some(12.33),
        pass_min_distance: Some(10.37),
        closing_speed: Some(241.0),
        relative_position: Some(crate::shared::math::Vec3 { x: 12.33, y: 0.0, z: 0.0 }),
        observed_ball_velocity: Some(crate::shared::math::Vec3 { x: 218.5, y: 0.0, z: 0.0 }),
        ..Default::default()
    };
    assert!(engine.spam_departing(&ball));
    ball.observed_ball_velocity.as_mut().unwrap().x = -218.5;
    assert!(!engine.spam_departing(&ball));
    ball.observed_ball_velocity.as_mut().unwrap().x = 218.5;
    ball.distance = Some(10.69);
    assert!(!engine.spam_departing(&ball));
    ball.distance = Some(12.33);
    ball.player_velocity = ball.observed_ball_velocity;
    assert!(!engine.spam_departing(&ball));
    ball.player_velocity = None;
    ball.pass_generation = 285;
    assert!(!engine.spam_departing(&ball));

}
