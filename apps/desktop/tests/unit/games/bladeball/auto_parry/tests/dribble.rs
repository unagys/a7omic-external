use super::*;

fn point(x: f32) -> Vec3 {

    Vec3 { x, y: 0.0, z: 0.0 }

}

fn scope(generation: u64) -> DribbleScope {

    DribbleScope {
        local_model: 0x1000,
        ball_address: 0x2000,
        ball_generation: generation,
    }

}

fn observation<'a>(
    scope: DribbleScope,
    observed_at: Instant,
    ball_x: f32,
    local_x: f32,
    target: Option<&'a str>,
    local_target: bool,
) -> DribbleObservation<'a> {

    DribbleObservation {
        scope,
        observed_at,
        ball_position: point(ball_x),
        measured_velocity: None,
        local_position: point(local_x),
        target,
        local_target,
        snapshot_consistent: true,
        partial_read: false,
        discontinuity: false,
        input_allowed: true,
        ability_key_down: false,
        ability_state_known: true,
        ability_ready: true,
        ability_active: false,
        ability_name: Some("Dribble"),
    }

}

fn protect_config() -> DribbleConfig {

    DribbleConfig {
        support_mode: DribbleSupportMode::HeuristicOnly,
        ..Default::default()
    }

}

#[test]
fn repeated_poll_does_not_create_motion_evidence() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(1);
    let first = reducer.update(observation(scope, start, 10.0, 0.0, Some("enemy"), false), DribbleConfig::default());
    let repeated = reducer.update(
        observation(scope, start + Duration::from_millis(10), 10.0, 0.0, Some("enemy"), false),
        DribbleConfig::default(),
    );
    let moved = reducer.update(
        observation(scope, start + Duration::from_millis(20), 12.0, 0.0, Some("enemy"), false),
        DribbleConfig::default(),
    );

    assert_eq!(first.observation_revision, 1);
    assert_eq!(repeated.observation_revision, 1);
    assert_eq!(repeated.reason_code, "repeated_sample");
    assert_eq!(repeated.motion_phase, DribbleMotionPhase::Unknown);
    assert_eq!(moved.observation_revision, 2);
    assert_eq!(moved.sampling_interval_ms, Some(20.0));

}

#[test]
fn identical_prefix_has_identical_assessments_until_it_diverges() {

    let mut left = DribbleReducer::default();
    let mut right = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(2);
    let prefix = [(0, 10.0, false), (10, 14.0, false)];

    for (offset, ball_x, local_target) in prefix {

        let left_assessment = left.update(
            observation(scope, start + Duration::from_millis(offset), ball_x, 0.0, Some("enemy"), local_target),
            DribbleConfig::default(),
        );
        let right_assessment = right.update(
            observation(scope, start + Duration::from_millis(offset), ball_x, 0.0, Some("enemy"), local_target),
            DribbleConfig::default(),
        );

        assert_eq!(left_assessment.motion_phase, right_assessment.motion_phase);
        assert_eq!(
            left_assessment.recommendation,
            right_assessment.recommendation
        );
        assert_eq!(left_assessment.reason_code, right_assessment.reason_code);

    }

    let returning = left.update(
        observation(scope, start + Duration::from_millis(20), 11.0, 0.0, Some("enemy"), false),
        DribbleConfig::default(),
    );
    let outbound = right.update(
        observation(scope, start + Duration::from_millis(20), 18.0, 0.0, Some("enemy"), false),
        DribbleConfig::default(),
    );

    assert_eq!(
        returning.motion_phase,
        DribbleMotionPhase::ReturningCandidate
    );
    assert_eq!(
        returning.recommendation,
        DribbleRecommendation::ReevaluateNow
    );
    assert_eq!(returning.ability_evidence, DribbleAbilityEvidence::Unknown);
    assert_eq!(outbound.motion_phase, DribbleMotionPhase::OutboundCandidate);
    assert_eq!(outbound.recommendation, DribbleRecommendation::NoOpinion);

}

#[test]
fn local_motion_is_removed_from_relative_ball_motion() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(3);

    reducer.update(observation(scope, start, 10.0, 0.0, Some("enemy"), false), DribbleConfig::default());
    let assessment = reducer.update(
        observation(scope, start + Duration::from_millis(100), 15.0, 5.0, Some("enemy"), false),
        DribbleConfig::default(),
    );

    assert_eq!(assessment.motion_phase, DribbleMotionPhase::Ordinary);
    assert_eq!(assessment.recommendation, DribbleRecommendation::NoOpinion);
    assert_eq!(
        assessment.position_velocity.map(|value| value.x),
        Some(50.0)
    );
    assert_eq!(assessment.local_velocity.map(|value| value.x), Some(50.0));

}

