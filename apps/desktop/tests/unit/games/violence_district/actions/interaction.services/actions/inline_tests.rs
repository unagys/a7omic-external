use super::super::gate_power::Gate;
use super::*;
use crate::process::{ProcessError, ProcessIo, ProcessMemory, ProcessWrite, TargetProcess};
use crate::services::players::{PlayerLifeState, PlayerRosterStatus};
use crate::services::world::{PalletState, WorldEntitySnapshot};
use crate::shared::frame::DepthMesh;
use crate::shared::shared_math::Mat3;

mod outcomes {
    use super::*;

    fn advance(local: &mut PlayerSnapshot, roster: &mut PlayerRosterSnapshot, world: &mut WorldSnapshot, ms: u64) {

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
    ) -> (ActionRuntime, Host, ViolenceDistrictSettings, PlayerSnapshot, PlayerRosterSnapshot, WorldSnapshot, Offer)
    {

        let (mut runtime, settings, mut local, mut roster, mut world, offers) =
            priority_fixture(Action::SelfHeal, mode, now);
        runtime.active = None;
        runtime.consumed.clear();
        let offer = if action == Action::Pallet {
            Offer {
                prompt: world.entities[1].key.address,
                generation: world.entities[1].key.generation,
                source: true,
                ..offers[1]
            }
        } else {
            Offer { key: Some(0x01), ..offers[0] }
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
        runtime.active.as_mut().unwrap().feedback.submitted(submitted_ms);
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
    fn a_heuristic_player_transition_cannot_end_its_own_visible_action() {

        for action in [Action::Heal, Action::Rescue] {

            let now = Instant::now();
            let (mut runtime, mut settings, local, mut roster, world, _) =
                priority_fixture(Action::Heal, Mode::Hold, now);
            runtime.active = None;
            runtime.consumed.clear();
            settings.world.auto_heal_teammates = action == Action::Heal;
            settings.world.auto_unhook = action == Action::Rescue;
            let target_player = &mut Arc::make_mut(&mut roster.players)[0];
            target_player.life_state = if action == Action::Heal {
                PlayerLifeState::Injured
            } else {
                PlayerLifeState::Hooked
            };
            target_player.health = 50.0;
            let target = Target::Player(target_player.key, target_player.character_address);
            let offer = Offer {
                action,
                prompt: 0xd000,
                generation: 1,
                key: Some(0x01),
                mode: Some(Mode::Hold),
                source: false,
            };
            let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
            let mut host = Host::default();
            assert!(
            runtime
                .start(&mut host, &settings, offer, target, feedback, now)
                .unwrap()
        );
            let submitted_ms = crate::shared::time::unix_ms();
            let mut local = local;
            let mut world = world;
            advance(&mut local, &mut roster, &mut world, submitted_ms + 20);
            let target_player = &mut Arc::make_mut(&mut roster.players)[0];
            target_player.life_state = PlayerLifeState::Alive;
            target_player.health = 100.0;
            let mut visible = sample(&local, &[offer], now + Duration::from_millis(20));
            visible.progress = Some(action);
            visible.progress_visible = true;

            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&visible),
                    visible.observed_at,
                    local.updated_at_ms,
                )
                .unwrap();

            assert!(runtime.active.is_some(), "{action:?}");
            assert!(runtime.last_result.is_none(), "{action:?}");
            assert_eq!(host.inputs, [Input::Hold(0x01), Input::Renew(42)]);

        }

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
            let offers = if prompt_visible { vec![offer] } else { Vec::new() };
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
                4 => next.read_span = __max_age + Duration::from_micros(1),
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
            .offered(&settings, &local, &roster, Some(&world), &healing, healing.observed_at, local.updated_at_ms)
            .unwrap();
        assert_eq!(next, offer);
        let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
        runtime
            .start_offered(&mut host, &settings, next, target, feedback, Some(&world), healing.observed_at)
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
        assert_eq!(expires, now + __ack_timeout);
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
        let (mut runtime, mut host, settings, local, roster, world, _) = started(Action::SelfHeal, Mode::Hold, now);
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

        use super::super::super::action_prompt::ReadError;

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
}

mod repair {
    use super::*;

    fn update(
        runtime: &mut ActionRuntime,
        host: &mut Host,
        settings: &ViolenceDistrictSettings,
        world: &WorldSnapshot,
        offers: &[Offer],
    ) -> Result<(), String> {

        let now = Instant::now();
        let local = host.local.as_ref().unwrap();
        runtime.observe_for_test(Some(sample(local, offers, now)));
        runtime.update_actions(host, settings, Some(world), None, true, now, &mut None)

    }

    #[test]
    fn movement_releases_repair_and_rearms_the_same_prompt_without_a_delay() {

        let (mut runtime, _, local, roster, world, offers) =
            priority_fixture(Action::Repair, Mode::Hold, Instant::now());
        let mut settings = ViolenceDistrictSettings::default();
        settings.world.auto_generator = true;
        let mut host = Host {
            moving: true,
            local: Some(local),
            roster,
            ..Default::default()
        };

        update(&mut runtime, &mut host, &settings, &world, &offers[..1]).unwrap();
        assert_eq!(host.inputs, vec![Input::Release(42)]);
        assert!(runtime.active.is_none());
        assert!(!runtime.consumed.contains_key(&Action::Repair));

        host.moving = false;
        update(&mut runtime, &mut host, &settings, &world, &offers[..1]).unwrap();
        assert_eq!(host.inputs, vec![Input::Release(42), Input::Hold(0x20)]);
        assert_eq!(runtime.active.as_ref().unwrap().offer, offers[0]);

    }

    #[test]
    fn movement_blocks_repair_start_without_blocking_pallet_defense() {

        let (mut runtime, mut settings, local, roster, world, offers) =
            priority_fixture(Action::Repair, Mode::Hold, Instant::now());
        runtime.active = None;
        runtime.consumed.clear();
        settings.world.auto_heal_teammates = false;
        settings.world.auto_self_heal = false;
        let mut host = Host {
            moving: true,
            local: Some(local),
            roster,
            ..Default::default()
        };

        update(&mut runtime, &mut host, &settings, &world, &offers).unwrap();
        assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Pallet
    );
        assert_eq!(host.inputs, vec![Input::Press(0x20)]);

    }

    #[test]
    fn a_failed_movement_release_retains_the_hold_and_retry_receipt() {

        let (mut runtime, _, local, roster, world, offers) =
            priority_fixture(Action::Repair, Mode::Hold, Instant::now());
        let mut settings = ViolenceDistrictSettings::default();
        settings.world.auto_generator = true;
        let mut host = Host {
            moving: true,
            fail_release: true,
            local: Some(local),
            roster,
            ..Default::default()
        };

        assert_eq!(
        update(&mut runtime, &mut host, &settings, &world, &offers[..1]),
        Err("release failed".into())
    );
        assert_eq!(runtime.active.as_ref().unwrap().hold, Some(42));
        assert!(runtime.consumed.contains_key(&Action::Repair));
        assert_eq!(host.inputs, vec![Input::Release(42)]);

    }

    #[test]
    fn movement_alone_does_not_erase_an_unknown_dispatch() {

        let (mut runtime, _, local, roster, world, offers) =
            priority_fixture(Action::Repair, Mode::Hold, Instant::now());
        let mut settings = ViolenceDistrictSettings::default();
        settings.world.auto_generator = true;
        runtime.active = None;
        runtime.consumed.clear();
        runtime.record_unknown(&settings, offers[0], Instant::now());
        let mut host = Host {
            moving: true,
            local: Some(local),
            roster,
            ..Default::default()
        };

        update(&mut runtime, &mut host, &settings, &world, &offers[..1]).unwrap();
        host.moving = false;
        update(&mut runtime, &mut host, &settings, &world, &offers[..1]).unwrap();
        assert!(runtime.uncertain.contains_key(&Action::Repair));
        assert!(host.inputs.is_empty());

    }
}

struct NoMemory;

impl ProcessIo for NoMemory {
    fn read_bytes(&self, _address: usize, _buffer: &mut [u8]) -> Result<(), ProcessError> {

        panic!("action maintenance must use its existing snapshots")

    }
}

impl ProcessWrite for NoMemory {
    fn write_bytes(&self, _address: usize, _buffer: &[u8]) -> Result<(), ProcessError> {

        panic!("action maintenance must not write process memory")

    }
}

#[derive(Debug, PartialEq)]
enum Input {
    Press(u16),
    Hold(u16),
    Release(u64),
    Renew(u64),
}

#[derive(Default)]
struct Host {
    moving: bool,
    local: Option<PlayerSnapshot>,
    roster: PlayerRosterSnapshot,
    fail_release: bool,
    fail_input: bool,
    released: Vec<u64>,
    reject_input: bool,
    submitted_at: Option<Instant>,
    inputs: Vec<Input>,
}

