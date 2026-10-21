use super::*;

#[test]
fn generator_range_can_supply_missing_context_without_overriding_a_known_other_action() {

    let mut settings = ViolenceDistrictWorldSettings::default();
    settings.auto_generator = true;
    assert!(context_allowed(settings, true, None, false));
    assert!(!context_allowed(settings, false, None, false));
    assert!(context_allowed(
        settings,
        false,
        Some(Action::Repair),
        false
    ));
    assert!(!context_allowed(settings, true, Some(Action::Heal), false));
    assert!(!context_allowed(
        settings,
        true,
        Some(Action::Wiggle),
        false
    ));
    settings.auto_heal_skill_check = true;
    assert!(context_allowed(settings, false, Some(Action::Heal), false));

}

#[test]
fn healing_context_uses_the_local_recovery_state() {

    assert_eq!(
        state_action(Some(Action::Heal), PlayerLifeState::Alive),
        Action::Heal
    );
    assert_eq!(
        state_action(Some(Action::Heal), PlayerLifeState::Downed),
        Action::SelfHeal
    );
    assert_eq!(
        state_action(Some(Action::SelfHeal), PlayerLifeState::Downed),
        Action::SelfHeal
    );
    assert_eq!(
        state_action(Some(Action::SelfRescue), PlayerLifeState::Hooked),
        Action::SelfRescue
    );
    assert_eq!(
        state_action(Some(Action::Wiggle), PlayerLifeState::Carried),
        Action::Wiggle
    );
    assert_eq!(
        state_action(Some(Action::Repair), PlayerLifeState::Alive),
        Action::Repair
    );
    assert_eq!(
        state_context(PlayerLifeState::Downed),
        Some(Action::SelfHeal)
    );
    assert_eq!(
        state_context(PlayerLifeState::Hooked),
        Some(Action::SelfRescue)
    );
    assert_eq!(
        state_context(PlayerLifeState::Carried),
        Some(Action::Wiggle)
    );
    assert_eq!(state_context(PlayerLifeState::Injured), None);

}

#[test]
fn observed_prompt_context_accepts_unknown_role_but_state_fallback_stays_strict() {

    let local = crate::services::players::PlayerSnapshot {
        key: crate::services::players::PlayerKey { player_address: 0x1000, generation: 1 },
        character_address: 0x2000,
        health: 100.0,
        max_health: 100.0,
        life_state: PlayerLifeState::Unknown,
        updated_at_ms: 1_000,
        state_updated_at_ms: 0,
        ..Default::default()
    };
    assert!(check_context(Some(Action::Wiggle), Action::Repair, &local, 1_000).is_ok());
    assert!(check_context(None, Action::Repair, &local, 1_000).is_err());
    let mut killer = local.clone();
    killer.team_name = Some("Killer".into());
    assert!(check_context(Some(Action::Repair), Action::Repair, &killer, 1_000).is_err());

}

#[test]
fn submitted_and_cancelled_checks_do_not_return_to_tracking() {

    let mut runtime = GeneratorSkillCheckRuntime::default();
    let observation = GeneratorSkillCheckObservation {
        active: true,
        mapped: true,
        generation: 7,
        ..Default::default()
    };
    let frame = GeneratorSkillCheckFrame {
        active: true,
        enabled: true,
        generation: 7,
        goal_degrees: Some(90.0),
        line_degrees: Some(170.0),
        in_generator_range: true,
        input_allowed: true,
        local_is_survivor: true,
        mapped: true,
        perfect_skill_check: false,
        skill_check_mode: None,
        sample_age_us: 0,
        sample_us: 10_000,
        skill_check_delay_ms: 0,
    };
    runtime.engine.update(frame);
    runtime.engine.cancel();
    assert_eq!(
        runtime.check_note(observation, true, true),
        "This skill check was cancelled; waiting for the next check"
    );
    runtime.engine.reset();
    runtime.engine.update(frame);
    runtime.engine.commit(7);
    runtime.engine.update(GeneratorSkillCheckFrame { sample_us: 11_000, ..frame });
    runtime.engine.cancel();
    assert_eq!(
        runtime.check_note(observation, true, true),
        "Space submitted; the skill-check result is unconfirmed"
    );
    assert_eq!(
        runtime.check_note(
            GeneratorSkillCheckObservation {
                generation: 8,
                ..observation
            },
            true,
            true
        ),
        "Tracking the candidate skill-check window"
    );
    runtime.engine.update(GeneratorSkillCheckFrame { active: false, ..frame });
    assert_eq!(
        runtime.engine.status(7),
        Some(GeneratorSkillCheckStatus::Submitted)
    );

}

#[test]
fn sample_age_rejects_future_and_expired_observations() {

    let now = Instant::now();
    assert_eq!(sample_age(now, now, 0), Some(0));
    assert_eq!(
        sample_age(now - __sample_max_age, now, 0),
        Some(__sample_max_age.as_micros() as u64),
    );
    assert_eq!(
        sample_age(now - __sample_max_age - Duration::from_micros(1), now, 0),
        None
    );
    assert_eq!(sample_age(now + Duration::from_micros(1), now, 0), None);
    let max_age_us = __sample_max_age.as_micros() as u64;
    assert_eq!(sample_age(now, now, max_age_us), Some(max_age_us));
    assert_eq!(
        sample_age(now - Duration::from_millis(1), now, max_age_us - 999),
        None
    );
    assert_eq!(sample_age(now, now, u64::MAX), None);

}