#[test]
fn direct_local_threat_does_not_wait_for_an_outbound_phase() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(4);

    reducer.update(observation(scope, start, 20.0, 0.0, Some("local"), true), DribbleConfig::default());
    let assessment = reducer.update(
        observation(scope, start + Duration::from_millis(20), 15.0, 0.0, Some("local"), true),
        DribbleConfig::default(),
    );

    assert_eq!(
        assessment.motion_phase,
        DribbleMotionPhase::LocalThreatCandidate
    );
    assert_eq!(
        assessment.recommendation,
        DribbleRecommendation::ReevaluateNow
    );
    assert_eq!(assessment.ability_evidence, DribbleAbilityEvidence::Unknown);

}

#[test]
fn local_target_round_trip_keeps_the_return_evidence() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(10);
    let mut config = DribbleConfig::default();

    config.support_mode = DribbleSupportMode::HeuristicOnly;
    reducer.update(observation(scope, start, 10.0, 0.0, Some("local"), true), config);
    let outbound =
        reducer.update(observation(scope, start + Duration::from_millis(20), 13.0, 0.0, Some("local"), true), config);
    let returned =
        reducer.update(observation(scope, start + Duration::from_millis(40), 11.0, 0.0, Some("local"), true), config);

    assert_eq!(outbound.motion_phase, DribbleMotionPhase::OutboundCandidate);
    assert_eq!(
        returned.motion_phase,
        DribbleMotionPhase::ReturningCandidate
    );
    assert_eq!(
        returned.recommendation,
        DribbleRecommendation::ReevaluateNow
    );
    assert_eq!(returned.reason_code, "relative_return_observed");
    assert_eq!(returned.ability_evidence, DribbleAbilityEvidence::Unknown);

}

#[test]
fn target_change_invalidates_without_confirming_dribble() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(5);

    reducer.update(observation(scope, start, 10.0, 0.0, Some("enemy-a"), false), DribbleConfig::default());
    let assessment = reducer.update(
        observation(scope, start + Duration::from_millis(10), 10.0, 0.0, Some("enemy-b"), false),
        DribbleConfig::default(),
    );

    assert_eq!(
        assessment.recommendation,
        DribbleRecommendation::InvalidateStalePrediction
    );
    assert_eq!(assessment.reason_code, "target_changed");
    assert_eq!(assessment.ability_evidence, DribbleAbilityEvidence::Unknown);

}

#[test]
fn target_loss_is_a_change_but_not_ability_evidence() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(9);

    reducer.update(observation(scope, start, 10.0, 0.0, Some("enemy"), false), DribbleConfig::default());
    let assessment = reducer.update(
        observation(scope, start + Duration::from_millis(10), 10.0, 0.0, None, false),
        DribbleConfig::default(),
    );

    assert_eq!(
        assessment.recommendation,
        DribbleRecommendation::InvalidateStalePrediction
    );
    assert_eq!(assessment.reason_code, "target_changed");
    assert_eq!(assessment.ability_evidence, DribbleAbilityEvidence::Unknown);

}

#[test]
fn invalid_data_and_generation_change_clear_old_history() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let first_scope = scope(6);

    reducer.update(observation(first_scope, start, 10.0, 0.0, Some("enemy"), false), DribbleConfig::default());
    let mut invalid = observation(first_scope, start + Duration::from_millis(10), f32::NAN, 0.0, Some("enemy"), false);
    invalid.partial_read = true;
    let invalid_assessment = reducer.update(invalid, DribbleConfig::default());
    let next_scope = scope(7);
    let next = reducer.update(
        observation(next_scope, start + Duration::from_millis(20), 50.0, 0.0, Some("enemy"), false),
        DribbleConfig::default(),
    );

    assert_eq!(invalid_assessment.motion_phase, DribbleMotionPhase::Unknown);
    assert_eq!(
        invalid_assessment.recommendation,
        DribbleRecommendation::InvalidateStalePrediction
    );
    assert!(invalid_assessment.partial_read);
    assert_eq!(next.ball_generation, 7);
    assert_eq!(next.observation_revision, 1);
    assert_eq!(next.reason_code, "first_observation");

}

