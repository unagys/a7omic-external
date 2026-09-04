use super::*;

fn advance(
    local: &mut PlayerSnapshot,
    roster: &mut PlayerRosterSnapshot,
    world: &mut WorldSnapshot,
    ms: u64,
) {
    local.updated_at_ms = ms;
    local.state_updated_at_ms = ms;
    roster.updated_at_ms = ms;
    for player in Arc::make_mut(&mut roster.players) {
        player.updated_at_ms = ms;
        player.state_updated_at_ms = ms;
    }
    world.updated_at_ms = ms;
    world.sequence += 1;
}

fn started(
    action: Action,
    mode: Mode,
    now: Instant,
) -> (
    ActionRuntime,
    Host,
    ViolenceDistrictSettings,
    PlayerSnapshot,
    PlayerRosterSnapshot,
    WorldSnapshot,
    Offer,
) {
    let (mut runtime, settings, mut local, mut roster, mut world, offers) =
        priority_fixture(Action::SelfHeal, mode, now);
    runtime.active = None;
    runtime.consumed.clear();
    let offer = if action == Action::Pallet {
        offers[1]
    } else {
        Offer {
            key: Some(0x01),
            ..offers[0]
        }
    };
    let target = if action == Action::Pallet {
        Target::World(world.entities[1].key)
    } else {
        Target::Player(local.key, local.character_address)
    };
    let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
    let mut host = Host::default();
    assert!(
        runtime
            .start(&mut host, &settings, offer, target, feedback, now)
            .unwrap()
    );
    let submitted_ms = crate::shared::time::unix_ms();
    runtime
        .active
        .as_mut()
        .unwrap()
        .feedback
        .submitted(submitted_ms);
    advance(&mut local, &mut roster, &mut world, submitted_ms);
    (runtime, host, settings, local, roster, world, offer)
}

#[test]
fn pallet_prompt_disappearance_keeps_the_delayed_drop_feedback_window() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
        started(Action::Pallet, Mode::Press, now);
    let at_ms = local.updated_at_ms;
    advance(&mut local, &mut roster, &mut world, at_ms + 20);
    let hidden = sample(&local, &[], now + Duration::from_millis(20));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            hidden.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(
        runtime.active.is_some(),
        "prompt disappearance must not discard submitted feedback"
    );
    assert!(
        !runtime.busy(),
        "waiting for feedback must not own gameplay input"
    );
    assert!(runtime.qte_allowed());
    runtime.observed = Some(hidden.clone());
    assert_eq!(runtime.context(hidden.observed_at), None);
    assert!(runtime.last_result.is_none());
    advance(&mut local, &mut roster, &mut world, at_ms + 60);
    Arc::make_mut(&mut world.entities)[1].pallet_state = Some(PalletState::Dropped);
    let dropped = sample(&local, &[], now + Duration::from_millis(60));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&dropped),
            dropped.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert_eq!(
        runtime.last_result,
        Some("Selected pallet became dropped; input attribution is unconfirmed")
    );
    assert_eq!(host.inputs, [Input::Press(0x20)]);
}

#[test]
fn self_heal_releases_input_but_keeps_the_delayed_health_feedback_window() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, offer) =
        started(Action::SelfHeal, Mode::Hold, now);
    let at_ms = local.updated_at_ms;
    advance(&mut local, &mut roster, &mut world, at_ms + 20);
    let mut healing = sample(&local, &[offer], now + Duration::from_millis(20));
    healing.progress = Some(Action::SelfHeal);
    healing.progress_visible = true;
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&healing),
            healing.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.as_ref().unwrap().acknowledged);
    advance(&mut local, &mut roster, &mut world, at_ms + 40);
    let hidden = sample(&local, &[], now + Duration::from_millis(40));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            hidden.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(
        runtime.active.is_some(),
        "progress disappearance must not discard submitted feedback"
    );
    assert!(runtime.active.as_ref().unwrap().hold.is_none());
    assert!(!runtime.busy());
    assert!(runtime.qte_allowed());
    runtime.observed = Some(hidden.clone());
    assert_eq!(runtime.context(hidden.observed_at), None);
    assert!(runtime.last_result.is_none());
    advance(&mut local, &mut roster, &mut world, at_ms + 80);
    local.life_state = PlayerLifeState::Alive;
    local.health = 100.0;
    let healthy = sample(&local, &[], now + Duration::from_millis(80));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&healthy),
            healthy.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert_eq!(
        runtime.last_result,
        Some("Selected player became healthy; healing attribution is unconfirmed")
    );
    assert_eq!(
        host.inputs,
        [Input::Hold(0x01), Input::Renew(42), Input::Release(42)]
    );
}

