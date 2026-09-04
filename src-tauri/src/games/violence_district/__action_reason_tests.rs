use super::*;

fn idle_fixture(
    now: Instant,
) -> (
    ActionRuntime,
    ViolenceDistrictSettings,
    PlayerSnapshot,
    PlayerRosterSnapshot,
    WorldSnapshot,
    [Offer; 2],
) {
    let (_, mut settings, local, roster, world, offers) =
        priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_vault = false;
    (
        ActionRuntime::default(),
        settings,
        local,
        roster,
        world,
        offers,
    )
}

#[test]
fn a_visible_pallet_prompt_survives_a_stale_world_snapshot() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, mut world, offers) = idle_fixture(now);
    world.updated_at_ms = local.updated_at_ms - 1_001;
    let observation = sample(&local, &offers[1..], now);
    assert_eq!(
        runtime.offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &observation,
            now,
            local.updated_at_ms
        ),
        Some((
            offers[1],
            Target::Prompt(offers[1].prompt, offers[1].generation)
        ))
    );
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(
        runtime
            .note()
            .contains("Pallet: Candidate ready; no input has been submitted")
    );
    assert!(
        runtime
            .note()
            .contains("Self Heal: No visible self-heal or recovery prompt")
    );
    assert!(!runtime.note().contains("Generator:"));
    assert!(!runtime.note().contains("game outcome is not confirmed"));
    assert!(!runtime.busy());
}