#[test]
fn disabled_mode_never_produces_a_recommendation() {

    let mut reducer = DribbleReducer::default();
    let mut config = DribbleConfig::default();
    let start = Instant::now();

    config.support_mode = DribbleSupportMode::Disabled;
    let assessment = reducer.update(observation(scope(8), start, 10.0, 0.0, Some("local"), true), config);

    assert_eq!(assessment.support_mode, DribbleSupportMode::Disabled);
    assert_eq!(assessment.recommendation, DribbleRecommendation::NoOpinion);
    assert_eq!(assessment.reason_code, "disabled");
    assert_eq!(assessment.ability_evidence, DribbleAbilityEvidence::Unknown);

}

#[test]
fn ability_press_holds_parry_before_cooldown_replication() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let mut pressed = observation(scope(11), start, 10.0, 0.0, Some("local"), true);

    pressed.ability_key_down = true;
    let assessment = reducer.update(pressed, protect_config());

    assert!(assessment.hold_parry);
    assert!(!assessment.return_ready);
    assert_eq!(
        assessment.ability_evidence,
        DribbleAbilityEvidence::Suspected
    );
    assert_eq!(
        assessment.recommendation,
        DribbleRecommendation::DeferCurrentCandidate
    );
    assert_eq!(assessment.reason_code, "ability_trigger_confirmed");

}

#[test]
fn ball_control_press_holds_when_the_ability_changes_target_first() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let mut pressed = observation(scope(28), start, 10.0, 0.0, Some("enemy"), false);

    pressed.ability_key_down = true;
    let assessment = reducer.update(pressed, protect_config());

    assert!(assessment.hold_parry);
    assert_eq!(
        assessment.recommendation,
        DribbleRecommendation::DeferCurrentCandidate
    );

}

#[test]
fn slashes_fury_press_stays_armed_across_the_catch_target_change() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(31);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Slashes of Fury");
    pressed.ability_key_down = true;
    let pressed = reducer.update(pressed, protect_config());
    assert!(pressed.hold_parry);
    assert_eq!(pressed.reason_code, "ability_trigger_pending");

    let mut caught = observation(scope, start + Duration::from_millis(10), 10.0, 0.0, Some("enemy"), false);
    caught.ability_name = Some("Slashes of Fury");
    let caught = reducer.update(caught, protect_config());

    assert!(caught.hold_parry);
    assert_eq!(caught.reason_code, "ability_trigger_pending");

}

#[test]
fn slashes_fury_cooldown_edge_survives_the_effect_ball_swap() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let old_scope = scope(33);
    let mut ready = observation(old_scope, start, 10.0, 0.0, Some("local"), true);

    ready.ability_name = Some("Slashes of Fury");
    assert!(!reducer.update(ready, protect_config()).hold_parry);

    let mut new_scope = scope(34);
    new_scope.ball_address = 0x3000;
    let mut active = observation(new_scope, start + Duration::from_millis(10), 10.0, 0.0, Some("local"), true);
    active.ability_name = Some("Slashes of Fury");
    active.ability_active = true;
    let active = reducer.update(active, protect_config());

    assert!(active.hold_parry);
    assert_eq!(active.reason_code, "ability_trigger_confirmed");

}

#[test]
fn slashes_fury_releases_the_parry_input_on_the_return() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(32);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Slashes of Fury");
    pressed.ability_key_down = true;
    pressed.ability_active = true;
    assert!(reducer.update(pressed, protect_config()).hold_parry);

    let mut outbound = observation(scope, start + Duration::from_millis(10), 14.0, 0.0, Some("enemy"), false);
    outbound.ability_name = Some("Slashes of Fury");
    outbound.ability_active = true;
    assert!(reducer.update(outbound, protect_config()).hold_parry);

    let mut returning = observation(scope, start + Duration::from_millis(20), 11.0, 0.0, Some("local"), true);
    returning.ability_name = Some("Slashes of Fury");
    returning.ability_active = true;
    let returning = reducer.update(returning, protect_config());

    assert!(!returning.hold_parry);
    assert!(returning.return_ready);
    assert_eq!(returning.reason_code, "ability_return_observed");

}

#[test]
fn dribble_keeps_the_input_until_the_outbound_ball_returns() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(29);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, protect_config()).hold_parry);

    let mut outbound = observation(scope, start + Duration::from_millis(10), 14.0, 0.0, Some("enemy"), false);
    outbound.ability_ready = true;
    let outbound = reducer.update(outbound, protect_config());
    assert!(outbound.hold_parry);

    let returning = observation(scope, start + Duration::from_millis(20), 11.0, 0.0, Some("local"), true);
    let returning = reducer.update(returning, protect_config());

    assert!(!returning.hold_parry);
    assert!(returning.return_ready);
    assert_eq!(returning.reason_code, "ability_return_observed");

}