impl GameModifierHost for Host {
    fn movement_pressed(&self) -> bool {

        self.moving

    }

    fn local_player(&self) -> Option<PlayerSnapshot> {

        self.local.clone()

    }

    fn player_roster(&self) -> PlayerRosterSnapshot {

        self.roster.clone()

    }

    fn process(&self) -> &dyn ProcessMemory {

        &NoMemory

    }

    fn data_model(&self) -> usize {

        0

    }

    fn workspace(&self) -> usize {

        0

    }

    fn clone_reader(&self) -> Result<TargetProcess, String> {

        panic!("no discovery in this fixture")

    }

    fn renew_hold(&mut self, token: u64) -> Result<bool, String> {

        self.inputs.push(Input::Renew(token));
        Ok(true)

    }

    fn press_key(&mut self, key: u16, _release_ms: u16) -> Result<bool, String> {

        self.inputs.push(Input::Press(key));
        if self.fail_input {
            return Err("input receipt unavailable".into());
        }
        if self.reject_input {
            return Ok(false);
        }
        self.submitted_at = Some(Instant::now());
        Ok(true)

    }

    fn begin_hold(&mut self, key: u16) -> Result<Option<u64>, String> {

        self.inputs.push(Input::Hold(key));
        if self.fail_input {
            return Err("input receipt unavailable".into());
        }
        if self.reject_input {
            return Ok(None);
        }
        self.submitted_at = Some(Instant::now());
        Ok(Some(42))

    }

    fn end_hold(&mut self, token: u64) -> Result<(), String> {

        self.inputs.push(Input::Release(token));
        if self.fail_release {
            return Err("release failed".into());
        }
        self.released.push(token);
        Ok(())

    }

    fn refresh_world_depth(&mut self, _ignored: Arc<[usize]>, _now: Instant) -> Result<Arc<[DepthMesh]>, String> {

        panic!("action maintenance must not refresh world geometry")

    }
}

fn fixture(now: Instant) -> (ActionRuntime, ViolenceDistrictSettings, PlayerSnapshot, WorldSnapshot, Offer) {

    let at_ms = crate::shared::time::unix_ms();
    let local = PlayerSnapshot {
        key: PlayerKey { player_address: 0x1000, generation: 1 },
        character_address: 0x2000,
        team_name: Some("Survivors".into()),
        life_state: PlayerLifeState::Alive,
        health: 100.0,
        max_health: 100.0,
        position: Some(Vec3::default()),
        state_updated_at_ms: at_ms,
        updated_at_ms: at_ms,
        ..Default::default()
    };
    let key = WorldEntityKey { address: 0x3000, generation: 1 };
    let point = Vec3 { x: 0.0, y: 0.0, z: 2.0 };
    let world = WorldSnapshot {
        sequence: 1,
        updated_at_ms: at_ms,
        entities: Arc::from([WorldEntitySnapshot {
            key,
            kind: WorldEntityKind::Window,
            name: "Window".into(),
            position: point,
            distance: 2.0,
            geometry: Arc::from([]),
            occlusion_parts: Arc::from([]),
            generator_activity: Default::default(),
            generator_progress: None,
            pallet_state: None,
        }]),
    };
    let mut settings = ViolenceDistrictSettings::default();
    settings.world.auto_vault = true;
    let offer = Offer {
        action: Action::Vault,
        prompt: 0x4000,
        generation: 1,
        key: Some(0x20),
        mode: Some(Mode::Hold),
        source: false,
    };
    let token = Token {
        prompt: offer.prompt,
        generation: offer.generation,
        target: Target::World(key),
    };
    let mut runtime = ActionRuntime::default();
    runtime.active = Some(Active {
        offer,
        token,
        binding: offer.action.resolve_binding(&settings, offer),
        configured: offer.action.binding(&settings),
        hold: Some(42),
        started: now,
        last_press: now,
        acknowledged: false,
        check_released: false,
        feedback: Feedback::capture(token.target, &local, &PlayerRosterSnapshot::default(), Some(&world), at_ms),
    });
    runtime.traversals.insert(key, Traversal { offer, point, retry_at: Some(now + __ack_timeout) });
    runtime.consumed.insert(offer.action, (token, now));
    (runtime, settings, local, world, offer)

}

fn sample(local: &PlayerSnapshot, offers: &[Offer], now: Instant) -> Observation {

    Observation {
        player: local.key,
        character: local.character_address,
        offers: offers.to_vec().into(),
        issues: Arc::from([]),
        progress: None,
        progress_visible: false,
        skill_check_visible: false,
        reliable: true,
        ui_readable: true,
        sprint: Default::default(),
        observed_at: now,
        observed_at_ms: local.updated_at_ms,
        read_span: Duration::ZERO,
        gates: Arc::from([]),
    }

}

#[test]
fn carried_state_does_not_invent_a_wiggle_offer() {

    let now = Instant::now();
    let (runtime, mut settings, mut local, world, _) = fixture(now);
    let roster = PlayerRosterSnapshot::default();
    settings.player.auto_wiggle = true;
    settings.bindings.wiggle = ViolenceDistrictBinding { key: 0x41, mode: Mode::Press, hold_ms: 500 };
    local.life_state = PlayerLifeState::Carried;
    let mut carried = sample(&local, &[], now);

    add_source_offers(&mut carried, &settings, &local, &roster, Some(&world), local.updated_at_ms);

    assert!(carried.offers.iter().all(|offer| offer.action != Action::Wiggle));

    let offered = Offer {
        action: Action::Wiggle,
        prompt: 0x5000,
        generation: 1,
        key: Some(0x41),
        mode: Some(Mode::Press),
        source: false,
    };
    let mut visible = sample(&local, &[offered], now);
    add_source_offers(&mut visible, &settings, &local, &roster, Some(&world), local.updated_at_ms);

    assert_eq!(
        runtime.offered(
            &settings,
            &local,
            &roster,
            Some(&world),
            &visible,
            now,
            local.updated_at_ms,
        ),
        Some((
            offered,
            Target::Player(local.key, local.character_address),
        ))
    );

}

#[test]
fn manual_progress_and_unreadable_ui_do_not_grant_idle_input() {

    let now = Instant::now();
    let (mut runtime, _, local, _, _) = fixture(now);
    runtime.active = None;
    runtime.identity = Some((local.key, local.character_address));
    assert!(!runtime.idle_input(now));
    let observation = sample(&local, &[], now);
    runtime.observed = Some(observation.clone());
    assert!(runtime.idle_input(now));
    for change in 0..6 {

        let mut observation = observation.clone();
        match change {

            0 => observation.progress_visible = true,
            1 => observation.skill_check_visible = true,
            2 => observation.ui_readable = false,
            3 => observation.observed_at = now - Duration::from_millis(51),
            4 => observation.character += 1,
            _ => observation.read_span = Duration::from_millis(51),

        }
        runtime.observed = Some(observation);
        assert!(!runtime.idle_input(now), "case {change}");

    }
    runtime.observed = Some(observation);
    assert!(runtime.idle_input(now));
    assert!(runtime.parry_input(&local, now));
    let mut respawned = local.clone();
    respawned.character_address += 1;
    assert!(!runtime.parry_input(&respawned, now));

}

fn priority_fixture(
    action: Action,
    mode: Mode,
    now: Instant,
) -> (ActionRuntime, ViolenceDistrictSettings, PlayerSnapshot, PlayerRosterSnapshot, WorldSnapshot, [Offer; 2]) {

    let (_, mut settings, mut local, mut world, offer) = fixture(now);
    local.life_state = PlayerLifeState::Injured;
    local.health = 50.0;
    local.sequence = 1;
    settings.world.auto_generator = true;
    settings.world.auto_heal_teammates = true;
    settings.world.auto_self_heal = true;
    settings.world.auto_pallet = true;
    let mut teammate = local.clone();
    teammate.key.player_address = 0x5000;
    teammate.character_address = 0x6000;
    teammate.position = Some(Vec3 { x: 2.0, y: 0.0, z: 0.0 });
    let mut killer = teammate.clone();
    killer.key.player_address = 0x7000;
    killer.character_address = 0x8000;
    killer.team_name = Some("Killer".into());
    killer.life_state = PlayerLifeState::Alive;
    killer.health = 100.0;
    killer.position = Some(Vec3 { x: 0.0, y: 0.0, z: 3.0 });
    killer
        .part_rotations
        .insert("HumanoidRootPart".into(), Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] });
    let roster = PlayerRosterSnapshot {
        sequence: 1,
        updated_at_ms: local.updated_at_ms,
        status: PlayerRosterStatus::Ready,
        players: Arc::from([teammate.clone(), killer]),
        error: None,
    };
    let mut entities = world.entities.to_vec();
    entities[0].kind = WorldEntityKind::Generator;
    entities[0].name = "Generator".into();
    entities[0].generator_progress = Some(0.5);
    let mut pallet = entities[0].clone();
    pallet.key.address = 0x9000;
    pallet.kind = WorldEntityKind::Pallet;
    pallet.name = "Pallet".into();
    pallet.generator_progress = None;
    pallet.pallet_state = Some(PalletState::Available);
    entities.push(pallet);
    world.entities = entities.into();
    let active_offer = Offer { action, mode: Some(mode), ..offer };
    let pallet_offer = Offer {
        action: Action::Pallet,
        prompt: 0xa000,
        mode: Some(Mode::Press),
        ..offer
    };
    let target = match action {

        Action::Repair => Target::World(world.entities[0].key),
        Action::Heal => Target::Player(teammate.key, teammate.character_address),
        Action::SelfHeal => Target::Player(local.key, local.character_address),
        _ => panic!("unsupported action fixture"),

    };
    let token = Token {
        prompt: active_offer.prompt,
        generation: active_offer.generation,
        target,
    };
    let mut runtime = ActionRuntime::default();
    runtime.active = Some(Active {
        offer: active_offer,
        token,
        binding: action.resolve_binding(&settings, active_offer),
        configured: action.binding(&settings),
        hold: (mode != Mode::Press).then_some(42),
        started: now,
        last_press: now,
        acknowledged: true,
        check_released: false,
        feedback: Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms),
    });
    runtime.consumed.insert(action, (token, now));
    (runtime, settings, local, roster, world, [active_offer, pallet_offer])

}