#[test]
fn recovery_to_injured_releases_the_hold_with_or_without_the_prompt() {
    for prompt_visible in [true, false] {
        let now = Instant::now();
        let (mut runtime, mut host, settings, mut local, mut roster, mut world, offer) =
            started(Action::SelfHeal, Mode::Hold, now);
        let at_ms = local.updated_at_ms;
        local.life_state = PlayerLifeState::Downed;
        let target = Target::Player(local.key, local.character_address);
        let mut feedback = Feedback::capture(target, &local, &roster, Some(&world), at_ms);
        feedback.submitted(at_ms);
        runtime.active.as_mut().unwrap().feedback = feedback;

        if !prompt_visible {
            advance(&mut local, &mut roster, &mut world, at_ms + 20);
            let hidden = sample(&local, &[], now + Duration::from_millis(20));
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&hidden),
                    hidden.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.outcome_until.is_some());
            assert!(runtime.active.as_ref().unwrap().hold.is_none());
            assert!(runtime.last_result.is_none());
        }

        advance(&mut local, &mut roster, &mut world, at_ms + 40);
        local.life_state = PlayerLifeState::Injured;
        local.health = 50.0;
        let offers = if prompt_visible {
            vec![offer]
        } else {
            Vec::new()
        };
        let recovered = sample(&local, &offers, now + Duration::from_millis(40));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&recovered),
                recovered.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.is_none());
        assert!(runtime.outcome_until.is_none());
        assert!(!runtime.busy());
        assert!(runtime.qte_allowed());
        assert!(!runtime.ready(offer, recovered.observed_at));
        assert_eq!(
            runtime.last_result,
            Some("Selected player recovered from downed; healing attribution is unconfirmed")
        );
        assert_eq!(host.inputs, [Input::Hold(0x01), Input::Release(42)]);
    }
}

#[test]
fn missing_pallet_outcome_expires_without_an_input_replay_or_success() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
        started(Action::Pallet, Mode::Press, now);
    let expires = runtime.active.as_ref().unwrap().expires_at();
    let at_ms = local.updated_at_ms;
    advance(&mut local, &mut roster, &mut world, at_ms + 20);
    let hidden = sample(&local, &[], now + Duration::from_millis(20));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            hidden.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_some());
    advance(&mut local, &mut roster, &mut world, at_ms + 2_000);
    let expired = sample(&local, &[], expires);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&expired),
            expires,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert!(runtime.last_result.unwrap().starts_with("Unknown outcome:"));
    assert_eq!(host.inputs, [Input::Press(0x20)]);
}

#[test]
fn outcome_wait_rejects_replaced_disabled_stale_or_unreadable_evidence() {
    for blocked in 0..8 {
        let now = Instant::now();
        let (mut runtime, mut host, mut settings, mut local, mut roster, mut world, offer) =
            started(Action::Pallet, Mode::Press, now);
        let at_ms = local.updated_at_ms;
        advance(&mut local, &mut roster, &mut world, at_ms + 20);
        let hidden = sample(&local, &[], now + Duration::from_millis(20));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&hidden),
                hidden.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.is_some());
        advance(&mut local, &mut roster, &mut world, at_ms + 40);
        Arc::make_mut(&mut world.entities)[1].pallet_state = Some(PalletState::Dropped);
        let mut next = sample(&local, &[], now + Duration::from_millis(40));
        match blocked {
            0 => settings.world.auto_pallet = false,
            1 => settings.bindings.pallet.key = 0x45,
            2 => {
                next.offers = Arc::from([Offer {
                    generation: offer.generation + 1,
                    ..offer
                }])
            }
            3 => local.key.generation += 1,
            4 => next.read_span = __MAX_AGE + Duration::from_micros(1),
            5 => local.health = f32::NAN,
            6 => local.state_updated_at_ms = local.updated_at_ms + 1,
            _ => local.team_name = Some("Killer".into()),
        }
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&next),
                next.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(
            runtime.active.is_none(),
            "case {blocked} must retire the old attempt"
        );
        assert!(runtime.outcome_until.is_none());
        assert!(
            runtime.last_result.is_none(),
            "case {blocked} must not report a result from invalid evidence"
        );
        assert_eq!(host.inputs, [Input::Press(0x20)]);
    }
}