#[test]
fn infinity_does_not_release_its_takeover_when_the_ball_approaches() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(30);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Infinity");
    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, protect_config()).hold_parry);

    let mut away = observation(scope, start + Duration::from_millis(10), 14.0, 0.0, Some("enemy"), false);
    away.ability_name = Some("Infinity");
    assert!(reducer.update(away, protect_config()).hold_parry);

    let mut approaching = observation(scope, start + Duration::from_millis(20), 8.0, 0.0, Some("local"), true);
    approaching.ability_name = Some("Infinity");
    let approaching = reducer.update(approaching, protect_config());

    assert!(approaching.hold_parry);
    assert!(!approaching.return_ready);

}

#[test]
fn unconfirmed_ability_press_releases_after_the_evidence_window() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(12);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Raging Deflection");
    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, protect_config()).hold_parry);

    let mut released = observation(scope, start + Duration::from_millis(181), 10.0, 0.0, Some("local"), true);
    released.ability_name = Some("Raging Deflection");
    let released = reducer.update(released, protect_config());

    assert!(!released.hold_parry);
    assert_eq!(released.ability_evidence, DribbleAbilityEvidence::Unknown);

}

#[test]
fn ability_press_latch_survives_a_ball_read_gap() {

    let mut latch = AbilityPressLatch::default();
    let start = Instant::now();

    latch.observe(true, true, Some("Dribble"), start);

    assert!(latch.take(Some("Dribble"), start + Duration::from_millis(100)));
    assert!(!latch.take(Some("Dribble"), start + Duration::from_millis(101)));

}

#[test]
fn slashes_fury_press_latch_is_immediate_and_one_shot() {

    let mut latch = AbilityPressLatch::default();
    let start = Instant::now();

    latch.observe(true, true, Some("Slashes of Fury"), start);

    assert!(latch.take(Some("Slashes of Fury"), start));
    assert!(!latch.take(Some("Slashes of Fury"), start + Duration::from_millis(1)));

}

#[test]
fn adaptive_ability_press_latch_survives_a_ball_read_gap() {

    let mut latch = AbilityPressLatch::default();
    let start = Instant::now();

    latch.observe(true, true, Some("Future Gravity Catch"), start);

    assert!(latch.take(
        Some("Future Gravity Catch"),
        start + Duration::from_millis(100)
    ));

}

#[test]
fn ability_press_latch_rejects_stale_or_passthrough_input() {

    let mut latch = AbilityPressLatch::default();
    let start = Instant::now();

    latch.observe(true, true, Some("Freeze"), start);
    assert!(!latch.take(Some("Freeze"), start + Duration::from_millis(1)));

    latch.observe(true, false, Some("Freeze"), start + Duration::from_millis(2));
    latch.observe(true, true, Some("Infinity"), start + Duration::from_millis(3));
    assert!(!latch.take(Some("Infinity"), start + Duration::from_millis(354)));

}

#[test]
fn confirmed_dribble_holds_until_the_same_ball_returns() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(13);

    reducer.update(observation(scope, start, 10.0, 0.0, Some("local"), true), protect_config());
    let mut activated = observation(scope, start + Duration::from_millis(10), 10.1, 0.0, Some("local"), true);
    activated.ability_active = true;
    let holding = reducer.update(activated, protect_config());
    assert!(holding.hold_parry);
    assert_eq!(holding.ability_evidence, DribbleAbilityEvidence::Suspected);

    let mut outbound = observation(scope, start + Duration::from_millis(20), 14.0, 0.0, Some("local"), true);
    outbound.ability_active = true;
    let outbound = reducer.update(outbound, protect_config());
    assert!(outbound.hold_parry);
    assert_eq!(outbound.reason_code, "ability_outbound_observed");

    let mut returning = observation(scope, start + Duration::from_millis(30), 11.0, 0.0, Some("local"), true);
    returning.ability_active = true;
    let returning = reducer.update(returning, protect_config());
    assert!(!returning.hold_parry);
    assert!(returning.return_ready);
    assert_eq!(returning.reason_code, "ability_return_observed");
    assert_eq!(
        returning.recommendation,
        DribbleRecommendation::ReevaluateNow
    );

}