#[test]
fn an_enabled_continuous_action_can_adopt_matching_live_progress() {

    for action in [Action::Repair, Action::Heal, Action::SelfHeal] {

        let now = Instant::now();
        let (mut runtime, settings, local, roster, world, offers) = priority_fixture(action, Mode::Hold, now);
        runtime.active = None;
        runtime.consumed.clear();
        let observation = sample(&local, &offers, now);
        let progress = if action == Action::SelfHeal {
            Action::Heal
        } else {
            action
        };
        let selected = runtime.offered_for(
            &settings,
            &local,
            &roster,
            Some(&world),
            &observation,
            now,
            local.updated_at_ms,
            Some(progress),
        );
        assert_eq!(selected.map(|(offer, _)| offer.action), Some(action));

    }

}

#[test]
fn active_continuous_action_survives_the_progress_prompt_handoff() {

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = priority_fixture(Action::Repair, Mode::Hold, now);
    let continuation = Offer {
        prompt: 0xb000,
        generation: offers[0].generation + 1,
        ..offers[0]
    };
    let mut observation = sample(&local, &[continuation], now);
    observation.progress = Some(Action::Repair);
    observation.progress_visible = true;
    let mut host = Host::default();

    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();

    assert_eq!(runtime.active.as_ref().unwrap().offer, offers[0]);
    assert!(runtime.active.as_ref().unwrap().acknowledged);
    assert_eq!(host.inputs, [Input::Renew(42)]);

}

#[test]
fn owned_interaction_flags_keep_the_matching_hold_when_ui_disappears() {

    use super::super::action_prompt::Progress;
    for action in [Action::Repair, Action::Heal, Action::SelfHeal] {

        let now = Instant::now();
        let (mut runtime, settings, local, roster, world, _) = priority_fixture(action, Mode::Hold, now);
        let reported = if action == Action::SelfHeal {
            Action::Heal
        } else {
            action
        };
        let progress = super::super::interaction_state::merge(Progress::Hidden, Some(Progress::Active(Some(reported))));
        let mut observation = sample(&local, &[], now);
        let Progress::Active(progress) = progress else {
            panic!("expected active interaction");
        };
        observation.progress = progress;
        observation.progress_visible = true;
        let mut host = Host::default();
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.as_ref().unwrap().acknowledged);
        assert_eq!(host.inputs, [Input::Renew(42)]);

    }

}

#[test]
fn pallet_preempts_active_repair_and_healing_after_releasing_owned_input() {

    for action in [Action::Repair, Action::Heal, Action::SelfHeal] {
        for mode in [Mode::Press, Mode::Hold, Mode::Timed] {

            let now = Instant::now();
            let (mut runtime, settings, local, roster, world, offers) = priority_fixture(action, mode, now);
            let mut observation = sample(&local, &offers, now);
            observation.progress = Some(action);
            observation.progress_visible = true;
            let mut host = Host::default();
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&observation),
                    now,
                    local.updated_at_ms,
                )
                .unwrap();
            assert_eq!(
                runtime.active.as_ref().unwrap().offer.action,
                Action::Pallet
            );
            assert_eq!(
                runtime.active.as_ref().unwrap().token.target,
                Target::World(world.entities[1].key)
            );
            let expected = if mode == Mode::Press {
                vec![Input::Press(0x20)]
            } else {
                vec![Input::Release(42), Input::Press(0x20)]
            };
            assert_eq!(host.inputs, expected, "{action:?} {mode:?}");
            assert!(runtime.consumed.contains_key(&action));
            assert!(runtime.consumed.contains_key(&Action::Pallet));

        }
    }

}

#[test]
fn a_failed_action_release_cannot_submit_the_preempting_pallet() {

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = priority_fixture(Action::Repair, Mode::Hold, now);
    let mut observation = sample(&local, &offers, now);
    observation.progress = Some(Action::Repair);
    observation.progress_visible = true;
    let mut host = Host { fail_release: true, ..Default::default() };
    assert_eq!(
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms
            )
            .unwrap_err(),
        "release failed"
    );
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Repair
    );
    assert_eq!(runtime.active.as_ref().unwrap().hold, Some(42));
    assert_eq!(host.inputs, [Input::Release(42)]);
    assert!(!runtime.consumed.contains_key(&Action::Pallet));

}

#[test]
fn pallet_preemption_keeps_role_target_readiness_and_skill_check_guards() {

    for blocked in 0..6 {

        let now = Instant::now();
        let (mut runtime, mut settings, local, mut roster, mut world, offers) =
            priority_fixture(Action::Repair, Mode::Hold, now);
        let mut observation = sample(&local, &offers, now);
        observation.progress = Some(Action::Repair);
        observation.progress_visible = true;
        match blocked {

            0 => settings.world.auto_pallet = false,
            1 => roster.status = PlayerRosterStatus::Stale,
            2 => Arc::make_mut(&mut roster.players)[1].team_name = Some("Spectator".into()),
            3 => Arc::make_mut(&mut world.entities)[1].pallet_state = Some(PalletState::Dropped),
            4 => observation.skill_check_visible = true,
            _ => {
                runtime.consumed.insert(
                    Action::Pallet,
                    (
                        Token {
                            prompt: offers[1].prompt,
                            generation: offers[1].generation,
                            target: Target::World(world.entities[1].key),
                        },
                        now,
                    ),
                );
            }

        }
        let mut host = Host::default();
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms,
            )
            .unwrap();
        assert_eq!(
            runtime.active.as_ref().unwrap().offer.action,
            Action::Repair,
            "case {blocked}"
        );
        assert!(
            !host
                .inputs
                .iter()
                .any(|input| matches!(input, Input::Press(_) | Input::Hold(_))),
            "case {blocked}"
        );

    }

}

#[test]
fn a_rejected_pallet_keeps_action_context_until_a_later_input_is_accepted() {

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = priority_fixture(Action::Repair, Mode::Hold, now);
    let mut observation = sample(&local, &offers, now);
    observation.progress = Some(Action::Repair);
    observation.progress_visible = true;
    let mut host = Host { reject_input: true, ..Default::default() };
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Repair
    );
    assert!(runtime.active.as_ref().unwrap().hold.is_none());
    assert_eq!(host.inputs, [Input::Release(42), Input::Press(0x20)]);
    assert!(runtime.consumed.contains_key(&Action::Repair));
    assert!(!runtime.consumed.contains_key(&Action::Pallet));
    assert!(runtime.note().contains("waiting"));
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Repair
    );
    assert!(runtime.active.as_ref().unwrap().hold.is_none());
    host.reject_input = false;
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Pallet
    );
    assert_eq!(
        host.inputs,
        [
            Input::Release(42),
            Input::Press(0x20),
            Input::Press(0x20),
            Input::Press(0x20)
        ]
    );
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        host.inputs.len(),
        4,
        "the accepted pallet must not be submitted again"
    );
    assert!(runtime.consumed.contains_key(&Action::Pallet));

}

#[test]
fn lower_priority_offers_do_not_interrupt_self_healing() {

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, mut offers) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    offers[1].action = Action::Repair;
    let mut observation = sample(&local, &offers, now);
    observation.progress = Some(Action::SelfHeal);
    observation.progress_visible = true;
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::SelfHeal
    );
    assert_eq!(host.inputs, [Input::Renew(42)]);

}

