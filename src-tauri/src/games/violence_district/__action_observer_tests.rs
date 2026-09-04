use super::*;

fn observation(now: Instant, read_span: Duration) -> Observation {
    Observation {
        player: PlayerKey {
            player_address: 0x1000,
            generation: 1,
        },
        character: 0x2000,
        offers: Arc::from([]),
        issues: Arc::from([]),
        progress: None,
        progress_visible: false,
        skill_check_visible: false,
        reliable: true,
        observed_at: now,
        observed_at_ms: 1_000,
        read_span,
        gates: Arc::from([]),
    }
}

#[test]
fn observation_age_includes_the_complete_read_span() {
    let now = Instant::now();
    let sample = observation(now, Duration::from_millis(40));
    assert!(sample.fresh(now + Duration::from_millis(10)));
    assert!(!sample.fresh(now + Duration::from_millis(10) + Duration::from_micros(1)));
    assert!(!observation(now, __MAX_AGE + Duration::from_micros(1)).fresh(now));
}

#[test]
fn future_or_overflowing_action_samples_are_not_fresh() {
    let now = Instant::now();
    assert!(!observation(now + Duration::from_micros(1), Duration::ZERO).fresh(now));
    assert!(!observation(now, Duration::MAX).fresh(now + Duration::from_micros(1)));
}

#[test]
fn a_prompt_reused_for_recovery_gets_a_new_action_generation() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let binding = Binding {
        key: Some(0x01),
        mode: None,
        action: None,
    };
    let heal = read_offer(
        0x3000,
        Action::Heal,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    let recover = read_offer(
        0x3000,
        Action::SelfHeal,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_ne!(heal.generation, recover.generation);
}

#[test]
fn a_recovery_progress_signal_can_supply_a_self_heal_offer() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let binding = Binding {
        action: Some(Action::SelfHeal),
        ..Default::default()
    };
    let offer = read_offer(
        0x4000,
        Action::SelfHeal,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        offer,
        Offer {
            action: Action::SelfHeal,
            prompt: 0x4000,
            generation: 1,
            key: None,
            mode: None,
            source: false,
        }
    );
}

#[test]
fn only_actions_with_a_sustained_progress_ui_are_continuous() {
    for action in [
        Action::Repair,
        Action::Heal,
        Action::SelfHeal,
        Action::Rescue,
        Action::Gate,
        Action::Wiggle,
    ] {
        assert!(
            continuous(action),
            "{action:?} must be adoptable after automation is enabled"
        );
    }
    for action in [
        Action::SelfRescue,
        Action::Pallet,
        Action::Slide,
        Action::Vault,
        Action::Carry,
        Action::Hook,
        Action::Lunge,
    ] {
        assert!(
            !continuous(action),
            "{action:?} must not be synthesized from generic progress"
        );
    }
}

#[test]
fn an_unreadable_prompt_is_reported_without_discarding_an_independent_offer() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let error = ReadError::Text(0x3010);
    assert_eq!(
        read_offer(
            0x3000,
            Action::Pallet,
            Err(error),
            &mut active,
            &mut generation
        ),
        Err(Issue::Prompt {
            address: 0x3000,
            action: Action::Pallet,
            error
        })
    );
    assert!(active.is_empty());
    assert_eq!(generation, 0);
    let binding = Binding {
        key: Some(0x45),
        mode: Some(crate::settings::ViolenceDistrictInputMode::Hold),
        action: None,
    };
    let offer = read_offer(
        0x4000,
        Action::SelfHeal,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        offer,
        Offer {
            action: Action::SelfHeal,
            prompt: 0x4000,
            generation: 1,
            key: binding.key,
            mode: binding.mode,
            source: false,
        }
    );
    assert_eq!(active.len(), 1);
    assert!(!active.contains_key(&0x3000));
}

#[test]
fn a_read_error_cannot_rearm_the_same_visible_prompt_generation() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let binding = Binding {
        key: Some(0x20),
        mode: Some(crate::settings::ViolenceDistrictInputMode::Press),
        action: None,
    };
    let first = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    let retained = active[&0x3000];
    assert!(
        read_offer(
            0x3000,
            Action::Pallet,
            Err(ReadError::Text(0x3010)),
            &mut active,
            &mut generation
        )
        .is_err()
    );
    assert_eq!(active[&0x3000], retained);
    assert_eq!(generation, first.generation);
    assert_eq!(
        read_offer(
            0x3000,
            Action::Pallet,
            Ok(Some(binding)),
            &mut active,
            &mut generation
        ),
        Ok(Some(first))
    );
    assert_eq!(
        read_offer(
            0x3000,
            Action::Pallet,
            Ok(None),
            &mut active,
            &mut generation
        ),
        Ok(None)
    );
    let shown_again = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_ne!(shown_again.generation, first.generation);
    let changed = Binding {
        key: Some(0x45),
        ..binding
    };
    let rebound = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(changed)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_ne!(rebound.generation, shown_again.generation);
    assert_eq!(rebound.key, changed.key);
}

#[test]
fn read_issues_keep_the_action_stage_and_field_address() {
    assert_eq!(
        Issue::Mapping(ReadError::Name(0x2010)).to_string(),
        "current player UI mapping: instance name is unreadable at 0x2010"
    );
    assert_eq!(
        Issue::PromptRoot(ReadError::Discovery(0x3000)).to_string(),
        "action prompt discovery: UI discovery is incomplete at 0x3000"
    );
    assert_eq!(
        Issue::Prompt {
            address: 0x3000,
            action: Action::SelfHeal,
            error: ReadError::Text(0x3010)
        }
        .to_string(),
        "SelfHeal prompt 0x3000: text is unreadable at 0x3010"
    );
    assert_eq!(
        Issue::Progress(ReadError::Parent(0x4010)).to_string(),
        "action progress: ancestry is unreadable or changed at 0x4010"
    );
    assert_eq!(
        Issue::SkillCheck(ReadError::Visibility(0x5010)).to_string(),
        "skill-check visibility: visibility is unreadable or invalid at 0x5010"
    );
}

#[test]
fn incomplete_prompt_discovery_cannot_erase_the_uncertain_generation() {
    let mut active = HashMap::new();
    let mut generation = 0;
    let binding = Binding {
        key: Some(0x20),
        mode: None,
        action: None,
    };
    let first = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    let mut mapping = Mapping::default();
    mapping.prompt_error = Some(ReadError::Name(0x3010));
    retain_prompts(&mapping, &mut active);
    assert_eq!(active.len(), 1);
    assert_eq!(
        read_offer(
            0x3000,
            Action::Pallet,
            Ok(Some(binding)),
            &mut active,
            &mut generation
        ),
        Ok(Some(first))
    );
    mapping.prompt_error = None;
    retain_prompts(&mapping, &mut active);
    assert!(
        active.is_empty(),
        "only complete discovery can prove that this prompt was removed"
    );
    let returned = read_offer(
        0x3000,
        Action::Pallet,
        Ok(Some(binding)),
        &mut active,
        &mut generation,
    )
    .unwrap()
    .unwrap();
    assert_ne!(returned.generation, first.generation);
}