#[test]
fn dribble_return_after_a_motion_gap_rearms_once() {

    for gap in [false, true] {

        let start = Instant::now();
        let scope = scope(50);
        let mut engine = AutoParryEngine {
            pass_generation: 50,
            pass_phase: PassPhase::Committed,
            fired_generation: Some(50),
            input_ack_state: InputAckState::Acknowledged,
            pass_min_distance: Some(10.0),
            outbound_peak_distance: Some(14.0),
            ..Default::default()
        };
        let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);
        pressed.ability_key_down = true;
        assert!(engine.dribble.update(pressed, protect_config()).hold_parry);

        let outbound = observation(scope, start + Duration::from_millis(10), 14.0, 0.0, Some("local"), true);
        assert!(engine.dribble.update(outbound, protect_config()).hold_parry);
        let pause_ms = if gap { 140 } else { 20 };
        let mut pause = observation(scope, start + Duration::from_millis(pause_ms), 14.0, 0.0, Some("local"), true);
        pause.ball_position.y = 1.0;
        assert!(engine.dribble.update(pause, protect_config()).hold_parry);

        let inbound = observation(scope, start + Duration::from_millis(pause_ms + 10), 12.0, 0.0, Some("local"), true);
        let returning = engine.dribble.update(inbound, protect_config());
        assert!(!returning.hold_parry);
        assert!(returning.return_ready);
        assert_eq!(returning.motion_phase, DribbleMotionPhase::LocalThreatCandidate);
        assert!(engine.sync_dribble_return(&returning, true, 12.0), "gap={gap}");
        assert_eq!(engine.pass_generation, 51);
        assert_eq!(engine.pass_phase, PassPhase::Armed);
        assert_eq!(engine.fired_generation, None);
        assert!(!engine.sync_dribble_return(&returning, true, 12.0));

    }

}

#[test]
fn dribble_return_waits_for_separation_without_losing_the_rearm() {

    let start = Instant::now();
    let scope = scope(51);
    let mut engine = AutoParryEngine {
        pass_generation: 51,
        pass_phase: PassPhase::Committed,
        fired_generation: Some(51),
        input_ack_state: InputAckState::Acknowledged,
        pass_min_distance: Some(10.0),
        outbound_peak_distance: Some(14.0),
        ..Default::default()
    };
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);
    pressed.ability_key_down = true;
    assert!(engine.dribble.update(pressed, protect_config()).hold_parry);
    let outbound = observation(scope, start + Duration::from_millis(10), 14.0, 0.0, Some("local"), true);
    assert!(engine.dribble.update(outbound, protect_config()).hold_parry);

    let early = observation(scope, start + Duration::from_millis(20), 13.5, 0.0, Some("local"), true);
    let early = engine.dribble.update(early, protect_config());
    assert!(early.return_ready);
    assert!(!engine.sync_dribble_return(&early, true, 13.5));
    assert_eq!(engine.pass_generation, 51);

    let inbound = observation(scope, start + Duration::from_millis(30), 12.0, 0.0, Some("local"), true);
    let returning = engine.dribble.update(inbound, protect_config());
    assert!(returning.return_ready);
    assert!(engine.sync_dribble_return(&returning, true, 12.0));
    assert_eq!(engine.pass_generation, 52);

    engine.fired_generation = Some(52);
    let next = observation(scope, start + Duration::from_millis(40), 11.0, 0.0, Some("local"), true);
    let next = engine.dribble.update(next, protect_config());
    assert!(!next.return_ready);
    assert!(!engine.sync_dribble_return(&next, true, 11.0));
    assert_eq!(engine.pass_generation, 52);

}

#[test]
fn dribble_return_is_discarded_when_its_target_or_snapshot_changes() {

    for change in 0..3 {

        let start = Instant::now();
        let scope = scope(52);
        let mut reducer = DribbleReducer::default();
        let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);
        pressed.ability_key_down = true;
        reducer.update(pressed, protect_config());
        reducer.update(
            observation(scope, start + Duration::from_millis(10), 14.0, 0.0, Some("local"), true),
            protect_config(),
        );
        let returning = reducer.update(
            observation(scope, start + Duration::from_millis(20), 13.5, 0.0, Some("local"), true),
            protect_config(),
        );
        assert!(returning.return_ready);

        let mut changed = observation(scope, start + Duration::from_millis(30), 12.0, 0.0, Some("local"), true);
        match change {

            0 => {

                changed.target = Some("enemy");
                changed.local_target = false;

            }
            1 => changed.partial_read = true,
            _ => changed.scope.ball_generation += 1,

        }
        let changed = reducer.update(changed, protect_config());
        assert!(!changed.return_ready);
        assert!(!changed.hold_parry);

    }

}