#[test]
fn an_unacknowledged_action_can_yield_without_waiting_for_its_timeout() {

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = priority_fixture(Action::Repair, Mode::Hold, now);
    runtime.active.as_mut().unwrap().acknowledged = false;
    let observation = sample(&local, &offers, now);
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert_eq!(
        runtime.active.as_ref().unwrap().offer.action,
        Action::Pallet
    );
    assert_eq!(host.inputs, [Input::Release(42), Input::Press(0x20)]);

}

#[test]
fn a_preempting_vault_keeps_its_traversal_latch() {

    let now = Instant::now();
    let (mut runtime, mut settings, local, roster, mut world, mut offers) =
        priority_fixture(Action::Repair, Mode::Hold, now);
    settings.world.auto_vault = true;
    offers[1].action = Action::Vault;
    Arc::make_mut(&mut world.entities)[1].kind = WorldEntityKind::Window;
    Arc::make_mut(&mut world.entities)[1].pallet_state = None;
    let mut observation = sample(&local, &offers, now);
    observation.progress = Some(Action::Repair);
    observation.progress_visible = true;
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    let active = runtime.active.as_ref().unwrap();
    assert_eq!(active.offer.action, Action::Vault);
    let traversal = &runtime.traversals[&world.entities[1].key];
    assert_eq!(traversal.offer, offers[1]);
    assert_eq!(traversal.retry_at, Some(active.expires_at()));
    assert_eq!(host.inputs, [Input::Release(42), Input::Press(0x20)]);

}

#[test]
fn a_disappearing_prompt_does_not_rearm_a_submitted_traversal() {

    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    let hidden = sample(&local, &[], now);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&hidden),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(!runtime.busy());
    assert_eq!(host.released, [42]);
    assert_eq!(runtime.traversals.len(), 1);
    let new_prompt = sample(&local, &[Offer { generation: 2, ..offer }], now + __ack_timeout);
    runtime.retry_traversals(&new_prompt, now + __ack_timeout);
    assert_eq!(
        runtime.traversals.len(),
        1,
        "a new prompt must not cause a return vault"
    );

}

#[test]
fn a_cancelled_attempt_can_retry_the_same_offer_only_after_its_timeout() {

    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            None,
            now,
            local.updated_at_ms,
        )
        .unwrap();
    let visible = sample(&local, &[offer], now);
    runtime.retry_traversals(&visible, now + __ack_timeout - Duration::from_micros(1));
    assert_eq!(runtime.traversals.len(), 1);
    runtime.retry_traversals(&visible, now + __ack_timeout);
    assert!(runtime.traversals.is_empty());
    assert_eq!(host.released, [42]);

}

#[test]
fn an_unacknowledged_visible_attempt_releases_and_waits_for_a_new_generation() {

    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    let visible = sample(&local, &[offer], now + __ack_timeout);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&visible),
            now + __ack_timeout,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(!runtime.busy());
    assert!(runtime.traversals.is_empty());
    assert_eq!(host.released, [42]);
    assert_eq!(
        runtime.last_result,
        Some("Input outcome is unknown; waiting for a new prompt or binding")
    );
    assert!(!runtime.ready(offer, now + __ack_timeout * 2));
    assert!(runtime.ready(
        Offer {
            generation: offer.generation + 1,
            ..offer
        },
        now + __ack_timeout * 2
    ));

}

#[test]
fn an_unacknowledged_direct_continuous_action_releases_instead_of_holding_forever() {

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    let active = runtime.active.as_mut().unwrap();
    active.offer.prompt = local.character_address;
    active.offer.generation = local.key.generation;
    active.offer.source = true;
    active.token.prompt = active.offer.prompt;
    active.token.generation = active.offer.generation;
    active.acknowledged = false;
    let offer = active.offer;
    let visible = sample(&local, &[offer], now + __ack_timeout);
    let mut host = Host::default();

    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&visible),
            now + __ack_timeout,
            local.updated_at_ms,
        )
        .unwrap();

    assert!(!runtime.busy());
    assert_eq!(host.released, [42]);
    assert_eq!(host.inputs, [Input::Release(42)]);
    assert!(runtime.uncertain.contains_key(&Action::SelfHeal));

}

#[test]
fn an_acknowledged_traversal_keeps_its_range_latch_after_the_action_ends() {

    let now = Instant::now();
    let (mut runtime, settings, local, world, offer) = fixture(now);
    let mut host = Host::default();
    let mut progressing = sample(&local, &[offer], now);
    progressing.progress = Some(Action::Vault);
    progressing.progress_visible = true;
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&progressing),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    let ended = sample(&local, &[offer], now);
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &PlayerRosterSnapshot::default(),
            Some(&world),
            None,
            Some(&ended),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    runtime.retry_traversals(&ended, now + __ack_timeout);
    assert_eq!(runtime.traversals.len(), 1);
    assert_eq!(host.released, [42]);
    runtime.reset(&mut host).unwrap();
    assert!(runtime.traversals.is_empty());

}

#[test]
fn a_failed_release_keeps_both_input_ownership_and_the_traversal_latch() {

    let now = Instant::now();
    let (mut runtime, _, _, _, _) = fixture(now);
    let mut host = Host { fail_release: true, ..Default::default() };
    assert!(runtime.cancel(&mut host).is_err());
    assert_eq!(runtime.active.as_ref().unwrap().hold, Some(42));
    assert_eq!(runtime.traversals.len(), 1);
    host.fail_release = false;
    runtime.cancel(&mut host).unwrap();
    assert!(runtime.active.is_none());
    assert_eq!(runtime.traversals.len(), 1);
    assert_eq!(host.released, [42]);

}

#[test]
fn a_timed_traversal_includes_its_hold_in_the_retry_deadline() {

    let now = Instant::now();
    let (mut runtime, _, _, _, _) = fixture(now);
    let active = runtime.active.as_mut().unwrap();
    active.binding.mode = Mode::Timed;
    active.binding.hold_ms = 3_000;
    assert_eq!(
        active.expires_at(),
        now + __ack_timeout + Duration::from_millis(3_000)
    );

}

#[test]
fn accepted_inputs_start_the_hold_and_retry_clocks_at_submission() {

    for mode in [Mode::Press, Mode::Hold, Mode::Timed] {

        let control_tick = Instant::now() - Duration::from_secs(10);
        let (_, settings, local, world, mut offer) = fixture(control_tick);
        offer.mode = Some(mode);
        let target = Target::World(world.entities[0].key);
        let feedback =
            Feedback::capture(target, &local, &PlayerRosterSnapshot::default(), Some(&world), local.updated_at_ms);
        let mut runtime = ActionRuntime::default();
        let mut host = Host::default();
        assert!(
            runtime
                .start(&mut host, &settings, offer, target, feedback, control_tick)
                .unwrap()
        );
        let submitted_at = host.submitted_at.unwrap();
        let active = runtime.active.as_ref().unwrap();
        let hold = if mode == Mode::Timed {
            Duration::from_millis(u64::from(active.binding.hold_ms))
        } else {
            Duration::ZERO
        };
        assert!(active.started >= submitted_at);
        assert_eq!(runtime.consumed[&offer.action].1, active.started);
        assert!(active.expires_at() >= submitted_at + __ack_timeout + hold);
        assert!(!runtime.ready(offer, control_tick + __ack_timeout));
        assert_eq!(active.hold, (mode != Mode::Press).then_some(42));

    }

}

#[test]
fn invalid_prompt_input_never_reaches_the_host() {

    let now = Instant::now();
    let (_, settings, local, world, original) = fixture(now);
    for (key, mode) in [
        (Some(0), Some(Mode::Hold)),
        (Some(0x20), Some(Mode::Prompt)),
        (Some(255), Some(Mode::Press)),
    ] {

        let offer = Offer { key, mode, ..original };
        let target = Target::World(world.entities[0].key);
        let feedback =
            Feedback::capture(target, &local, &PlayerRosterSnapshot::default(), Some(&world), local.updated_at_ms);
        let mut runtime = ActionRuntime::default();
        let mut host = Host::default();
        assert!(
            !runtime
                .start(&mut host, &settings, offer, target, feedback, now)
                .unwrap()
        );
        assert!(host.inputs.is_empty());
        assert!(runtime.active.is_none());
        assert!(runtime.consumed.is_empty());

    }

}

#[test]
fn generic_healing_progress_keeps_the_owned_self_heal_context() {

    let now = Instant::now();
    let (mut runtime, _, local, _, _, offers) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    let mut observation = sample(&local, &offers[..1], now);
    observation.progress = Some(Action::Heal);
    observation.progress_visible = true;
    runtime.observed = Some(observation);
    assert_eq!(runtime.context(now), Some(Action::SelfHeal));
    runtime.outcome_until = Some(now + __ack_timeout);
    assert_eq!(runtime.context(now), Some(Action::Heal));

}