#[test]
fn transient_sample_gaps_rearm_only_from_fresh_motion_in_the_same_check() {

    for missing in 0..4 {

        let now = Instant::now();
        let mut runtime = GeneratorSkillCheckRuntime::default();
        let frame = GeneratorSkillCheckFrame {
            active: true,
            enabled: true,
            generation: 7,
            goal_degrees: Some(90.0),
            line_degrees: Some(170.0),
            in_generator_range: true,
            input_allowed: true,
            local_is_survivor: true,
            mapped: true,
            perfect_skill_check: false,
            skill_check_mode: None,
            sample_age_us: 0,
            sample_us: 10_000,
            skill_check_delay_ms: 0,
        };
        for (line, at) in [(170.0, 10_000), (180.0, 15_000), (190.0, 20_000)] {
            assert_eq!(
                runtime.engine.update(GeneratorSkillCheckFrame {
                    line_degrees: Some(line),
                    sample_us: at,
                    ..frame
                }),
                GeneratorSkillCheckDecision::Hold
            );
        }
        runtime.last_observed = Some(now - __sample_max_age - Duration::from_micros(1));
        let observation = GeneratorSkillCheckObservation {
            active: true,
            mapped: true,
            generation: 7,
            observed_at: Some(now),
            ..Default::default()
        };
        let gap = match missing {

            0 => None,
            1 => Some(GeneratorSkillCheckObservation { observed_at: None, ..observation }),
            2 => Some(GeneratorSkillCheckObservation { observed_at: runtime.last_observed, ..observation }),
            _ => Some(GeneratorSkillCheckObservation {
                observed_at: Some(now + Duration::from_millis(10)),
                ..observation
            }),

        };
        assert!(runtime.accept_sample(gap, now).is_none());
        assert_eq!(
            runtime.engine.status(7),
            None,
            "gap {missing} must not consume the check"
        );
        for (line, at, expected) in [
            (195.0, 30_000, GeneratorSkillCheckDecision::Hold),
            (196.0, 35_000, GeneratorSkillCheckDecision::Hold),
            (197.0, 40_000, GeneratorSkillCheckDecision::Fire),
        ] {

            let (fresh, age) = runtime
                .accept_sample(
                    Some(GeneratorSkillCheckObservation {
                        line_degrees: Some(line),
                        goal_degrees: Some(90.0),
                        sample_us: at,
                        ..observation
                    }),
                    now,
                )
                .unwrap();
            assert_eq!(
                runtime.engine.update(GeneratorSkillCheckFrame {
                    line_degrees: fresh.line_degrees,
                    goal_degrees: fresh.goal_degrees,
                    sample_us: fresh.sample_us,
                    sample_age_us: age,
                    ..frame
                }),
                expected,
                "gap {missing} at {at}"
            );

        }

    }

}

#[test]
fn a_late_fresh_result_discards_expired_motion_even_without_an_empty_poll() {

    for read_span_us in [0, 24_000] {

        let now = Instant::now();
        let mut runtime = GeneratorSkillCheckRuntime::default();
        let frame = GeneratorSkillCheckFrame {
            active: true,
            enabled: true,
            generation: 7,
            goal_degrees: Some(90.0),
            line_degrees: Some(170.0),
            in_generator_range: true,
            input_allowed: true,
            local_is_survivor: true,
            mapped: true,
            perfect_skill_check: false,
            skill_check_mode: None,
            sample_age_us: 0,
            sample_us: 10_000,
            skill_check_delay_ms: 0,
        };
        for (line, at) in [(170.0, 10_000), (180.0, 15_000), (190.0, 20_000)] {
            assert_eq!(
                runtime.engine.update(GeneratorSkillCheckFrame {
                    line_degrees: Some(line),
                    sample_us: at,
                    ..frame
                }),
                GeneratorSkillCheckDecision::Hold
            );
        }
        runtime.last_observed = Some(now);
        runtime.last_read_span_us = read_span_us;
        let gap = Duration::from_micros(if read_span_us == 0 { 50_001 } else { 26_001 });
        let observation = GeneratorSkillCheckObservation {
            active: true,
            mapped: true,
            generation: 7,
            observed_at: Some(now + gap),
            line_degrees: Some(195.0),
            goal_degrees: Some(90.0),
            sample_us: 20_000 + gap.as_micros() as u64,
            ..Default::default()
        };
        let (observation, age) = runtime.accept_sample(Some(observation), now + gap).unwrap();
        assert_eq!(
            runtime.engine.update(GeneratorSkillCheckFrame {
                line_degrees: observation.line_degrees,
                sample_us: observation.sample_us,
                sample_age_us: age,
                ..frame
            }),
            GeneratorSkillCheckDecision::Hold
        );
        assert_eq!(runtime.engine.status(7), None);

    }

}