#[test]
fn dribble_return_without_a_spent_input_is_consumed() {

    let start = Instant::now();
    let scope = scope(53);
    let mut engine = AutoParryEngine::default();
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);
    pressed.ability_key_down = true;
    engine.dribble.update(pressed, protect_config());
    engine.dribble.update(
        observation(scope, start + Duration::from_millis(10), 14.0, 0.0, Some("local"), true),
        protect_config(),
    );
    let returning = engine.dribble.update(
        observation(scope, start + Duration::from_millis(20), 12.0, 0.0, Some("local"), true),
        protect_config(),
    );
    assert!(returning.return_ready);
    assert!(!engine.sync_dribble_return(&returning, true, 12.0));

    let next = engine.dribble.update(
        observation(scope, start + Duration::from_millis(30), 11.0, 0.0, Some("local"), true),
        protect_config(),
    );
    assert!(!next.return_ready);

}

#[test]
fn a_direct_local_threat_releases_takeover_after_the_effect_path_breaks() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(24);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Raging Deflection");
    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, protect_config()).hold_parry);

    let mut accepted = observation(scope, start + Duration::from_millis(10), 10.0, 0.0, Some("local"), true);
    accepted.ability_name = Some("Raging Deflection");
    accepted.ability_active = true;
    assert!(reducer.update(accepted, protect_config()).hold_parry);

    let mut ordinary = observation(scope, start + Duration::from_millis(20), 10.1, 0.0, Some("local"), true);
    ordinary.ability_name = Some("Raging Deflection");
    ordinary.ability_active = true;
    assert!(reducer.update(ordinary, protect_config()).hold_parry);

    let mut threat = observation(scope, start + Duration::from_millis(30), 8.0, 0.0, Some("local"), true);
    threat.ability_name = Some("Raging Deflection");
    threat.ability_active = true;
    let threat = reducer.update(threat, protect_config());

    assert!(!threat.hold_parry);
    assert!(threat.return_ready);
    assert_eq!(threat.reason_code, "ability_return_observed");

}

#[test]
fn defensive_abilities_keep_takeover_while_the_activation_is_still_inbound() {

    let start = Instant::now();
    for name in ["Raging Deflection", "Slashes of Fury", "Infinity"] {

        let mut reducer = DribbleReducer::default();
        let mut pressed = observation(scope(40), start, 12.0, 0.0, Some("local"), true);
        pressed.ability_name = Some(name);
        pressed.ability_key_down = true;
        assert!(reducer.update(pressed, protect_config()).hold_parry);
        let mut activating = observation(scope(40), start + Duration::from_millis(10), 11.0, 0.0, Some("local"), true);
        activating.ability_name = Some(name);
        activating.ability_active = true;
        let result = reducer.update(activating, protect_config());
        assert!(result.hold_parry, "{name}: {result:?}");
        assert!(!result.return_ready);

    }

}

#[test]
fn failed_self_deflect_releases_after_confirmation_window() {

    let start = Instant::now();
    let mut reducer = DribbleReducer::default();
    let mut pressed = observation(scope(41), start, 30.0, 0.0, Some("local"), true);
    pressed.ability_name = Some("Raging Deflection");
    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, protect_config()).hold_parry);
    for (elapsed, position) in [(10, 29.0), (180, 12.0), (190, 11.0)] {

        let mut inbound =
            observation(scope(41), start + Duration::from_millis(elapsed), position, 0.0, Some("local"), true);
        inbound.ability_name = Some("Raging Deflection");
        inbound.ability_active = true;
        let result = reducer.update(inbound, protect_config());
        if elapsed < 190 {
            assert!(result.hold_parry);
        } else {
            assert!(!result.hold_parry);
        }

    }

}

#[test]
fn a_successful_target_handoff_releases_takeover_before_the_ball_returns() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(27);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Raging Deflection");
    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, protect_config()).hold_parry);

    let mut accepted = observation(scope, start + Duration::from_millis(10), 10.1, 0.0, Some("local"), true);
    accepted.ability_name = Some("Raging Deflection");
    accepted.ability_active = true;
    assert!(reducer.update(accepted, protect_config()).hold_parry);

    let mut handed_off = observation(scope, start + Duration::from_millis(20), 12.0, 0.0, Some("opponent"), false);
    handed_off.ability_name = Some("Raging Deflection");
    handed_off.ability_active = true;

    assert!(!reducer.update(handed_off, protect_config()).hold_parry);

}