#[test]
fn the_lunge_interval_uses_the_same_accepted_input_clock_as_its_hold() {

    let control_tick = Instant::now() - Duration::from_secs(10);
    let (_, mut settings, local, _, mut offer) = fixture(control_tick);
    settings.combat.lunge_assist = true;
    offer.action = Action::Lunge;
    offer.key = Some(0x01);
    offer.mode = Some(Mode::Timed);
    let target = Target::Player(local.key, local.character_address);
    let feedback = Feedback::capture(target, &local, &PlayerRosterSnapshot::default(), None, local.updated_at_ms);
    let mut runtime = ActionRuntime::default();
    let mut host = Host::default();
    assert!(
        runtime
            .start(&mut host, &settings, offer, target, feedback, control_tick)
            .unwrap()
    );
    let started = runtime.active.as_ref().unwrap().started;
    assert!(started >= host.submitted_at.unwrap());
    assert_eq!(runtime.last_lunge, Some(started));

}

#[test]
fn rejected_inputs_do_not_start_any_action_clock() {

    for mode in [Mode::Press, Mode::Hold, Mode::Timed] {

        let now = Instant::now();
        let (_, settings, local, world, mut offer) = fixture(now);
        offer.mode = Some(mode);
        let target = Target::World(world.entities[0].key);
        let feedback =
            Feedback::capture(target, &local, &PlayerRosterSnapshot::default(), Some(&world), local.updated_at_ms);
        let mut runtime = ActionRuntime::default();
        let mut host = Host { reject_input: true, ..Default::default() };
        assert!(
            !runtime
                .start(&mut host, &settings, offer, target, feedback, now)
                .unwrap()
        );
        assert!(runtime.active.is_none());
        assert!(runtime.consumed.is_empty());
        assert!(runtime.uncertain.is_empty());
        assert!(runtime.last_lunge.is_none());
        assert!(host.submitted_at.is_none());

    }

}

#[test]
fn uncertain_inputs_require_a_new_prompt_before_another_attempt() {

    for mode in [Mode::Press, Mode::Hold, Mode::Timed] {

        let now = Instant::now();
        let (_, settings, local, world, mut offer) = fixture(now);
        offer.mode = Some(mode);
        let target = Target::World(world.entities[0].key);
        let capture =
            || {
                Feedback::capture(
                    target,
                    &local,
                    &PlayerRosterSnapshot::default(),
                    Some(&world),
                    local.updated_at_ms,
                )
            };
        let mut runtime = ActionRuntime::default();
        let mut host = Host { fail_input: true, ..Default::default() };
        assert_eq!(
            runtime
                .start(&mut host, &settings, offer, target, capture(), now)
                .unwrap_err(),
            "input receipt unavailable"
        );
        assert!(runtime.active.is_none());
        assert!(runtime.consumed.is_empty());
        assert!(runtime.uncertain.contains_key(&offer.action));
        assert!(runtime.last_lunge.is_none());
        let later = now + Duration::from_secs(8);
        host.fail_input = false;
        assert!(!runtime.ready(offer, later));
        assert!(
            !runtime
                .start(&mut host, &settings, offer, target, capture(), later)
                .unwrap()
        );
        assert_eq!(
            host.inputs.len(),
            1,
            "an unknown input must not be replayed after the acknowledgment timeout"
        );
        let next_offer = Offer { generation: offer.generation + 1, ..offer };
        assert!(
            runtime
                .start(&mut host, &settings, next_offer, target, capture(), later)
                .unwrap()
        );
        assert!(runtime.uncertain.is_empty());
        assert_eq!(runtime.active.as_ref().unwrap().offer, next_offer);
        assert_eq!(host.inputs.len(), 2);

    }

}

#[test]
fn self_rescue_attempt_stays_latched_until_a_verified_hook_episode_ends() {

    let now = Instant::now();
    let (_, mut settings, mut local, roster, world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_self_unhook = true;
    local.life_state = PlayerLifeState::Hooked;
    let offer = Offer {
        action: Action::SelfRescue,
        prompt: local.character_address,
        generation: local.key.generation,
        key: None,
        mode: None,
        source: true,
    };
    let target = Target::Player(local.key, local.character_address);
    let capture = || {
        Feedback::capture(
            target,
            &local,
            &roster,
            Some(&world),
            local.updated_at_ms,
        )
    };
    let mut runtime = ActionRuntime::default();
    let mut host = Host::default();
    assert!(
        runtime
            .start(&mut host, &settings, offer, target, capture(), now)
            .unwrap()
    );
    assert!(!runtime.ready(offer, now + Duration::from_secs(30)));
    runtime.record_unknown(&settings, offer, now + __ack_timeout);
    runtime.pause(&mut host).unwrap();
    assert!(runtime.uncertain.contains_key(&Action::SelfRescue));
    assert!(!runtime.ready(offer, now + Duration::from_secs(60)));

    runtime.refresh_self_rescue_latch(&local, local.updated_at_ms);
    assert!(!runtime.ready(offer, now + Duration::from_secs(60)));
    local.life_state = PlayerLifeState::Unknown;
    runtime.refresh_self_rescue_latch(&local, local.updated_at_ms);
    assert!(!runtime.ready(offer, now + Duration::from_secs(60)));
    local.life_state = PlayerLifeState::Alive;
    runtime.refresh_self_rescue_latch(&local, local.updated_at_ms);
    assert!(runtime.ready(offer, now + Duration::from_secs(60)));

}

#[test]
fn rejected_self_rescue_dispatch_remains_retryable() {

    let now = Instant::now();
    let (_, mut settings, mut local, roster, world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_self_unhook = true;
    local.life_state = PlayerLifeState::Hooked;
    let offer = Offer {
        action: Action::SelfRescue,
        prompt: local.character_address,
        generation: local.key.generation,
        key: None,
        mode: None,
        source: true,
    };
    let target = Target::Player(local.key, local.character_address);
    let feedback = Feedback::capture(target, &local, &roster, Some(&world), local.updated_at_ms);
    let mut runtime = ActionRuntime::default();
    let mut host = Host { reject_input: true, ..Default::default() };

    assert!(
        !runtime
            .start(&mut host, &settings, offer, target, feedback, now)
            .unwrap()
    );
    assert!(runtime.consumed.is_empty());
    assert!(runtime.uncertain.is_empty());
    assert!(runtime.ready(offer, now));

}

#[test]
fn rebinding_or_disabling_an_action_clears_its_uncertain_prompt() {

    for rebind in [false, true] {

        let now = Instant::now();
        let (_, mut settings, local, world, offer) = fixture(now);
        let target = Target::World(world.entities[0].key);
        let feedback =
            Feedback::capture(target, &local, &PlayerRosterSnapshot::default(), Some(&world), local.updated_at_ms);
        let mut runtime = ActionRuntime::default();
        let mut host = Host { fail_input: true, ..Default::default() };
        assert!(
            runtime
                .start(&mut host, &settings, offer, target, feedback, now)
                .is_err()
        );
        if rebind {
            settings.bindings.vault.key = 0x45;
        } else {
            settings.world.auto_vault = false;
        }
        let mut observation_error = None;
        runtime
            .update_actions(&mut host, &settings, Some(&world), None, false, now, &mut observation_error)
            .unwrap();
        assert!(runtime.uncertain.is_empty());
        assert!(runtime.ready(offer, now));
        assert_eq!(
            host.inputs.len(),
            1,
            "settings cleanup must not dispatch an input"
        );
        assert!(observation_error.is_none());

    }

}

#[test]
fn an_uncertain_hold_resume_cannot_replay_the_same_prompt_after_cleanup() {

    for mode in [Mode::Hold, Mode::Timed] {

        let now = Instant::now();
        let (mut runtime, mut settings, local, roster, world, offers) = priority_fixture(Action::Repair, mode, now);
        settings.world.auto_pallet = false;
        let mut observation = sample(&local, &offers, now);
        observation.progress = Some(Action::Repair);
        observation.progress_visible = true;
        observation.skill_check_visible = true;
        let mut host = Host::default();
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(runtime.active.as_ref().unwrap().check_released);
        assert!(runtime.active.as_ref().unwrap().hold.is_none());
        observation.skill_check_visible = false;
        observation.progress = None;
        observation.progress_visible = false;
        host.fail_input = true;
        assert_eq!(
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&observation),
                    now,
                    local.updated_at_ms
                )
                .unwrap_err(),
            "input receipt unavailable"
        );
        assert_eq!(host.inputs, [Input::Release(42), Input::Hold(0x20)]);
        assert!(runtime.uncertain.contains_key(&Action::Repair));
        runtime.cancel(&mut host).unwrap();
        assert!(!runtime.ready(offers[0], now + Duration::from_secs(8)));
        assert!(runtime.ready(
            Offer {
                generation: offers[0].generation + 1,
                ..offers[0]
            },
            now
        ));

    }

}

