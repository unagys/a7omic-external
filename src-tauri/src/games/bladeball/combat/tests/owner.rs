use crate::shared::math::Vec3;

#[test]
fn arbiter_uses_priority_and_falls_through_inactive_intents() {
    assert_eq!(
        choose_owner(true, true, true, true, true),
        CombatOwner::ManualSpam
    );
    assert_eq!(
        choose_owner(false, true, true, true, true),
        CombatOwner::AutoSpam
    );
    assert_eq!(
        choose_owner(false, false, true, true, true),
        CombatOwner::AbilityTriggerbot
    );
    assert_eq!(
        choose_owner(false, false, false, true, true),
        CombatOwner::Triggerbot
    );
    assert_eq!(
        choose_owner(false, false, false, false, true),
        CombatOwner::AutoParry
    );
    assert_eq!(
        choose_owner(false, true, false, false, true),
        CombatOwner::AutoSpam
    );
    assert_eq!(
        choose_owner(false, true, false, false, false),
        CombatOwner::AutoSpam
    );
    assert_eq!(
        choose_owner(false, false, false, false, false),
        CombatOwner::None
    );
}

#[test]
fn passive_triggerbot_never_blocks_an_auto_parry_deadline() {
    assert!(!triggerbot_can_override_auto_parry(false, true, true));
    assert!(!triggerbot_can_override_auto_parry(true, false, true));
    assert!(!triggerbot_can_override_auto_parry(true, true, false));
    assert!(triggerbot_can_override_auto_parry(true, true, true));
}

#[test]
fn automatic_target_guard_requires_a_real_local_consistent_ball() {
    let valid = BallTelemetryDto {
        real_ball: true,
        local_target: true,
        snapshot_consistent: true,
        ..Default::default()
    };

    assert_eq!(automatic_target_guard(&valid), None);
    assert_eq!(
        automatic_target_guard(&BallTelemetryDto {
            real_ball: false,
            ..valid.clone()
        }),
        Some("no_real_ball")
    );
    assert_eq!(
        automatic_target_guard(&BallTelemetryDto {
            local_target: false,
            ..valid.clone()
        }),
        Some("wrong_target")
    );
    assert_eq!(
        automatic_target_guard(&BallTelemetryDto {
            snapshot_consistent: false,
            ..valid
        }),
        Some("replication_transition")
    );
}

#[test]
fn non_target_real_ball_cannot_dispatch_any_automatic_input() {
    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine {
        input: InputDispatcher::with_sink(
            Box::new(FakeInput {
                calls: Arc::clone(&calls),
            }),
            now,
        ),
        ..Default::default()
    };
    let settings = AppSettings::default();
    let ball = BallTelemetryDto {
        real_ball: true,
        local_target: false,
        local_alive: true,
        snapshot_consistent: true,
        pass_generation: 3,
        pass_phase: "armed".to_string(),
        ..Default::default()
    };
    engine.auto_parry.queue_intent(ball.clone());

    let parry = engine.dispatch_owner(
        ball.clone(),
        CombatOwner::AutoParry,
        None,
        false,
        true,
        Duration::from_millis(500),
        &settings,
        FeatureActivity {
            auto_parry: true,
            external2_mode: true,
            ..Default::default()
        },
        None,
        now,
    );
    let _spam = engine.dispatch_owner(
        ball,
        CombatOwner::AutoSpam,
        None,
        true,
        true,
        Duration::from_millis(500),
        &settings,
        FeatureActivity {
            external2_mode: true,
            ..Default::default()
        },
        None,
        now,
    );
    let calls = calls.lock().unwrap();

    assert_eq!(parry.decision, "wrong_target");
    assert_eq!(calls.single, 0);
    assert_eq!(calls.external2_single, 0);
    assert!(calls.spam.is_empty());
    assert!(calls.external2_spam.is_empty());
}

#[test]
fn external_auto_spam_preserves_the_user_selected_rate() {
    assert_eq!(external_auto_spam_rps(30), 30);
    assert_eq!(external_auto_spam_rps(300), 300);
}

#[test]
fn ability_triggerbot_always_dispatches_keyboard_q() {
    assert_eq!(ability_trigger_input(), (ParryType::Keyboard, 0x51));
}