#[test]
fn a_higher_priority_action_can_take_over_an_outcome_wait() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
        started(Action::SelfHeal, Mode::Hold, now);
    let at_ms = local.updated_at_ms;
    advance(&mut local, &mut roster, &mut world, at_ms + 20);
    let hidden = sample(&local, &[], now + Duration::from_millis(20));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            hidden.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    advance(&mut local, &mut roster, &mut world, at_ms + 40);
    let offer = Offer {
        action: Action::Pallet,
        prompt: 0xb000,
        generation: 1,
        key: Some(0x20),
        mode: Some(Mode::Press),
        source: false,
    };
    let healing = sample(&local, &[offer], now + Duration::from_millis(40));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&healing),
            healing.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert!(!runtime.busy());
    let (next, target) = runtime
        .offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &healing,
            healing.observed_at,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(next, offer);
    let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
    runtime
        .start_offered(
            &mut host,
            &settings,
            next,
            target,
            feedback,
            Some(&world),
            healing.observed_at,
        )
        .unwrap();
    assert!(runtime.outcome_until.is_none());
    assert_eq!(
        host.inputs,
        [Input::Hold(0x01), Input::Release(42), Input::Press(0x20)]
    );
}

#[test]
fn repeated_empty_samples_do_not_extend_an_acknowledged_outcome_wait() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
        started(Action::SelfHeal, Mode::Hold, now);
    let at_ms = local.updated_at_ms;
    runtime.active.as_mut().unwrap().acknowledged = true;
    runtime.active.as_mut().unwrap().started = now - Duration::from_secs(20);
    let hidden = sample(&local, &[], now);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&hidden),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    let expires = runtime.outcome_until.unwrap();
    assert_eq!(expires, now + __ACK_TIMEOUT);
    for elapsed in [40, 80, 1_000, 1_999] {
        advance(&mut local, &mut roster, &mut world, at_ms + elapsed);
        let waiting = sample(&local, &[], now + Duration::from_millis(elapsed));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&waiting),
                waiting.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert_eq!(runtime.outcome_until, Some(expires));
        assert!(!runtime.busy());
    }
    advance(&mut local, &mut roster, &mut world, at_ms + 2_000);
    let expired = sample(&local, &[], expires);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&expired),
            expires,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert!(runtime.last_result.unwrap().starts_with("Unknown outcome:"));
    assert_eq!(host.inputs, [Input::Hold(0x01), Input::Release(42)]);
}

#[test]
fn a_failed_release_does_not_claim_that_input_is_free_for_outcome_waiting() {
    let now = Instant::now();
    let (mut runtime, mut host, settings, local, roster, world, _) =
        started(Action::SelfHeal, Mode::Hold, now);
    host.fail_release = true;
    let hidden = sample(&local, &[], now);
    assert_eq!(
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&hidden),
                now,
                local.updated_at_ms
            )
            .unwrap_err(),
        "release failed"
    );
    assert!(runtime.busy());
    assert!(runtime.outcome_until.is_none());
    assert_eq!(runtime.active.as_ref().unwrap().hold, Some(42));
    host.fail_release = false;
    runtime.pause(&mut host).unwrap();
    assert!(runtime.active.is_none());
    assert!(runtime.outcome_until.is_none());
}