#[test]
fn a_delayed_but_fresh_result_keeps_motion_tracking() {

    let now = Instant::now();
    let mut runtime = GeneratorSkillCheckRuntime::default();
    let frame = GeneratorSkillCheckFrame {
        active: true,
        enabled: true,
        generation: 7,
        goal_degrees: Some(90.0),
        line_degrees: Some(170.0),
        in_generator_range: true,
        input_allowed: true,
        local_is_survivor: true,
        mapped: true,
        perfect_skill_check: false,
        skill_check_mode: None,
        sample_age_us: 0,
        sample_us: 10_000,
        skill_check_delay_ms: 0,
    };
    for (line, at) in [(170.0, 10_000), (180.0, 15_000)] {
        assert_eq!(
            runtime.engine.update(GeneratorSkillCheckFrame {
                line_degrees: Some(line),
                sample_us: at,
                ..frame
            }),
            GeneratorSkillCheckDecision::Hold
        );
    }
    runtime.last_observed = Some(now);
    let observation = GeneratorSkillCheckObservation {
        active: true,
        mapped: true,
        generation: 7,
        observed_at: Some(now + Duration::from_millis(30)),
        line_degrees: Some(193.0),
        goal_degrees: Some(90.0),
        sample_us: 45_000,
        ..Default::default()
    };
    let (observation, age) = runtime.accept_sample(Some(observation), now + Duration::from_millis(30)).unwrap();
    assert_eq!(
        runtime.engine.update(GeneratorSkillCheckFrame {
            line_degrees: observation.line_degrees,
            sample_us: observation.sample_us,
            sample_age_us: age,
            ..frame
        }),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn an_empty_mailbox_does_not_discard_still_fresh_motion() {

    let now = Instant::now();
    let mut runtime = GeneratorSkillCheckRuntime::default();
    let frame = GeneratorSkillCheckFrame {
        active: true,
        enabled: true,
        generation: 7,
        goal_degrees: Some(90.0),
        line_degrees: Some(170.0),
        in_generator_range: true,
        input_allowed: true,
        local_is_survivor: true,
        mapped: true,
        perfect_skill_check: false,
        skill_check_mode: None,
        sample_age_us: 0,
        sample_us: 10_000,
        skill_check_delay_ms: 0,
    };
    for (line, at) in [(170.0, 10_000), (180.0, 15_000), (190.0, 20_000)] {
        assert_eq!(
            runtime.engine.update(GeneratorSkillCheckFrame {
                line_degrees: Some(line),
                sample_us: at,
                ..frame
            }),
            GeneratorSkillCheckDecision::Hold
        );
    }
    runtime.last_observed = Some(now);
    assert!(
        runtime
            .accept_sample(None, now + Duration::from_millis(1))
            .is_none()
    );
    let observation = GeneratorSkillCheckObservation {
        active: true,
        mapped: true,
        generation: 7,
        observed_at: Some(now + Duration::from_millis(2)),
        line_degrees: Some(193.0),
        goal_degrees: Some(90.0),
        sample_us: 22_000,
        ..Default::default()
    };
    let (observation, age) = runtime.accept_sample(Some(observation), now + Duration::from_millis(2)).unwrap();
    assert_eq!(
        runtime.engine.update(GeneratorSkillCheckFrame {
            line_degrees: observation.line_degrees,
            sample_us: observation.sample_us,
            sample_age_us: age,
            ..frame
        }),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn shared_skill_check_does_not_require_a_nearby_generator() {

    let settings = ViolenceDistrictWorldSettings { auto_skill_check: true, ..Default::default() };
    let mut engine = GeneratorSkillCheckEngine::default();
    for (line, sample_us, expected) in [
        (170.0, 10_000, GeneratorSkillCheckDecision::Hold),
        (180.0, 15_000, GeneratorSkillCheckDecision::Hold),
        (193.0, 20_000, GeneratorSkillCheckDecision::Fire),
    ] {
        assert_eq!(
            engine.update(GeneratorSkillCheckFrame {
                active: true,
                enabled: settings.auto_skill_check,
                generation: 7,
                goal_degrees: Some(90.0),
                in_generator_range: prompt_allowed(settings, false),
                input_allowed: true,
                line_degrees: Some(line),
                local_is_survivor: true,
                mapped: true,
                perfect_skill_check: false,
                skill_check_mode: None,
                sample_age_us: 0,
                sample_us,
                skill_check_delay_ms: 0,
            }),
            expected
        );
    }
    engine.commit(7);

}

#[test]
fn shared_switch_does_not_enable_itself_from_an_unrelated_action() {

    let settings = ViolenceDistrictWorldSettings::default();
    assert!(!prompt_allowed(settings, true));
    assert!(!prompt_allowed(settings, false));
    assert!(!prompt_allowed(
        ViolenceDistrictWorldSettings {
            auto_heal_skill_check: true,
            ..settings
        },
        false
    ));
    let generator = ViolenceDistrictWorldSettings { auto_generator: true, ..settings };
    assert!(!prompt_allowed(generator, false));
    assert!(prompt_allowed(generator, true));

}