#[test]
fn a_valid_hold_resumes_through_the_post_skill_check_progress_gap() {

    for action in [Action::Repair, Action::Heal, Action::SelfHeal] {
        for mode in [Mode::Hold, Mode::Timed] {

            let now = Instant::now();
            let (mut runtime, mut settings, local, roster, world, offers) = priority_fixture(action, mode, now);
            settings.world.auto_pallet = false;
            if mode == Mode::Hold {
                runtime.active.as_mut().unwrap().started = now - Duration::from_secs(10);
            }
            let started = runtime.active.as_ref().unwrap().started;
            let mut observation = sample(&local, &offers, now);
            observation.skill_check_visible = true;
            let mut host = Host::default();
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&observation),
                    now,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.active.as_ref().unwrap().check_released);
            assert_eq!(host.inputs, [Input::Release(42)]);
            observation.skill_check_visible = false;
            for _ in 0..2 {

                runtime
                    .maintain(
                        &mut host,
                        &settings,
                        &local,
                        &roster,
                        Some(&world),
                        None,
                        Some(&observation),
                        now,
                        local.updated_at_ms,
                    )
                    .unwrap();
                let active = runtime.active.as_ref().unwrap();
                assert_eq!(active.hold, Some(42));
                assert!(!active.check_released);
                assert!(!active.acknowledged);
                assert!(active.expires_at() > now);
                if mode == Mode::Timed {
                    assert_eq!(active.started, started);
                } else {
                    assert!(active.started >= host.submitted_at.unwrap());
                }

            }
            assert_eq!(
                host.inputs,
                [
                    Input::Release(42),
                    Input::Hold(0x20),
                    Input::Renew(42),
                    Input::Renew(42)
                ]
            );
            assert!(runtime.consumed[&action].1 >= host.submitted_at.unwrap());
            observation.progress = Some(action);
            observation.progress_visible = true;
            runtime
                .maintain(
                    &mut host,
                    &settings,
                    &local,
                    &roster,
                    Some(&world),
                    None,
                    Some(&observation),
                    now,
                    local.updated_at_ms,
                )
                .unwrap();
            assert!(runtime.active.as_ref().unwrap().acknowledged);

        }
    }

}

#[test]
fn a_non_space_hold_survives_a_skill_check_and_its_progress_gap() {

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = priority_fixture(Action::Repair, Mode::Hold, now);
    let offer = Offer { key: Some(0x45), ..offers[0] };
    let active = runtime.active.as_mut().unwrap();
    active.offer = offer;
    active.binding = Action::Repair.resolve_binding(&settings, offer);
    active.acknowledged = false;
    let mut observation = sample(&local, &[offer], now);
    observation.skill_check_visible = true;
    let mut host = Host::default();

    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.as_ref().unwrap().acknowledged);
    assert!(runtime.active.as_ref().unwrap().check_released);

    observation.skill_check_visible = false;
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();

    let active = runtime.active.as_ref().unwrap();
    assert_eq!(active.hold, Some(42));
    assert!(!active.acknowledged);
    assert!(!active.check_released);
    assert_eq!(host.inputs, [Input::Renew(42), Input::Renew(42)]);

}

#[test]
fn a_post_skill_check_resume_rechecks_the_offer_and_never_extends_a_timed_hold() {

    for blocked in 0..6 {

        let now = Instant::now();
        let (mut runtime, mut settings, mut local, roster, world, offers) =
            priority_fixture(Action::Repair, Mode::Timed, now);
        settings.world.auto_pallet = false;
        runtime.active.as_mut().unwrap().hold = None;
        runtime.active.as_mut().unwrap().check_released = true;
        let mut observation = sample(&local, &offers, now);
        match blocked {

            0 => observation.offers = Arc::from([]),
            1 => settings.world.auto_generator = false,
            2 => settings.bindings.repair.key = 0x45,
            3 => local.life_state = PlayerLifeState::Downed,
            4 => runtime.active.as_mut().unwrap().started = now - Duration::from_millis(501),
            _ => {

                observation.progress = Some(Action::Heal);
                observation.progress_visible = true;

            }

        }
        let mut host = Host::default();
        runtime
            .maintain(
                &mut host,
                &settings,
                &local,
                &roster,
                Some(&world),
                None,
                Some(&observation),
                now,
                local.updated_at_ms,
            )
            .unwrap();
        assert!(
            host.inputs.is_empty(),
            "case {blocked} must not reacquire Space"
        );
        assert!(
            runtime
                .active
                .as_ref()
                .is_none_or(|active| active.hold.is_none())
        );

    }

}

#[test]
fn only_relevant_read_issues_refresh_the_cached_action_error() {

    use super::super::action_prompt::ReadError;

    let now = Instant::now();
    let (_, mut settings, local, _, _) = fixture(now);
    settings.world.auto_pallet = true;
    settings.world.auto_self_heal = false;
    let mut observation = sample(&local, &[], now);
    observation.issues = Arc::from([
        Issue::Prompt {
            address: 0x3000,
            action: Action::Pallet,
            error: ReadError::Text(0x3010),
        },
        Issue::Prompt {
            address: 0x4000,
            action: Action::SelfHeal,
            error: ReadError::Visibility(0x4010),
        },
        Issue::Progress(ReadError::Parent(0x5010)),
    ]);
    let mut runtime = ActionRuntime::default();
    let first = runtime.update_issues(Some(&observation), &settings, true).unwrap();
    assert!(first.contains("Pallet prompt 0x3000"));
    assert!(first.contains("action progress:"));
    assert!(!first.contains("SelfHeal"));
    assert_eq!(runtime.read_issues.len(), 2);
    let unchanged = runtime.update_issues(Some(&observation), &settings, true).unwrap();
    assert!(Arc::ptr_eq(&first, &unchanged));
    settings.world.auto_self_heal = true;
    let changed = runtime.update_issues(Some(&observation), &settings, true).unwrap();
    assert!(changed.contains("SelfHeal prompt 0x4000"));
    assert!(!Arc::ptr_eq(&first, &changed));
    assert_eq!(runtime.read_issues.len(), 3);
    assert!(runtime.update_issues(None, &settings, true).is_none());
    assert!(runtime.read_issues.is_empty());
    settings.world.auto_pallet = false;
    settings.world.auto_self_heal = false;
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, false)
            .is_none()
    );
    assert!(runtime.read_issues.is_empty());

}

#[test]
fn gate_power_errors_follow_enabled_consumers_and_clear_after_recovery() {

    let now = Instant::now();
    let (_, mut settings, local, _, _) = fixture(now);
    let mut observation = sample(&local, &[], now);
    observation.issues = Arc::from([Issue::GatePower(WorldEntityKey { address: 0x6000, generation: 1 })]);
    let mut runtime = ActionRuntime::default();

    settings.alerts.exit_gates_powered = false;
    settings.world.auto_open_exit_gate = false;
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, true)
            .is_none()
    );
    settings.alerts.exit_gates_powered = true;
    let error = runtime.update_issues(Some(&observation), &settings, false).unwrap();
    assert!(error.contains("exit gate 0x6000: power state unavailable"));

    settings.alerts.exit_gates_powered = false;
    settings.world.auto_open_exit_gate = true;
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, true)
            .is_some()
    );

    observation.issues = Arc::from([]);
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, false)
            .is_none()
    );
    assert!(runtime.read_issues.is_empty());

}

#[test]
fn a_broken_pallet_prompt_does_not_erase_a_valid_self_heal_offer() {

    use super::super::action_prompt::ReadError;

    let now = Instant::now();
    let (_, settings, local, roster, world, offers) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    let mut observation = sample(&local, &offers[..1], now);
    observation.issues = Arc::from([Issue::Prompt {
        address: offers[1].prompt,
        action: Action::Pallet,
        error: ReadError::Text(0xa010),
    }]);
    let mut runtime = ActionRuntime::default();
    assert!(
        runtime
            .update_issues(Some(&observation), &settings, true)
            .unwrap()
            .contains("Pallet prompt")
    );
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
    observation.reliable = false;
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

}

#[test]
fn passive_recovery_state_supplies_a_direct_self_heal_offer() {

    let now = Instant::now();
    let (_, mut settings, mut local, roster, world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_pallet = false;
    local.life_state = PlayerLifeState::Downed;
    local.health = 0.0;
    let mut observation = sample(&local, &[], now);

    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);

    assert_eq!(observation.offers.len(), 1);
    assert_eq!(observation.offers[0].action, Action::SelfHeal);
    assert_eq!(observation.offers[0].prompt, local.character_address);
    assert_eq!(observation.offers[0].generation, local.key.generation);
    assert!(observation.offers[0].source);

}

