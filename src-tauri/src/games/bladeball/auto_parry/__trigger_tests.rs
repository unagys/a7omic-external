use super::super::reader::BallSnapshot;
use super::*;
use std::time::Duration;

#[test]
fn auto_parry_restore_belongs_to_the_trigger_that_disabled_it() {
    let mut ordinary = TriggerParryState::default();
    let mut ability = TriggerParryState::default();
    let mut parry = true;
    ordinary.observe(true, true, &mut parry);
    ability.observe(true, true, &mut parry);
    assert!(!parry);
    ordinary.observe(false, true, &mut parry);
    ordinary.restore_auto_turn_off(true, &mut parry);
    assert!(!parry);
    parry = false;
    ability.observe(false, true, &mut parry);
    ability.restore_auto_turn_off(false, &mut parry);
    ordinary.restore_auto_turn_off(false, &mut parry);
    assert!(parry);

    parry = true;
    ordinary.observe(true, true, &mut parry);
    parry = true;
    ordinary.observe(true, true, &mut parry);
    assert!(!parry);
}

#[test]
fn disabling_auto_turn_off_releases_its_auto_parry_change() {
    let mut trigger = TriggerParryState::default();
    let mut parry = true;

    trigger.observe(true, true, &mut parry);
    assert!(!parry);

    trigger.observe(true, false, &mut parry);
    trigger.restore_auto_turn_off(false, &mut parry);
    assert!(parry);
}

#[test]
fn reaction_delay_includes_endpoints_and_equal_bounds() {
    let settings = BladeBallTriggerSettings {
        min_reaction_ms: 20.0,
        max_reaction_ms: 80.0,
        ..Default::default()
    };
    assert_eq!(reaction_delay(&settings, 0), 20);
    assert_eq!(reaction_delay(&settings, 0x7fff), 80);

    let equal = BladeBallTriggerSettings {
        min_reaction_ms: 37.5,
        max_reaction_ms: 37.5,
        ..Default::default()
    };
    assert_eq!(reaction_delay(&equal, 0), 37);
    assert_eq!(reaction_delay(&equal, 0x7fff), 37);
}

#[test]
fn no_click_on_spawn_rejects_below_minimum_and_non_finite_speed() {
    let now = Instant::now();
    let settings = BladeBallTriggerSettings {
        no_click_on_spawn: true,
        minimum_speed: 10.0,
        ..Default::default()
    };
    let mut generation = BallGeneration {
        trigger_ball: Some(BallSnapshot {
            ball: 7,
            real_ball: true,
            target: "local".into(),
            ball_velocity: Vec3 {
                x: 9.0,
                y: 0.0,
                z: 0.0,
            },
            ..Default::default()
        }),
        singularity_active: Some(false),
        ..Default::default()
    };

    assert_eq!(
        TriggerState::default()
            .evaluate(Some(&generation), &settings, true, now, || Ok(0))
            .status,
        CombatStatus::Tracking
    );
    generation
        .trigger_ball
        .as_mut()
        .expect("test ball")
        .ball_velocity
        .x = 10.0;
    assert_eq!(
        TriggerState::default()
            .evaluate(Some(&generation), &settings, true, now, || Ok(0))
            .status,
        CombatStatus::Ready
    );
    generation
        .trigger_ball
        .as_mut()
        .expect("test ball")
        .ball_velocity
        .x = f32::NAN;
    assert_eq!(
        TriggerState::default()
            .evaluate(Some(&generation), &settings, true, now, || Ok(0))
            .status,
        CombatStatus::Tracking
    );
}

#[test]
fn blocked_binding_keeps_owned_auto_parry_state_until_release() {
    let mut trigger = TriggerParryState::default();
    let binding = BoundFeatureSettings {
        enabled: true,
        keybind: 0,
        mode: FeatureMode::Hold,
        notify: false,
    };
    let mut parry = true;

    assert!(trigger.observe_binding(&binding, true, true, &mut parry));
    assert!(!parry);
    assert!(trigger.observe_binding(&binding, true, false, &mut parry));
    assert!(!parry);

    let disabled = BoundFeatureSettings {
        enabled: false,
        ..binding
    };
    assert!(!trigger.observe_binding(&disabled, true, true, &mut parry));
    trigger.restore_auto_turn_off(false, &mut parry);
    assert!(parry);
}

#[test]
fn leaving_the_lane_releases_owned_auto_parry_state() {
    let mut trigger = TriggerParryState::default();
    let mut parry = true;

    trigger.observe(true, true, &mut parry);
    assert!(!parry);

    trigger.reset_auto_turn_off(&mut parry);
    assert!(parry);
}

#[test]
fn delay_uses_the_latched_ball_before_reselection_and_cancels_on_singularity() {
    let now = Instant::now();
    let settings = BladeBallTriggerSettings {
        reaction_ms: 20.9,
        ..Default::default()
    };
    let mut generation = BallGeneration {
        trigger_ball: Some(BallSnapshot {
            ball: 7,
            real_ball: true,
            target: "local".into(),
            ..Default::default()
        }),
        singularity_active: Some(false),
        ..Default::default()
    };
    let mut trigger = TriggerState::default();
    assert_eq!(
        trigger
            .evaluate(Some(&generation), &settings, true, now, || Ok(0))
            .status,
        CombatStatus::Waiting
    );
    generation.trigger_ball = None;
    assert_eq!(
        trigger
            .evaluate(
                Some(&generation),
                &settings,
                true,
                now + Duration::from_millis(19),
                || Ok(0)
            )
            .status,
        CombatStatus::Waiting
    );
    let due = trigger.evaluate(
        Some(&generation),
        &settings,
        true,
        now + Duration::from_millis(20),
        || Ok(0),
    );
    assert_eq!((due.status, due.ball), (CombatStatus::Ready, Some(7)));
    trigger.pending = Some(Pending {
        ball: 7,
        source: BallSource::Balls,
        container: 1,
        started: now,
        delay_ms: 20,
    });
    generation.singularity_active = Some(true);
    assert_eq!(
        trigger
            .evaluate(
                Some(&generation),
                &settings,
                true,
                now + Duration::from_millis(21),
                || Ok(0)
            )
            .status,
        CombatStatus::SingularityBlocked
    );
    assert!(trigger.pending.is_none());
    assert!(trigger.fired);
    assert_eq!(trigger.previous, Some(7));
}
