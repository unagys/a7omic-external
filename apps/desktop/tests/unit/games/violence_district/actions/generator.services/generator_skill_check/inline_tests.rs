use super::*;

fn frame(line_degrees: f32, sample_us: u64) -> GeneratorSkillCheckFrame {

    GeneratorSkillCheckFrame {
        active: true,
        enabled: true,
        generation: 7,
        goal_degrees: Some(90.0),
        in_generator_range: true,
        input_allowed: true,
        line_degrees: Some(line_degrees),
        local_is_survivor: true,
        mapped: true,
        perfect_skill_check: false,
        skill_check_mode: None,
        sample_age_us: 0,
        sample_us,
        skill_check_delay_ms: 0,
    }

}

#[test]
fn an_inactive_gap_does_not_forget_a_submitted_check() {

    let mut engine = GeneratorSkillCheckEngine::default();
    engine.commit(7);
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            active: false,
            mapped: false,
            ..frame(170.0, 1_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    for (line, sample_us) in [(170.0, 10_000), (180.0, 15_000), (193.0, 20_000)] {
        assert_eq!(
            engine.update(frame(line, sample_us)),
            GeneratorSkillCheckDecision::Hold
        );
    }
    assert_eq!(engine.status(7), Some(GeneratorSkillCheckStatus::Submitted));
    for (line, sample_us, expected) in [
        (170.0, 30_000, GeneratorSkillCheckDecision::Hold),
        (180.0, 35_000, GeneratorSkillCheckDecision::Hold),
        (193.0, 40_000, GeneratorSkillCheckDecision::Fire),
    ] {
        assert_eq!(
            engine.update(GeneratorSkillCheckFrame {
                generation: 8,
                ..frame(line, sample_us)
            }),
            expected
        );
    }

}

#[test]
fn uses_the_candidate_target_interval_instead_of_rotation_equality() {

    let mut engine = GeneratorSkillCheckEngine::default();

    for (line, sample_us) in [
        (30.0, 10_000),
        (60.0, 15_000),
        (90.0, 20_000),
        (120.0, 25_000),
        (150.0, 30_000),
        (180.0, 35_000),
    ] {
        assert_eq!(
            engine.update(frame(line, sample_us)),
            GeneratorSkillCheckDecision::Hold
        );
    }
    assert_eq!(
        engine.update(frame(193.0, 40_000)),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn perfect_mode_uses_the_narrower_candidate_interval() {

    let mut engine = GeneratorSkillCheckEngine::default();
    let perfect_frame = |line_degrees, sample_us| GeneratorSkillCheckFrame {
        perfect_skill_check: true,
        ..frame(line_degrees, sample_us)
    };

    for (line, sample_us) in [(170.0, 10_000), (180.0, 15_000), (190.0, 20_000)] {
        assert_eq!(
            engine.update(perfect_frame(line, sample_us)),
            GeneratorSkillCheckDecision::Hold
        );
    }
    assert_eq!(
        engine.update(perfect_frame(193.0, 25_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(perfect_frame(194.0, 30_000)),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn delay_requires_the_marker_to_remain_inside_before_firing() {

    let mut engine = GeneratorSkillCheckEngine::default();
    let delayed_frame = |line_degrees, sample_us| GeneratorSkillCheckFrame {
        skill_check_delay_ms: 10,
        ..frame(line_degrees, sample_us)
    };

    for (line, sample_us) in [
        (170.0, 1_000),
        (180.0, 5_000),
        (190.0, 10_000),
        (192.0, 15_000),
        (193.0, 20_000),
    ] {
        assert_eq!(
            engine.update(delayed_frame(line, sample_us)),
            GeneratorSkillCheckDecision::Hold
        );
    }
    assert_eq!(
        engine.update(delayed_frame(194.0, 25_000)),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn holds_when_assistance_is_disabled_or_generator_is_out_of_range() {

    for blocked in [
        GeneratorSkillCheckFrame { enabled: false, ..frame(193.0, 20_000) },
        GeneratorSkillCheckFrame { in_generator_range: false, ..frame(193.0, 20_000) },
    ] {

        let mut engine = GeneratorSkillCheckEngine::default();

        assert_eq!(
            engine.update(frame(170.0, 10_000)),
            GeneratorSkillCheckDecision::Hold
        );
        assert_eq!(
            engine.update(frame(180.0, 15_000)),
            GeneratorSkillCheckDecision::Hold
        );
        assert_eq!(engine.update(blocked), GeneratorSkillCheckDecision::Hold);

    }

}

#[test]
fn does_not_fire_on_the_zero_degree_pre_animation_frame() {

    let mut engine = GeneratorSkillCheckEngine::default();
    let idle_frame = GeneratorSkillCheckFrame {
        goal_degrees: Some(0.0),
        line_degrees: Some(0.0),
        ..frame(0.0, 10_000)
    };

    assert_eq!(engine.update(idle_frame), GeneratorSkillCheckDecision::Hold);
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            sample_us: 18_000,
            ..idle_frame
        }),
        GeneratorSkillCheckDecision::Hold
    );

}

#[test]
fn fires_when_the_observed_line_enters_the_candidate_target() {

    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(170.0, 10_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(180.0, 15_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(193.0, 20_000)),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn waits_for_an_observed_hit_instead_of_predicting_early() {

    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(180.0, 10_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(187.0, 14_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(190.0, 18_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(191.0, 22_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(192.0, 26_000)),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn separation_without_two_motion_samples_does_not_arm() {

    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(70.0, 10_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(90.0, 20_000)),
        GeneratorSkillCheckDecision::Hold
    );

}

#[test]
fn ignores_the_opposite_side_of_the_circle_and_invalid_contracts() {

    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(270.0, 10_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            mapped: false,
            ..frame(90.0, 20_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            local_is_survivor: false,
            ..frame(90.0, 30_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );

}

#[test]
fn latches_one_committed_input_per_qte_generation() {

    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(170.0, 5_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(180.0, 7_500)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(193.0, 10_000)),
        GeneratorSkillCheckDecision::Fire
    );
    engine.commit(7);
    assert_eq!(
        engine.update(frame(90.0, 11_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            active: false,
            ..frame(90.0, 12_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            generation: 8,
            line_degrees: Some(170.0),
            ..frame(90.0, 13_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            generation: 8,
            line_degrees: Some(180.0),
            ..frame(90.0, 18_000)
        }),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(GeneratorSkillCheckFrame {
            generation: 8,
            ..frame(193.0, 23_000)
        }),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn an_uncommitted_engine_decision_can_be_proposed_again() {

    let mut engine = GeneratorSkillCheckEngine::default();

    assert_eq!(
        engine.update(frame(170.0, 5_000)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(180.0, 7_500)),
        GeneratorSkillCheckDecision::Hold
    );
    assert_eq!(
        engine.update(frame(193.0, 10_000)),
        GeneratorSkillCheckDecision::Fire
    );
    assert_eq!(
        engine.update(frame(193.0, 11_000)),
        GeneratorSkillCheckDecision::Fire
    );

}

#[test]
fn pausing_preserves_submitted_and_cancelled_generation_latches() {

    for submitted in [false, true] {

        let mut engine = GeneratorSkillCheckEngine::default();
        engine.update(frame(170.0, 10_000));
        if submitted {
            engine.commit(7);
        } else {
            engine.cancel();
        }
        engine.pause();
        let status = if submitted {
            GeneratorSkillCheckStatus::Submitted
        } else {
            GeneratorSkillCheckStatus::Cancelled
        };
        assert_eq!(engine.status(7), Some(status));
        for (line, at) in [(170.0, 30_000), (180.0, 35_000), (193.0, 40_000)] {
            assert_eq!(
                engine.update(frame(line, at)),
                GeneratorSkillCheckDecision::Hold
            );
        }
        engine.update(GeneratorSkillCheckFrame { active: false, ..frame(0.0, 45_000) });
        for (line, at, expected) in [
            (170.0, 50_000, GeneratorSkillCheckDecision::Hold),
            (180.0, 55_000, GeneratorSkillCheckDecision::Hold),
            (193.0, 60_000, GeneratorSkillCheckDecision::Fire),
        ] {
            assert_eq!(
                engine.update(GeneratorSkillCheckFrame {
                    generation: 8,
                    ..frame(line, at)
                }),
                expected
            );
        }

    }

}

#[test]
fn selected_skill_check_modes_use_distinct_vd_zones() {

    for (mode, expected) in [
        (SkillCheckMode::Perfect, (104.0, 114.0)),
        (SkillCheckMode::Legit, (120.0, 155.0)),
    ] {

        let mut engine = GeneratorSkillCheckEngine::default();
        let sample = GeneratorSkillCheckFrame { skill_check_mode: Some(mode), ..frame(170.0, 1_000) };
        assert_eq!(engine.target_window(sample), expected);
        assert_eq!(engine.update(sample), GeneratorSkillCheckDecision::Hold);
        assert_eq!(
            engine.update(GeneratorSkillCheckFrame {
                ..frame(180.0, 6_000)
            }),
            GeneratorSkillCheckDecision::Hold
        );
        assert_eq!(
            engine.update(GeneratorSkillCheckFrame {
                ..frame(195.0, 11_000)
            }),
            if mode == SkillCheckMode::Perfect {
                GeneratorSkillCheckDecision::Fire
            } else {
                GeneratorSkillCheckDecision::Hold
            }
        );
        if mode == SkillCheckMode::Legit {
            assert_eq!(
                engine.update(frame(212.0, 16_000)),
                GeneratorSkillCheckDecision::Fire
            );
        }

    }

}

#[test]
fn randomize_selects_once_per_generation_and_keeps_the_committed_latch() {

    let mut engine = GeneratorSkillCheckEngine::default();
    let mut starts = std::collections::BTreeSet::new();
    for generation in 1..=64 {

        let sample = GeneratorSkillCheckFrame {
            generation,
            skill_check_mode: Some(SkillCheckMode::Randomize),
            ..frame(170.0, generation * 1_000)
        };
        let window = engine.target_window(sample);
        assert!(
            window.0 >= 124.0,
            "random target starts outside the safe Legit interior: {window:?}"
        );
        assert!(
            window.1 <= 151.0,
            "random target ends outside the safe Legit interior: {window:?}"
        );
        assert!((window.1 - window.0 - 10.0).abs() < 0.0001);
        starts.insert((window.0 * 1_000.0) as u32);
        engine.pause();
        for time in 1..=5 {
            assert_eq!(
                engine.target_window(GeneratorSkillCheckFrame {
                    sample_us: sample.sample_us + time * 1_000,
                    ..sample
                }),
                window
            );
        }
        engine.commit(generation);
        assert_eq!(engine.update(sample), GeneratorSkillCheckDecision::Hold);

    }
    assert!(
        starts.len() > 16,
        "randomize repeated too few safe Legit positions: {}",
        starts.len()
    );

}
