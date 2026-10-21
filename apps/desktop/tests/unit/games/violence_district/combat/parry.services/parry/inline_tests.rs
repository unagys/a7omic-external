use super::*;

#[test]
fn an_older_attack_cannot_rearm_after_a_newer_swing() {

    let mut engine = ParryEngine::default();
    let mut first = frame(0.02);
    first.contact_time = None;
    assert_eq!(engine.update(first), ParryDecision::Fire);
    engine.commit(first.threat, first.animation.unwrap());
    let mut next = first;
    next.animation.as_mut().unwrap().started_generation += 1;
    assert_eq!(engine.update(next), ParryDecision::Fire);
    engine.commit(next.threat, next.animation.unwrap());
    assert_eq!(engine.update(first), ParryDecision::Hold);

}

#[test]
fn uncalibrated_swing_reacts_once_after_the_configured_delay() {

    let mut engine = ParryEngine::default();
    let mut current = frame(0.02);
    current.contact_time = None;
    current.closing_speed = 0.0;
    current.distance = 15.0;
    current.reaction_delay_ms = 40.0;
    current.network_lead_ms = 250.0;
    assert_eq!(engine.update(current), ParryDecision::Hold);
    current.now += Duration::from_millis(39);
    current.animation.as_mut().unwrap().time_position = 0.059;
    assert_eq!(engine.update(current), ParryDecision::Hold);
    current.now += Duration::from_millis(1);
    current.animation.as_mut().unwrap().time_position = 0.06;
    assert_eq!(engine.update(current), ParryDecision::Fire);
    assert_eq!(engine.update(current), ParryDecision::Fire);
    engine.commit(current.threat, current.animation.unwrap());
    assert_eq!(engine.update(current), ParryDecision::Hold);

}

#[test]
fn a_cancelled_or_expired_reaction_cannot_replay_the_same_swing() {

    for interruption in 0..5 {

        let mut engine = ParryEngine::default();
        let mut current = frame(0.02);
        current.contact_time = None;
        current.reaction_delay_ms = 40.0;
        current.network_lead_ms = 0.0;
        assert_eq!(engine.update(current), ParryDecision::Hold);
        let mut interrupted = current;
        match interruption {

            0 => interrupted.input_allowed = false,
            1 => interrupted.dagger_equipped = false,
            2 => interrupted.facing_dot = -1.0,
            3 => interrupted.now += Duration::from_millis(100),
            _ => engine.cancel(),

        }
        assert_eq!(engine.update(interrupted), ParryDecision::Hold);
        current.now += Duration::from_millis(40);
        current.animation.as_mut().unwrap().time_position = 0.06;
        assert_eq!(engine.update(current), ParryDecision::Hold);
        current.animation.as_mut().unwrap().started_generation += 1;
        current.animation.as_mut().unwrap().time_position = 0.02;
        assert_eq!(engine.update(current), ParryDecision::Hold);
        current.now += Duration::from_millis(40);
        current.animation.as_mut().unwrap().time_position = 0.06;
        assert_eq!(engine.update(current), ParryDecision::Fire);

    }

}

#[test]
fn late_or_stopped_swing_does_not_start_a_reaction() {

    let mut current = frame(0.4);
    current.contact_time = None;
    assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);
    current.animation.as_mut().unwrap().time_position = 0.02;
    current.animation.as_mut().unwrap().playing = false;
    assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);

}

#[test]
fn reaction_only_swings_ignore_changing_timing_lead() {

    let mut engine = ParryEngine::default();
    let mut current = frame(0.02);
    current.contact_time = None;
    current.reaction_delay_ms = 40.0;
    current.network_lead_ms = 20.0;
    assert_eq!(engine.update(current), ParryDecision::Hold);
    current.now += Duration::from_millis(39);
    current.animation.as_mut().unwrap().time_position = 0.059;
    current.network_lead_ms = 350.0;
    assert_eq!(engine.update(current), ParryDecision::Hold);
    current.now += Duration::from_millis(1);
    current.animation.as_mut().unwrap().time_position = 0.06;
    assert_eq!(engine.update(current), ParryDecision::Fire);
    engine.commit(current.threat, current.animation.unwrap());
    assert_eq!(engine.update(current), ParryDecision::Hold);

}

fn frame(time_position: f32) -> ParryFrame {

    ParryFrame {
        animation: Some(AttackAnimation {
            id: 91,
            playing: true,
            time_position,
            speed: 1.0,
            started_generation: 7,
        }),
        closing_speed: 4.0,
        contact_time: Some(0.5),
        dagger_equipped: true,
        distance: 7.0,
        facing_dot: 0.95,
        input_allowed: true,
        local_is_survivor: true,
        max_distance: 18.0,
        network_lead_ms: 85.0,
        now: Instant::now(),
        reaction_delay_ms: 0.0,
        threat: 0xBEEF,
    }

}

#[test]
fn fires_once_when_attack_reaches_the_predicted_contact_window() {

    let mut engine = ParryEngine::default();

    assert_eq!(engine.update(frame(0.39)), ParryDecision::Hold);
    assert_eq!(engine.update(frame(0.42)), ParryDecision::Fire);
    engine.commit(frame(0.42).threat, frame(0.42).animation.unwrap());
    assert_eq!(engine.update(frame(0.46)), ParryDecision::Hold);

}

#[test]
fn canceled_or_misaligned_attack_never_fires() {

    let mut engine = ParryEngine::default();
    let mut canceled = frame(0.44);
    canceled.animation.as_mut().unwrap().playing = false;
    assert_eq!(engine.update(canceled), ParryDecision::Hold);

    let mut facing_away = frame(0.44);
    facing_away.facing_dot = -0.2;
    assert_eq!(engine.update(facing_away), ParryDecision::Hold);

}

#[test]
fn a_new_animation_generation_rearms_the_parry() {

    let mut engine = ParryEngine::default();
    assert_eq!(engine.update(frame(0.44)), ParryDecision::Fire);
    engine.commit(frame(0.44).threat, frame(0.44).animation.unwrap());

    let mut next = frame(0.44);
    next.animation.as_mut().unwrap().started_generation = 8;
    assert_eq!(engine.update(next), ParryDecision::Fire);

}

#[test]
fn failed_submission_does_not_consume_the_attack() {

    let mut engine = ParryEngine::default();
    let current = frame(0.44);
    assert_eq!(engine.update(current), ParryDecision::Fire);
    assert_eq!(engine.update(current), ParryDecision::Fire);
    engine.commit(current.threat, current.animation.unwrap());
    assert_eq!(engine.update(current), ParryDecision::Hold);

}

#[test]
fn invalid_attack_and_timing_evidence_never_fires() {

    let mut invalid = Vec::new();
    for field in 0..6 {

        let mut current = frame(0.44);
        match field {

            0 => current.animation.as_mut().unwrap().id = 0,
            1 => current.animation.as_mut().unwrap().started_generation = 0,
            2 => current.network_lead_ms = f32::NAN,
            3 => current.network_lead_ms = f32::INFINITY,
            4 => current.reaction_delay_ms = f32::NAN,
            _ => current.reaction_delay_ms = -1.0,

        }
        invalid.push(current);

    }
    for current in invalid {
        assert_eq!(ParryEngine::default().update(current), ParryDecision::Hold);
    }

}