#[test]
fn action_reasons_use_the_same_role_state_and_target_checks_as_selection() {
    let now = Instant::now();
    let (runtime, settings, local, roster, world, offers) = idle_fixture(now);
    for (change, reason) in [
        (0, "Local motion snapshot is unavailable or stale"),
        (2, "Requires the Survivor role"),
    ] {
        let mut changed = local.clone();
        match change {
            0 => changed.updated_at_ms = local.updated_at_ms - 101,
            1 => changed.state_updated_at_ms = local.updated_at_ms - 101,
            2 => changed.team_name = Some("Spectator".into()),
            _ => changed.life_state = PlayerLifeState::Alive,
        }
        let observation = sample(&changed, &offers[..1], now);
        assert_eq!(
            runtime.offer_target(
                offers[0],
                &settings,
                &changed,
                &roster,
                Some(&world),
                now,
                local.updated_at_ms
            ),
            Err(reason)
        );
        assert!(!Action::SelfHeal.eligible(&changed, local.updated_at_ms));
        assert!(
            runtime
                .offered(
                    &settings,
                    &changed,
                    &roster,
                    Some(&world),
                    &observation,
                    now,
                    local.updated_at_ms
                )
                .is_none()
        );
    }
    for change in [1, 3] {
        let mut changed = local.clone();
        if change == 1 {
            changed.state_updated_at_ms = local.updated_at_ms - 101;
        } else {
            changed.life_state = PlayerLifeState::Alive;
        }
        let observation = sample(&changed, &offers[..1], now);
        assert_eq!(
            runtime.offer_target(
                offers[0],
                &settings,
                &changed,
                &roster,
                Some(&world),
                now,
                local.updated_at_ms,
            ),
            Ok(Target::Player(changed.key, changed.character_address))
        );
        assert!(!Action::SelfHeal.eligible(&changed, local.updated_at_ms));
        assert!(
            runtime
                .offered(
                    &settings,
                    &changed,
                    &roster,
                    Some(&world),
                    &observation,
                    now,
                    local.updated_at_ms,
                )
                .is_some()
        );
    }
    assert_eq!(
        runtime.offer_target(
            offers[0],
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Ok(Target::Player(local.key, local.character_address))
    );

    let mut downed = local.clone();
    downed.life_state = PlayerLifeState::Downed;
    downed.health = 0.0;
    assert_eq!(
        runtime.offer_target(
            offers[0],
            &settings,
            &downed,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms,
        ),
        Ok(Target::Player(downed.key, downed.character_address))
    );
}

#[test]
fn pallet_reasons_distinguish_missing_threat_range_and_used_state() {
    let now = Instant::now();
    let (runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let source = Offer {
        prompt: world.entities[1].key.address,
        generation: world.entities[1].key.generation,
        source: true,
        ..offers[1]
    };
    for (change, reason) in [
        (0, "No current Killer observation"),
        (1, "Killer is outside the automatic pallet threat range"),
        (4, "Current Killer position is unavailable"),
    ] {
        let mut players = roster.clone();
        let mut objects = world.clone();
        match change {
            0 => players.players = Arc::from([]),
            1 => {
                Arc::make_mut(&mut players.players)[1].position = Some(Vec3 {
                    z: 50.0,
                    ..Default::default()
                })
            }
            2 => Arc::make_mut(&mut objects.entities)[1].pallet_state = Some(PalletState::Dropped),
            3 => {
                Arc::make_mut(&mut objects.entities)[1].position = Vec3 {
                    z: 50.0,
                    ..Default::default()
                }
            }
            _ => Arc::make_mut(&mut players.players)[1].position = None,
        }
        assert_eq!(
            runtime.offer_target(
                source,
                &settings,
                &local,
                &players,
                Some(&objects),
                now,
                local.updated_at_ms
            ),
            Err(reason)
        );
        let prompt_result = runtime.offer_target(
            offers[1],
            &settings,
            &local,
            &players,
            Some(&objects),
            now,
            local.updated_at_ms,
        );
        if change == 1 {
            assert_eq!(prompt_result, Err(reason));
        } else {
            assert_eq!(
                prompt_result,
                Ok(Target::Prompt(offers[1].prompt, offers[1].generation))
            );
        }
        assert!(
            Action::Pallet
                .target(
                    &local,
                    &players,
                    Some(&objects),
                    &settings,
                    local.updated_at_ms,
                    None
                )
                .is_none()
        );
    }
    for change in 2..=3 {
        let mut objects = world.clone();
        if change == 2 {
            Arc::make_mut(&mut objects.entities)[1].pallet_state = Some(PalletState::Dropped);
        } else {
            Arc::make_mut(&mut objects.entities)[1].position = Vec3 {
                z: 50.0,
                ..Default::default()
            };
        }
        assert_eq!(
            runtime.offer_target(
                offers[1],
                &settings,
                &local,
                &roster,
                Some(&objects),
                now,
                local.updated_at_ms,
            ),
            Ok(Target::Prompt(offers[1].prompt, offers[1].generation))
        );
        assert!(
            Action::Pallet
                .target(
                    &local,
                    &roster,
                    Some(&objects),
                    &settings,
                    local.updated_at_ms,
                    None,
                )
                .is_none()
        );
    }
    assert_eq!(
        runtime.offer_target(
            offers[1],
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Ok(Target::World(world.entities[1].key))
    );

    let mut edge = roster.clone();
    Arc::make_mut(&mut edge.players)[1].position = Some(Vec3 {
        z: 16.0,
        ..Default::default()
    });
    assert_eq!(
        runtime.offer_target(
            offers[1],
            &settings,
            &local,
            &edge,
            Some(&world),
            now,
            local.updated_at_ms,
        ),
        Ok(Target::World(world.entities[1].key))
    );
}

#[test]
fn idle_reasons_preserve_unknown_outcome_retry_and_traversal_guards() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let offer = offers[1];
    runtime.record_unknown(&settings, offer, now);
    assert_eq!(
        runtime.offer_target(
            offer,
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Err("Input outcome unknown; waiting for a new prompt or binding")
    );
    runtime.uncertain.clear();
    let token = Token {
        prompt: offer.prompt,
        generation: offer.generation,
        target: Target::World(world.entities[1].key),
    };
    runtime.consumed.insert(Action::Pallet, (token, now));
    assert_eq!(
        runtime.offer_target(
            offer,
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Err("Input already submitted; waiting for the retry interval")
    );
    assert!(
        runtime
            .offer_target(
                Offer {
                    generation: 2,
                    ..offer
                },
                &settings,
                &local,
                &roster,
                Some(&world),
                now,
                local.updated_at_ms
            )
            .is_ok()
    );

    let (mut traversal, settings, local, world, offer) = fixture(now);
    traversal.active = None;
    traversal.consumed.clear();
    assert_eq!(
        traversal.offer_target(
            offer,
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms
        ),
        Err("Traversal is already latched; waiting for exit or retry")
    );
    assert_eq!(traversal.traversals.len(), 1);
}

#[test]
fn unreadable_prompts_are_not_reported_as_absent_or_allowed_to_block_other_offers() {
    use crate::games::violence_district::__action_prompt::ReadError;

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let mut observation = sample(&local, &offers[..1], now);
    observation.issues = Arc::from([Issue::Prompt {
        address: offers[1].prompt,
        action: Action::Pallet,
        error: ReadError::Text(0xa010),
    }]);
    assert_eq!(
        runtime.offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &observation,
            now,
            local.updated_at_ms
        ),
        Some((
            offers[0],
            Target::Player(local.key, local.character_address)
        ))
    );
    observation.offers = Arc::from([]);
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(
        runtime
            .note()
            .contains("Pallet: Action prompt could not be read")
    );
    assert!(
        runtime
            .note()
            .contains("Self Heal: No visible self-heal or recovery prompt")
    );
    observation.reliable = false;
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(runtime.note().contains("Action UI snapshot is unreliable"));
    assert!(!runtime.note().contains("No visible"));
}

#[test]
fn idle_note_cache_reuses_unchanged_text_and_drops_disabled_or_paused_reasons() {
    let now = Instant::now();
    let (mut runtime, mut settings, local, roster, world, _) = idle_fixture(now);
    let observation = sample(&local, &[], now);
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    let pointer = runtime.note().as_ptr();
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert_eq!(runtime.note().as_ptr(), pointer);
    settings.world.auto_pallet = false;
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(!runtime.note().contains("Pallet:"));
    assert!(runtime.note().contains("Self Heal:"));
    let mut host = Host::default();
    runtime.pause(&mut host).unwrap();
    assert_eq!(
        runtime.note(),
        "Paused: game input is not focused or is disabled"
    );
    assert!(host.inputs.is_empty());
    runtime.reset(&mut host).unwrap();
    assert_eq!(runtime.note(), "World actions disabled");
}

#[test]
fn every_enabled_interaction_has_its_own_idle_reason_without_claiming_submission() {
    let now = Instant::now();
    let (mut runtime, mut settings, local, roster, world, _) = idle_fixture(now);
    settings.world.auto_generator = true;
    settings.world.auto_heal_teammates = true;
    settings.world.auto_unhook = true;
    settings.world.auto_self_unhook = true;
    settings.world.auto_vault = true;
    settings.world.auto_open_exit_gate = true;
    settings.combat.auto_carry = true;
    settings.combat.auto_hook = true;
    settings.combat.lunge_assist = true;
    settings.player.auto_wiggle = true;
    let observation = sample(&local, &[], now);
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    for name in [
        "Generator",
        "Teammate Heal",
        "Self Heal",
        "Unhook",
        "Self Unhook",
        "Pallet",
        "Pallet Slide",
        "Vault",
        "Exit Gate",
        "Carry",
        "Hook",
        "Wiggle",
        "Lunge",
    ] {
        assert!(
            runtime.note().contains(format!("{name}: ").as_str()),
            "missing {name}: {}",
            runtime.note()
        );
    }
    assert!(!runtime.note().contains("submitted"));
    assert!(!runtime.busy());
}

#[test]
fn stale_and_replaced_prompt_snapshots_never_become_current_idle_evidence() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = idle_fixture(now);
    let mut observation = sample(&local, &offers, now - __MAX_AGE - Duration::from_millis(1));
    assert!(
        runtime
            .offered(
                &settings,
                &local,
                &roster,
                Some(&world),
                &observation,
                now,
                local.updated_at_ms
            )
            .is_none()
    );
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(
        runtime
            .note()
            .contains("Current action prompts are unavailable or stale")
    );
    observation.observed_at = now;
    observation.character += 1;
    runtime.observed = Some(observation.clone());
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    assert!(
        runtime
            .note()
            .contains("Action prompts belong to another player or character")
    );
    assert!(!runtime.note().contains("Ready"));
}

#[test]
fn a_recovered_self_heal_offer_still_submits_input_and_replaces_the_old_idle_note() {
    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = idle_fixture(now);
    runtime.observed = Some(sample(&local, &[], now));
    runtime.report_idle(
        &settings,
        &local,
        &roster,
        Some(&world),
        None,
        now,
        local.updated_at_ms,
    );
    let mut notes = crate::games::violence_district::__action_status::Notes::default();
    notes.update(
        [None, None, None, Some(runtime.note())],
        std::array::from_fn(|_| Ok(())),
        [None; 6],
    );
    assert!(
        notes
            .text()
            .contains("Self Heal: No visible self-heal or recovery prompt")
    );
    let observation = sample(&local, &offers[..1], now);
    let (offer, target) = runtime
        .offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &observation,
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(target, Target::Player(local.key, local.character_address));
    let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
    let mut host = Host::default();
    assert!(
        runtime
            .start(&mut host, &settings, offer, target, feedback, now)
            .unwrap()
    );
    assert_eq!(host.inputs, vec![Input::Hold(0x20)]);
    notes.update(
        [None, None, None, Some(runtime.note())],
        std::array::from_fn(|_| Ok(())),
        [None; 6],
    );
    assert!(!notes.text().contains("No visible"));
    assert!(
        notes
            .text()
            .contains("Input submitted; game outcome is not confirmed")
    );
}