#[test]
fn source_offers_are_rebuilt_when_the_current_target_disappears() {

    let now = Instant::now();
    let (_, mut settings, local, roster, mut world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    let mut observation = sample(&local, &[], now);
    observation.reliable = false;
    observation.ui_readable = false;
    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert!(observation.reliable);
    assert!(
        observation
            .offers
            .iter()
            .any(|offer| offer.action == Action::Pallet)
    );

    world.entities = Arc::from([]);
    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert!(observation.offers.is_empty());
    assert!(!observation.reliable);

}

#[test]
fn unknown_busy_progress_blocks_new_prompt_actions() {

    let now = Instant::now();
    let (_, settings, local, world, offer) = fixture(now);
    let runtime = ActionRuntime::default();
    let roster = PlayerRosterSnapshot::default();
    let mut observation = sample(&local, &[offer], now);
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
            .is_some()
    );
    observation.progress_visible = true;
    observation.progress = None;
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

    observation.progress = Some(Action::Vault);
    assert!(
        runtime
            .offered_for(
                &settings,
                &local,
                &roster,
                Some(&world),
                &observation,
                now,
                local.updated_at_ms,
                Some(Action::Vault)
            )
            .is_some()
    );

}

#[test]
fn unknown_busy_progress_releases_an_unacknowledged_hold() {

    let now = Instant::now();
    let (mut runtime, settings, local, roster, world, offers) = priority_fixture(Action::Repair, Mode::Hold, now);
    runtime.active.as_mut().unwrap().acknowledged = false;
    let mut observation = sample(&local, &offers, now);
    observation.progress_visible = true;
    observation.progress = None;
    let mut host = Host::default();
    runtime
        .maintain(
            &mut host,
            &settings,
            &local,
            &roster,
            Some(&world),
            None,
            Some(&observation),
            now,
            local.updated_at_ms,
        )
        .unwrap();
    assert!(runtime.active.is_none());
    assert_eq!(host.inputs, vec![Input::Release(42)]);

}

#[test]
fn exact_pallet_and_nearby_killer_supply_a_direct_drop_offer() {

    let now = Instant::now();
    let (_, mut settings, local, roster, world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    let mut observation = sample(&local, &[], now);

    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);

    let offer = observation.offers.iter().find(|offer| offer.action == Action::Pallet).copied().unwrap();
    assert_eq!(offer.prompt, 0x9000);
    assert_eq!(offer.generation, 1);
    assert!(offer.source);

}

#[test]
fn exact_source_offer_survives_an_unreadable_prompt_mapping() {

    let now = Instant::now();
    let (_, mut settings, local, roster, world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    let stale_prompt = Offer {
        action: Action::Repair,
        prompt: 0xdead,
        generation: 99,
        key: Some(0x45),
        mode: Some(Mode::Hold),
        source: false,
    };
    let mut observation = sample(&local, &[stale_prompt], now);
    observation.reliable = false;

    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);

    assert!(observation.reliable);
    assert_eq!(observation.offers.len(), 1);
    assert_eq!(observation.offers[0].action, Action::Pallet);
    assert_eq!(observation.offers[0].prompt, 0x9000);
    assert!(observation.offers[0].source);

}