#[test]
fn unknown_or_ready_again_ability_state_cannot_leave_a_stale_hold() {

    for known in [false, true] {

        let mut reducer = DribbleReducer::default();
        let start = Instant::now();
        let scope = scope(25 + u64::from(known));
        let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

        pressed.ability_name = Some("Raging Deflection");
        pressed.ability_key_down = true;
        assert!(reducer.update(pressed, protect_config()).hold_parry);

        let mut accepted = observation(scope, start + Duration::from_millis(10), 10.1, 0.0, Some("local"), true);
        accepted.ability_name = Some("Raging Deflection");
        accepted.ability_active = true;
        assert!(reducer.update(accepted, protect_config()).hold_parry);

        let mut released = observation(scope, start + Duration::from_millis(20), 10.2, 0.0, Some("local"), true);
        released.ability_name = Some("Raging Deflection");
        released.ability_state_known = known;
        released.ability_ready = known;
        released.ability_active = false;

        assert!(!reducer.update(released, protect_config()).hold_parry);

    }

}

#[test]
fn monitor_mode_never_holds_for_an_ability_press() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let mut pressed = observation(scope(14), start, 10.0, 0.0, Some("local"), true);

    pressed.ability_key_down = true;
    let assessment = reducer.update(pressed, DribbleConfig::default());

    assert!(!assessment.hold_parry);
    assert!(!assessment.return_ready);

}

#[test]
fn researched_self_deflect_abilities_take_over_the_parry_input() {

    for name in [
        "Raging Deflection",
        "Raging Deflect",
        "Calming Deflection",
        "Rapture",
        "Ninja Dash",
        "Telekinesis",
        "Aerodynamic Slash",
        "Flash Counter",
        "Dragon Spirit",
        "Bunny Leap",
        "Slash of Duality",
        "Fracture",
    ] {
        assert_eq!(
            AbilityTakeoverPolicy::from_name(Some(name)),
            AbilityTakeoverPolicy::SelfDeflect,
            "{name}"
        );
    }

}

#[test]
fn researched_ball_control_abilities_take_over_the_parry_input() {

    for name in ["Dribble", "Infinity", "Forcefield", "Singularity", "Slashes of Fury"] {
        assert_eq!(
            AbilityTakeoverPolicy::from_name(Some(name)),
            AbilityTakeoverPolicy::BallControl,
            "{name}"
        );
    }

}

#[test]
fn known_handoff_abilities_hold_from_the_ready_press() {

    for (index, name) in [
        "Rapture",
        "Raging Deflection",
        "Calming Deflection",
        "Ninja Dash",
        "Telekinesis",
        "Aerodynamic Slash",
        "Flash Counter",
        "Dragon Spirit",
        "Bunny Leap",
        "Slash of Duality",
        "Fracture",
        "Dribble",
        "Infinity",
        "Forcefield",
        "Singularity",
        "Slashes of Fury",
    ]
    .into_iter()
    .enumerate()
    {

        let mut reducer = DribbleReducer::default();
        let mut pressed = observation(scope(100 + index as u64), Instant::now(), 10.0, 0.0, Some("local"), true);

        pressed.ability_name = Some(name);
        pressed.ability_key_down = true;
        let assessment = reducer.update(pressed, protect_config());

        assert!(assessment.hold_parry, "{name}");
        assert_ne!(assessment.ability_policy, AbilityTakeoverPolicy::Adaptive);

    }

}

#[test]
fn unclassified_ball_effect_abilities_use_the_adaptive_predictor() {

    for name in [
        "Gale's Edge",
        "Blade Trap",
        "Time Hole",
        "Continuity Zero",
        "Encrypted Clone",
        "Quantum Arena",
        "Displace",
    ] {
        assert_eq!(
            AbilityTakeoverPolicy::from_name(Some(name)),
            AbilityTakeoverPolicy::Adaptive,
            "{name}"
        );
    }

}

#[test]
fn new_ability_waits_for_same_ball_effect_before_holding() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(130);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Future Gravity Catch");
    pressed.ability_key_down = true;
    let watching = reducer.update(pressed, protect_config());
    assert_eq!(watching.ability_policy, AbilityTakeoverPolicy::Adaptive);
    assert!(!watching.hold_parry);
    assert_eq!(watching.reason_code, "ability_effect_pending");

    let mut caught = observation(scope, start + Duration::from_millis(10), 10.0, 0.0, Some("local"), true);
    caught.ability_name = Some("Future Gravity Catch");
    caught.ability_active = true;
    caught.measured_velocity = Some(point(0.0));
    let caught = reducer.update(caught, protect_config());
    assert!(caught.hold_parry);
    assert_eq!(caught.reason_code, "ability_trigger_confirmed");

    let mut outbound = observation(scope, start + Duration::from_millis(20), 14.0, 0.0, Some("local"), true);
    outbound.ability_name = Some("Future Gravity Catch");
    outbound.ability_active = true;
    outbound.measured_velocity = Some(point(400.0));
    let outbound = reducer.update(outbound, protect_config());
    assert!(outbound.hold_parry);
    assert_eq!(outbound.reason_code, "ability_outbound_observed");

    let mut returning = observation(scope, start + Duration::from_millis(30), 11.0, 0.0, Some("local"), true);
    returning.ability_name = Some("Future Gravity Catch");
    returning.ability_active = true;
    returning.measured_velocity = Some(point(-300.0));
    let returning = reducer.update(returning, protect_config());
    assert!(!returning.hold_parry);
    assert!(returning.return_ready);
    assert_eq!(returning.reason_code, "ability_return_observed");

}