#[test]
fn a_lower_priority_repair_offer_does_not_discard_pending_health_or_drop_feedback() {
    for action in [Action::Pallet, Action::SelfHeal] {
        let now = Instant::now();
        let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
            started(action, Mode::Hold, now);
        let at_ms = local.updated_at_ms;
        advance(&mut local, &mut roster, &mut world, at_ms + 20);
        let hidden = sample(&local, &[], now + Duration::from_millis(20));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&hidden),
                hidden.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        let sent = host.inputs.len();
        let offer = Offer {
            action: Action::Repair,
            prompt: 0xc000,
            generation: 1,
            key: Some(0x01),
            mode: Some(Mode::Hold),
            source: false,
        };
        advance(&mut local, &mut roster, &mut world, at_ms + 40);
        let repair = sample(&local, &[offer], now + Duration::from_millis(40));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&repair),
                repair.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.is_some());
        assert!(runtime.outcome_until.is_some());
        assert!(!runtime.busy());
        assert_eq!(host.inputs.len(), sent);
        assert!(runtime.last_result.is_none());
    }
}

#[test]
fn independent_ui_errors_do_not_hide_fresh_target_outcomes_after_input_is_released() {
    use super::super::super::__action_prompt::ReadError;

    for action in [Action::Pallet, Action::SelfHeal] {
        for issue in [
            Issue::PromptRoot(ReadError::Discovery(0xd000)),
            Issue::Prompt {
                address: 0xd000,
                action: Action::Repair,
                error: ReadError::Text(0xd010),
            },
            Issue::Progress(ReadError::Text(0xd020)),
            Issue::SkillCheck(ReadError::Visibility(0xd030)),
        ] {
            let now = Instant::now();
            let (mut runtime, mut host, settings, mut local, mut roster, mut world, _) =
                started(action, Mode::Hold, now);
            let at_ms = local.updated_at_ms;
            advance(&mut local, &mut roster, &mut world, at_ms + 20);
            let hidden = sample(&local, &[], now + Duration::from_millis(20));
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&hidden),
                    hidden.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();
            let sent = host.inputs.len();
            advance(&mut local, &mut roster, &mut world, at_ms + 40);
            let mut damaged_ui = sample(&local, &[], now + Duration::from_millis(40));
            damaged_ui.issues = Arc::from([issue]);
            damaged_ui.reliable = false;
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&damaged_ui),
                    damaged_ui.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.active.is_some());
            advance(&mut local, &mut roster, &mut world, at_ms + 80);
            if action == Action::Pallet {
                Arc::make_mut(&mut world.entities)[1].pallet_state = Some(PalletState::Dropped);
            } else {
                local.life_state = PlayerLifeState::Alive;
                local.health = 100.0;
            }
            damaged_ui.observed_at = now + Duration::from_millis(80);
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&damaged_ui),
                    damaged_ui.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.active.is_none());
            assert!(
                runtime
                    .last_result
                    .unwrap()
                    .contains("attribution is unconfirmed")
            );
            assert_eq!(host.inputs.len(), sent);
        }
    }
}

#[test]
fn cancellation_wins_over_a_simultaneous_health_transition() {
    for change in 0..5 {
        let now = Instant::now();
        let (mut runtime, mut host, mut settings, mut local, mut roster, mut world, offer) =
            started(Action::SelfHeal, Mode::Hold, now);
        let at_ms = local.updated_at_ms;
        advance(&mut local, &mut roster, &mut world, at_ms + 20);
        local.life_state = PlayerLifeState::Alive;
        local.health = 100.0;
        let mut next = offer;
        match change {
            0 => settings.world.auto_self_heal = false,
            1 => settings.bindings.self_heal.key = 0x45,
            2 => next.generation += 1,
            3 => next.key = Some(0x45),
            _ => local.life_state = PlayerLifeState::Carried,
        }
        let observation = sample(&local, &[next], now + Duration::from_millis(20));
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                observation.observed_at,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.is_none(), "change {change}");
        assert!(
            runtime.last_result.is_none(),
            "a cancelled action must not report completion"
        );
        assert_eq!(host.inputs, [Input::Hold(0x01), Input::Release(42)]);
    }
}