#[test]
fn empty_pallet_binding_uses_current_state_without_overriding_conflicting_input() {

    let now = Instant::now();
    let (_, mut settings, local, roster, mut world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    settings.bindings.pallet = Default::default();
    let prompt = Offer {
        action: Action::Pallet,
        prompt: 0xdead,
        generation: 99,
        key: None,
        mode: None,
        source: false,
    };
    for (key, mode, source) in [
        (None, None, true),
        (Some(0x20), None, true),
        (None, Some(Mode::Press), true),
        (Some(0x45), None, false),
        (None, Some(Mode::Hold), false),
        (Some(0x45), Some(Mode::Hold), false),
    ] {

        let current = Offer { key, mode, ..prompt };
        let mut observation = sample(&local, &[current], now);
        add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
        assert_eq!(observation.offers.len(), 1);
        assert_eq!(observation.offers[0].source, source, "{key:?} {mode:?}");
        if source {

            assert_eq!(observation.offers[0].prompt, 0x9000);
            assert_eq!(observation.offers[0].generation, 1);
            let binding = Action::Pallet.check_binding(&settings, observation.offers[0]).unwrap();
            assert_eq!((binding.key, binding.mode), (0x20, Mode::Press));

        } else {
            assert_eq!(observation.offers[0], current);
        }

    }
    world.entities = Arc::from([]);
    let mut observation = sample(&local, &[prompt], now);
    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert_eq!(observation.offers.as_ref(), &[prompt]);
    assert!(Action::Pallet.check_binding(&settings, observation.offers[0]).is_err());

}

#[test]
fn empty_self_unhook_binding_requires_current_hooked_state() {

    let now = Instant::now();
    let (_, mut settings, mut local, roster, world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    settings.world.auto_pallet = false;
    settings.world.auto_self_unhook = true;
    settings.bindings.self_rescue = Default::default();
    let prompt = Offer {
        action: Action::SelfRescue,
        prompt: 0xdead,
        generation: 99,
        key: None,
        mode: None,
        source: false,
    };
    for life in [PlayerLifeState::Hooked, PlayerLifeState::Alive, PlayerLifeState::Unknown] {

        local.life_state = life;
        let mut observation = sample(&local, &[prompt], now);
        add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
        assert_eq!(observation.offers.len(), 1);
        if life == PlayerLifeState::Hooked {

            assert!(observation.offers[0].source);
            assert_eq!(observation.offers[0].prompt, local.character_address);
            let binding = Action::SelfRescue.check_binding(&settings, observation.offers[0]).unwrap();
            assert_eq!((binding.key, binding.mode), (0x01, Mode::Press));

        } else {
            assert_eq!(observation.offers.as_ref(), &[prompt]);
        }

    }

}

#[test]
fn direct_healing_requires_a_confirmed_typed_state() {

    let now = Instant::now();
    let (_, mut settings, mut local, mut roster, world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_pallet = false;
    local.life_state = PlayerLifeState::Unknown;
    local.health = 0.0;
    Arc::make_mut(&mut roster.players)[0].life_state = PlayerLifeState::Unknown;
    Arc::make_mut(&mut roster.players)[0].health = 0.0;
    let mut observation = sample(&local, &[], now);

    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);

    assert!(observation.offers.is_empty());

}

#[test]
fn direct_hook_requires_a_current_carried_survivor() {

    let now = Instant::now();
    let (_, mut settings, mut local, mut roster, mut world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    settings.world.auto_pallet = false;
    settings.combat.auto_hook = true;
    local.team_name = Some("Killer".into());
    local.life_state = PlayerLifeState::Alive;
    local.health = 100.0;
    Arc::make_mut(&mut roster.players)[0].life_state = PlayerLifeState::Downed;
    Arc::make_mut(&mut roster.players)[1] = local.clone();
    let hook = &mut Arc::make_mut(&mut world.entities)[0];
    hook.kind = WorldEntityKind::Hook;
    hook.name = "Hook".into();
    hook.position = Vec3 { x: 0.0, y: 0.0, z: 2.0 };
    let mut observation = sample(&local, &[], now);

    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert!(observation.offers.is_empty());

    Arc::make_mut(&mut roster.players)[0].life_state = PlayerLifeState::Carried;
    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert!(observation.offers.is_empty());
    Arc::make_mut(&mut roster.players)[0].user_id = Some(123);
    local.control.carrying = Some(true);
    local.control.carried_user_id = Some(123);
    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert_eq!(observation.offers.len(), 1);
    assert_eq!(observation.offers[0].action, Action::Hook);

}

#[test]
fn direct_gate_requires_the_exact_powered_gate_signal() {

    let now = Instant::now();
    let (_, mut settings, local, roster, mut world, _) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
    settings.world.auto_generator = false;
    settings.world.auto_heal_teammates = false;
    settings.world.auto_self_heal = false;
    settings.world.auto_pallet = false;
    settings.world.auto_vault = false;
    settings.world.auto_open_exit_gate = true;
    let gate = &mut Arc::make_mut(&mut world.entities)[0];
    gate.kind = WorldEntityKind::ExitGate;
    gate.name = "Gate".into();
    gate.position = Vec3 { x: 0.0, y: 0.0, z: 2.0 };
    let mut observation = sample(&local, &[], now);
    observation.gates = Arc::from([Gate {
        key: gate.key,
        value: 0x5000,
        source: 4,
        powered: Some(false),
    }]);

    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert!(observation.offers.is_empty());

    Arc::make_mut(&mut observation.gates)[0].powered = Some(true);
    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert_eq!(observation.offers.len(), 1);
    assert_eq!(observation.offers[0].action, Action::Gate);

    Arc::make_mut(&mut observation.gates)[0].powered = None;
    add_source_offers(&mut observation, &settings, &local, &roster, Some(&world), local.updated_at_ms);
    assert!(observation.offers.is_empty());

}

mod action_reason_tests {
    use super::*;

    fn idle_fixture(
        now: Instant,
    ) -> (ActionRuntime, ViolenceDistrictSettings, PlayerSnapshot, PlayerRosterSnapshot, WorldSnapshot, [Offer; 2])
    {

        let (_, mut settings, local, roster, world, offers) = priority_fixture(Action::SelfHeal, Mode::Hold, now);
        settings.world.auto_generator = false;
        settings.world.auto_heal_teammates = false;
        settings.world.auto_vault = false;
        (ActionRuntime::default(), settings, local, roster, world, offers)

    }

    #[test]
    fn a_visible_pallet_prompt_does_not_bypass_an_exact_current_target() {

        let now = Instant::now();
        let (mut runtime, settings, local, roster, mut world, offers) = idle_fixture(now);
        world.updated_at_ms = local.updated_at_ms - 1_001;
        let observation = sample(&local, &offers[1..], now);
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
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
        assert!(
        runtime
            .note()
            .contains("Pallet: World snapshot is unavailable or stale")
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
                1 => changed.state_updated_at_ms = local.updated_at_ms - 501,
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
                changed.state_updated_at_ms = local.updated_at_ms - 501;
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
    fn pallet_prompt_requires_a_current_threat_before_selection_and_continuation() {

        let now = Instant::now();
        let (runtime, settings, local, roster, world, offers) = idle_fixture(now);
        let prompt = Target::Prompt(offers[1].prompt, offers[1].generation);
        for change in 0..7 {

            let mut players = roster.clone();
            match change {

                0 => players.players = Arc::from([]),
                1 => players.status = PlayerRosterStatus::Stale,
                2 => Arc::make_mut(&mut players.players)[1].sequence += 1,
                3 => Arc::make_mut(&mut players.players)[1].position = None,
                4 => {
                    Arc::make_mut(&mut players.players)[1].state_updated_at_ms = local.updated_at_ms - 501;
                }
                5 => Arc::make_mut(&mut players.players)[1].health = 0.0,
                _ => {
                    Arc::make_mut(&mut players.players)[1].position = Some(Vec3 { z: 50.0, ..Default::default() });
                }

            }
            assert!(
            runtime.offered(
                &settings, &local, &players, Some(&world),
                &sample(&local, &offers[1..], now), now, local.updated_at_ms,
            ).is_none(),
            "case {change}"
        );
            assert!(
            Action::Pallet.target(
                &local, &players, Some(&world), &settings, local.updated_at_ms, Some(prompt),
            ).is_none(),
            "retained case {change}"
        );

        }
        assert!(
        Action::Pallet
            .target(
                &local,
                &roster,
                None,
                &settings,
                local.updated_at_ms,
                Some(prompt)
            )
            .is_none()
    );

    }

    #[test]
    fn pallet_prompt_does_not_replace_the_local_position_needed_for_threat_range() {

        let now = Instant::now();
        let (runtime, settings, local, roster, world, offers) = idle_fixture(now);
        for position in [None, Some(Vec3 { x: f32::NAN, ..Default::default() })] {

            let mut changed = local.clone();
            changed.position = position;
            assert!(
            runtime.offered(
                &settings, &changed, &roster, Some(&world),
                &sample(&changed, &offers[1..], now), now, local.updated_at_ms,
            ).is_none()
        );

        }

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
            let prompt_result =
                runtime.offer_target(offers[1], &settings, &local, &players, Some(&objects), now, local.updated_at_ms);
            assert_eq!(prompt_result, Err(reason));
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
                Arc::make_mut(&mut objects.entities)[1].position = Vec3 { z: 50.0, ..Default::default() };
            }
            assert!(
            runtime
                .offer_target(
                    offers[1],
                    &settings,
                    &local,
                    &roster,
                    Some(&objects),
                    now,
                    local.updated_at_ms,
                )
                .is_err()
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
        Arc::make_mut(&mut edge.players)[1].position = Some(Vec3 { z: 16.0, ..Default::default() });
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
    fn pallet_threat_is_measured_from_the_selected_pallet_geometry() {

        use crate::services::world::WorldPartGeometry;

        let now = Instant::now();
        let (runtime, settings, local, mut roster, mut world, offers) = idle_fixture(now);
        let pallet_position = world.entities[1].position;
        let pallet_key = world.entities[1].key;
        Arc::make_mut(&mut world.entities)[1].geometry = Arc::from([WorldPartGeometry {
            address: 0xb000,
            position: pallet_position,
            rotation: Mat3 { data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] },
            size: Vec3 { x: 40.0, y: 2.0, z: 2.0 },
            authored_scale: None,
            mesh_id: None,
            mesh: None,
        }]);
        Arc::make_mut(&mut roster.players)[1].position = Some(Vec3 { x: 18.0, ..pallet_position });
        assert_eq!(
        runtime.offer_target(
            offers[1],
            &settings,
            &local,
            &roster,
            Some(&world),
            now,
            local.updated_at_ms,
        ),
        Ok(Target::World(pallet_key))
    );

    }

    #[test]
    fn one_pallet_cannot_borrow_a_killer_threat_from_another_pallet() {

        let now = Instant::now();
        let (runtime, mut settings, local, mut roster, mut world, offers) = idle_fixture(now);
        settings.world.pallet_range = 20.0;
        let mut entities = world.entities.to_vec();
        let first = &mut entities[1];
        first.position = Vec3 { x: -2.0, ..Default::default() };
        first.geometry = Arc::from([]);
        let mut second = first.clone();
        second.key.address = 0xb000;
        second.position.x = 18.0;
        let second_key = second.key;
        world.entities = Arc::from([entities[0].clone(), entities[1].clone(), second]);
        Arc::make_mut(&mut roster.players)[1].position = Some(Vec3 { x: 18.0, ..Default::default() });
        assert!(
        runtime
            .offer_target(
                offers[1],
                &settings,
                &local,
                &roster,
                Some(&world),
                now,
                local.updated_at_ms,
            )
            .is_err()
    );
        assert_eq!(
        Action::Pallet.target(
            &local,
            &roster,
            Some(&world),
            &settings,
            local.updated_at_ms,
            Some(Target::World(second_key)),
        ),
        Some(Target::World(second_key))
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

        use crate::games::violence_district::action_prompt::ReadError;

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
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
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
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
        assert!(runtime.note().contains("Action UI snapshot is unreliable"));
        assert!(!runtime.note().contains("No visible"));

    }

    #[test]
    fn idle_note_cache_reuses_unchanged_text_and_drops_disabled_or_paused_reasons() {

        let now = Instant::now();
        let (mut runtime, mut settings, local, roster, world, _) = idle_fixture(now);
        let observation = sample(&local, &[], now);
        runtime.observed = Some(observation.clone());
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
        let pointer = runtime.note().as_ptr();
        runtime.observed = Some(observation.clone());
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
        assert_eq!(runtime.note().as_ptr(), pointer);
        settings.world.auto_pallet = false;
        runtime.observed = Some(observation.clone());
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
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
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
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
        let mut observation = sample(&local, &offers, now - __max_age - Duration::from_millis(1));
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
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
        assert!(
        runtime
            .note()
            .contains("Current action prompts are unavailable or stale")
    );
        observation.observed_at = now;
        observation.character += 1;
        runtime.observed = Some(observation.clone());
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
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
        runtime.report_idle(&settings, &local, &roster, Some(&world), None, now, local.updated_at_ms);
        let mut notes = crate::games::violence_district::action_status::Notes::default();
        notes.update([None, None, None, None, Some(runtime.note())], std::array::from_fn(|_| Ok(())), [None; 7]);
        assert!(
        notes
            .text()
            .contains("Self Heal: No visible self-heal or recovery prompt")
    );
        let observation = sample(&local, &offers[..1], now);
        let (offer, target) = runtime
            .offered(&settings, &local, &roster, Some(&world), &observation, now, local.updated_at_ms)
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
        notes.update([None, None, None, None, Some(runtime.note())], std::array::from_fn(|_| Ok(())), [None; 7]);
        assert!(!notes.text().contains("No visible"));
        assert!(
        notes
            .text()
            .contains("Input submitted; game outcome is not confirmed")
    );

    }
}

#[test]
fn interaction_fade_requires_fresh_readable_ui_for_the_current_character() {

    let now = Instant::now();
    let (mut runtime, _, local, _, _) = fixture(now);
    runtime.identity = Some((local.key, local.character_address));
    assert!(!runtime.hud_busy(&local, now));
    for change in 0..7 {

        let mut observation = sample(&local, &[], now);
        observation.progress_visible = true;
        match change {

            0 => {}
            1 => {

                observation.progress_visible = false;
                observation.skill_check_visible = true;

            }
            2 => observation.ui_readable = false,
            3 => observation.observed_at = now - Duration::from_secs(1),
            4 => observation.character += 1,
            5 => observation.read_span = Duration::from_secs(1),
            _ => observation.progress_visible = false,

        }
        runtime.observed = Some(observation);
        assert_eq!(runtime.hud_busy(&local, now), change < 2, "case {change}");

    }

}