#[test]
fn adaptive_ability_without_a_ball_effect_never_suppresses_parry() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(131);
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Future Camera Shift");
    pressed.ability_key_down = true;
    assert!(!reducer.update(pressed, protect_config()).hold_parry);

    let mut active = observation(scope, start + Duration::from_millis(10), 8.0, 0.0, Some("local"), true);
    active.ability_name = Some("Future Camera Shift");
    active.ability_active = true;
    active.measured_velocity = Some(point(-200.0));
    let active = reducer.update(active, protect_config());
    assert!(!active.hold_parry);
    assert_eq!(active.reason_code, "ability_effect_pending");

    let mut expired = observation(scope, start + Duration::from_millis(900), 7.0, 0.0, Some("local"), true);
    expired.ability_name = Some("Future Camera Shift");
    expired.ability_active = true;
    expired.measured_velocity = Some(point(-100.0));
    assert!(!reducer.update(expired, protect_config()).hold_parry);

}

#[test]
fn abilities_that_need_a_normal_parry_never_take_over_the_input() {

    for name in ["Freeze", "Pull", "Death Slash", "Titan", "Qi Charge"] {

        let mut reducer = DribbleReducer::default();
        let mut pressed = observation(scope(20), Instant::now(), 10.0, 0.0, Some("local"), true);

        pressed.ability_name = Some(name);
        pressed.ability_key_down = true;
        let assessment = reducer.update(pressed, protect_config());

        assert_eq!(
            assessment.ability_policy,
            AbilityTakeoverPolicy::Passthrough
        );
        assert!(!assessment.hold_parry, "{name}");

    }

}

#[test]
fn unknown_ability_never_suppresses_parry() {

    let mut reducer = DribbleReducer::default();
    let mut pressed = observation(scope(21), Instant::now(), 10.0, 0.0, Some("local"), true);

    pressed.ability_name = None;
    pressed.ability_key_down = true;
    let assessment = reducer.update(pressed, protect_config());

    assert_eq!(assessment.ability_policy, AbilityTakeoverPolicy::Unknown);
    assert!(!assessment.hold_parry);

}

#[test]
fn generic_takeover_telemetry_does_not_relabel_itself_as_dribble() {

    let mut reducer = DribbleReducer::default();
    let mut pressed = observation(scope(22), Instant::now(), 10.0, 0.0, Some("local"), true);

    pressed.ability_name = Some("Infinity");
    pressed.ability_key_down = true;
    let assessment = reducer.update(pressed, protect_config());
    let mut telemetry = BallTelemetryDto::default();

    assessment.apply(&mut telemetry);

    assert!(telemetry.ability_takeover_active);
    assert_eq!(telemetry.ability_takeover_name.as_deref(), Some("Infinity"));
    assert_eq!(telemetry.ability_takeover_policy, "ball_control");
    assert!(!telemetry.dribble_active);

}

#[test]
fn confirmed_takeover_has_a_bounded_lifetime() {

    let mut reducer = DribbleReducer::default();
    let start = Instant::now();
    let scope = scope(23);
    let mut config = protect_config();
    let mut pressed = observation(scope, start, 10.0, 0.0, Some("local"), true);

    config.ball_control_hold_limit = Duration::from_millis(10);
    pressed.ability_name = Some("Infinity");
    pressed.ability_key_down = true;
    assert!(reducer.update(pressed, config).hold_parry);

    let mut accepted = observation(scope, start + Duration::from_millis(1), 10.1, 0.0, Some("local"), true);
    accepted.ability_name = Some("Infinity");
    accepted.ability_active = true;
    assert!(reducer.update(accepted, config).hold_parry);

    let mut expired = observation(scope, start + Duration::from_millis(12), 10.2, 0.0, Some("local"), true);
    expired.ability_name = Some("Infinity");
    expired.ability_active = true;
    assert!(!reducer.update(expired, config).hold_parry);

}