#[test]
fn anti_phantom_response_is_one_shot_and_teleport_requires_a_real_ball() {
    let mut engine = CombatEngine::default();
    let marker_only = BallTelemetryDto {
        phantom_active: true,
        local_alive: true,
        ..Default::default()
    };

    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::Teleport, &marker_only, true),
        None
    );
    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::UseAbility, &marker_only, true,),
        Some(AntiPhantomMode::UseAbility)
    );
    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::UseAbility, &marker_only, true,),
        None
    );
    assert_eq!(
        engine.next_anti_phantom(
            true,
            AntiPhantomMode::UseAbility,
            &BallTelemetryDto::default(),
            true,
        ),
        None
    );
    let real_ball = BallTelemetryDto {
        phantom_active: true,
        local_alive: true,
        real_ball: true,
        position: Some(Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        }),
        ..Default::default()
    };
    assert_eq!(
        engine.next_anti_phantom(true, AntiPhantomMode::Teleport, &real_ball, true),
        Some(AntiPhantomMode::Teleport)
    );
}

#[test]
fn manual_spam_starts_immediately_refreshes_cps_and_never_catches_up() {
    let now = Instant::now();
    let mut manual = ManualPulseAccumulator::default();

    assert_eq!(manual.tick(true, 1_000, now), 1);
    assert_eq!(
        manual.tick(true, 1_000, now + Duration::from_micros(500)),
        0
    );
    assert_eq!(manual.tick(true, 1_000, now + Duration::from_millis(1)), 1);
    assert_eq!(
        manual.tick(true, 1_000, now + Duration::from_millis(100)),
        1
    );
    assert_eq!(manual.tick(true, 10, now + Duration::from_millis(500)), 1);
    assert_eq!(manual.tick(true, 10, now + Duration::from_millis(550)), 0);
    assert_eq!(manual.tick(true, 10, now + Duration::from_millis(600)), 1);
    assert_eq!(manual.tick(false, 10, now + Duration::from_millis(601)), 0);
    assert_eq!(manual.tick(true, 10, now + Duration::from_millis(602)), 1);
}

#[test]
fn auto_spam_cannot_double_the_auto_parry_generation() {
    let rescue = ClashRescue {
        generation: Some(9),
        ..Default::default()
    };

    assert!(same_generation_spam_blocked(rescue, 9));
    assert!(!same_generation_spam_blocked(rescue, 10));
}

#[test]
fn auto_parry_reserves_the_first_local_inbound_pass() {
    let armed = BallTelemetryDto {
        local_target: true,
        local_alive: true,
        real_ball: true,
        snapshot_consistent: true,
        closing_speed: Some(120.0),
        pass_phase: "armed".to_string(),
        ..Default::default()
    };
    let committed = BallTelemetryDto {
        local_target: true,
        local_alive: true,
        real_ball: true,
        snapshot_consistent: true,
        closing_speed: Some(120.0),
        pass_phase: "committed".to_string(),
        ..Default::default()
    };
    let outbound = BallTelemetryDto {
        closing_speed: Some(-120.0),
        pass_phase: "outbound_proof".to_string(),
        ..committed.clone()
    };
    let delayed_target = BallTelemetryDto {
        local_target: false,
        ..committed.clone()
    };
    let cooldown = BallTelemetryDto {
        block_cooldown_active: true,
        ..committed.clone()
    };

    assert!(!auto_spam_can_own(true, &armed));
    assert!(auto_spam_can_own(true, &committed));
    assert!(!auto_spam_can_own(true, &outbound));
    assert!(!auto_spam_can_own(true, &delayed_target));
    assert!(!auto_spam_can_own(true, &cooldown));
    assert!(auto_spam_can_own(false, &armed));
}

#[test]
fn auto_spam_waits_for_the_auto_parry_commit_window() {
    let now = Instant::now();
    let ball = BallTelemetryDto {
        local_target: true,
        pass_generation: 9,
        pass_phase: "committed".to_string(),
        ..Default::default()
    };
    let rescue = ClashRescue {
        generation: Some(9),
        action_at: Some(now),
        seeded: true,
        completed_generation: None,
    };

    assert!(!post_parry_spam_ready(
        true,
        &ball,
        rescue,
        false,
        now + Duration::from_millis(17),
    ));
    assert!(post_parry_spam_ready(
        true,
        &ball,
        rescue,
        false,
        now + Duration::from_millis(18),
    ));
    assert!(post_parry_spam_ready(
        true,
        &ball,
        rescue,
        true,
        now + Duration::from_millis(18),
    ));
    assert!(!post_parry_spam_ready(
        true,
        &BallTelemetryDto {
            local_target: false,
            ..ball.clone()
        },
        rescue,
        true,
        now + Duration::from_millis(19),
    ));
    assert!(!post_parry_spam_ready(
        true,
        &ball,
        ClashRescue {
            seeded: false,
            ..rescue
        },
        false,
        now + Duration::from_millis(100),
    ));
}
use super::*;
