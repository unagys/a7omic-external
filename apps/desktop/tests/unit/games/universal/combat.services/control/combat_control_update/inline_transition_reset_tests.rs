use std::cell::{Cell, RefCell};

use super::*;

#[test]
fn legacy_shadow_change_only_discards_shadow_evaluation() {

    let mut engine = UniversalEngine::default();
    assert_eq!(
        engine
            .combat_mode_transition
            .begin(UniversalCombatRuntimeMode::Legacy),
        CombatModeStep::Ready
    );
    engine.combat_mode_events.push_back(PhysicalMouseEvent::Down);
    engine.trigger_target = Some(44);
    engine.last_click = Some(Instant::now());
    engine.v2_activation_epoch = 9;
    engine.v2_was_active = true;
    engine.state.combat_v2_capabilities = CombatCapabilitiesDto::all();
    engine.state.combat_v2_drop_reason = Some(CombatDropReason::NoTarget);
    engine.state.combat_v2_telemetry = Some(TargetingTelemetryDto { frame_id: 7, ..Default::default() });
    engine.state.combat_v2_dispatch = Some(DispatchReceipt { applied: true, ..Default::default() });
    engine.state.combat_v2_shadow = Some(CombatShadowDiffDto { frame_id: 7, ..Default::default() });

    assert_eq!(
        engine.begin_combat_mode(UniversalCombatRuntimeMode::Shadow),
        CombatModeStep::SameFamilyChanged
    );

    assert_eq!(
        engine.combat_mode_events,
        VecDeque::from([PhysicalMouseEvent::Down])
    );
    assert_eq!(engine.trigger_target, Some(44));
    assert!(engine.last_click.is_some());
    assert_eq!(engine.v2_activation_epoch, 0);
    assert!(!engine.v2_was_active);
    assert_eq!(
        engine.state.combat_v2_capabilities,
        CombatCapabilitiesDto::default()
    );
    assert_eq!(engine.state.combat_v2_drop_reason, None);
    assert_eq!(engine.state.combat_v2_telemetry, None);
    assert_eq!(engine.state.combat_v2_dispatch, None);
    assert_eq!(engine.state.combat_v2_shadow, None);

}

#[test]
fn cross_family_cleanup_blocks_then_retries_before_committing_both_directions() {

    let mut engine = UniversalEngine::default();
    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::Legacy,
                |_, _| panic!("initial mode must not capture"),
                |_, _| panic!("initial mode must not restore"),
            )
            .expect("initial mode must not fail")
            .is_none()
    );
    engine.trigger_target = Some(44);
    engine.last_click = Some(Instant::now());
    engine.session_tools.state.macro_recorder.status = "playing".to_string();
    let operations = RefCell::new(Vec::new());
    let fail_once = Cell::new(true);

    let blocked = engine
        .prepare_combat_mode_with(
            UniversalCombatRuntimeMode::V2,
            |engine, outgoing| {

                operations.borrow_mut().push(("capture", outgoing));
                engine.combat_mode_events.push_back(PhysicalMouseEvent::Down);
                CombatModeCapture::Ready

            },
            |_, outgoing| {

                operations.borrow_mut().push(("restore", outgoing));
                if fail_once.replace(false) {
                    Err("legacy restore failed".to_string())
                } else {
                    Ok(())
                }

            },
        )
        .expect("restore failure is a retryable blocked state")
        .expect("failed cleanup must return a blocked state");

    assert_eq!(
        operations.borrow().as_slice(),
        &[
            ("capture", UniversalCombatRuntimeMode::Legacy),
            ("restore", UniversalCombatRuntimeMode::Legacy),
        ]
    );
    assert_eq!(
        blocked.requested_combat_mode,
        UniversalCombatRuntimeMode::V2
    );
    assert_eq!(
        blocked.applied_combat_mode,
        Some(UniversalCombatRuntimeMode::Legacy)
    );
    assert!(blocked.combat_mode_transition_pending);
    assert_eq!(
        blocked.combat_mode_transition_error.as_deref(),
        Some("legacy restore failed")
    );
    assert_eq!(engine.trigger_target, Some(44));
    assert!(engine.last_click.is_some());
    assert_eq!(engine.session_tools.state.macro_recorder.status, "playing");
    assert_eq!(
        engine.combat_mode_events,
        VecDeque::from([PhysicalMouseEvent::Down])
    );

    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::V2,
                |_, _| panic!("pending cleanup must not capture twice"),
                |_, outgoing| {
                    operations.borrow_mut().push(("restore", outgoing));
                    Ok(())
                },
            )
            .expect("cleanup retry must not fail")
            .is_none()
    );
    assert_eq!(
        engine.state.applied_combat_mode,
        Some(UniversalCombatRuntimeMode::V2)
    );
    assert!(!engine.state.combat_mode_transition_pending);
    assert_eq!(engine.state.combat_mode_transition_error, None);
    assert_eq!(engine.trigger_target, None);
    assert_eq!(engine.last_click, None);
    assert!(engine.combat_mode_events.is_empty());
    assert_eq!(engine.session_tools.state.macro_recorder.status, "playing");

    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::Shadow,
                |_, outgoing| {
                    operations.borrow_mut().push(("capture", outgoing));
                    CombatModeCapture::Ready
                },
                |_, outgoing| {
                    operations.borrow_mut().push(("restore", outgoing));
                    Ok(())
                },
            )
            .expect("reverse cleanup must not fail")
            .is_none()
    );
    assert_eq!(
        operations.borrow().as_slice(),
        &[
            ("capture", UniversalCombatRuntimeMode::Legacy),
            ("restore", UniversalCombatRuntimeMode::Legacy),
            ("restore", UniversalCombatRuntimeMode::Legacy),
            ("capture", UniversalCombatRuntimeMode::V2),
            ("restore", UniversalCombatRuntimeMode::V2),
        ]
    );
    assert_eq!(
        engine.state.applied_combat_mode,
        Some(UniversalCombatRuntimeMode::Shadow)
    );

}

#[test]
fn request_revert_still_finishes_the_started_cleanup_before_resuming() {

    let mut engine = UniversalEngine::default();
    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::Legacy,
                |_, _| panic!("initial mode must not capture"),
                |_, _| panic!("initial mode must not restore"),
            )
            .expect("initial mode must not fail")
            .is_none()
    );
    let captures = Cell::new(0);
    let restores = Cell::new(0);
    let blocked = engine.prepare_combat_mode_with(
        UniversalCombatRuntimeMode::V2,
        |_, outgoing| {

            assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
            captures.set(captures.get() + 1);
            CombatModeCapture::Ready

        },
        |_, outgoing| {

            assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
            restores.set(restores.get() + 1);
            Err("restore failed".to_string())

        },
    );
    assert!(
        blocked
            .expect("restore failure is a retryable blocked state")
            .is_some()
    );

    let resumed = engine.prepare_combat_mode_with(
        UniversalCombatRuntimeMode::Legacy,
        |_, _| panic!("pending cleanup must not capture twice"),
        |_, outgoing| {

            assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
            restores.set(restores.get() + 1);
            Ok(())

        },
    );

    assert!(resumed.expect("reverted cleanup must not fail").is_none());
    assert_eq!(captures.get(), 1);
    assert_eq!(restores.get(), 2);
    assert_eq!(
        engine.state.applied_combat_mode,
        Some(UniversalCombatRuntimeMode::Legacy)
    );
    assert!(!engine.state.combat_mode_transition_pending);
    assert_eq!(engine.state.combat_mode_transition_error, None);

}

#[test]
fn cross_family_switch_waits_for_captured_physical_up_before_restore() {

    let mut engine = UniversalEngine::default();
    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::V2,
                |_, _| panic!("initial mode must not capture"),
                |_, _| panic!("initial mode must not restore"),
            )
            .expect("initial mode must not fail")
            .is_none()
    );
    engine.dispatcher_v2.transition_event_applied(PhysicalButtonEvent::Down);
    let disarms = Cell::new(0);
    let restores = Cell::new(0);

    let blocked = engine
        .prepare_combat_mode_with(
            UniversalCombatRuntimeMode::Legacy,
            |engine, outgoing| {
                engine.capture_combat_mode_events_with(outgoing, [], None, true, || {
                    disarms.set(disarms.get() + 1);
                })
            },
            |_, _| {

                restores.set(restores.get() + 1);
                Ok(())

            },
        )
        .expect("physical hold is retryable")
        .expect("a held physical button must block the transition");

    assert!(blocked.combat_mode_transition_pending);
    assert!(
        blocked
            .combat_mode_transition_error
            .as_deref()
            .is_some_and(|error| error.contains("physical mouse release"))
    );
    assert_eq!(disarms.get(), 0);
    assert_eq!(restores.get(), 0);
    assert!(engine.dispatcher_v2.physical_mouse_down());

    let resumed = engine.prepare_combat_mode_with(
        UniversalCombatRuntimeMode::Legacy,
        |engine, outgoing| {
            engine.capture_combat_mode_events_with(
                outgoing,
                [PhysicalMouseEvent::Up],
                None,
                false,
                || disarms.set(disarms.get() + 1),
            )
        },
        |engine, outgoing| {

            assert_eq!(outgoing, UniversalCombatRuntimeMode::V2);
            assert_eq!(
                engine.combat_mode_events,
                VecDeque::from([PhysicalMouseEvent::Up])
            );
            restores.set(restores.get() + 1);
            Ok(())

        },
    );

    assert!(resumed.expect("captured up must resume cleanup").is_none());
    assert_eq!(disarms.get(), 1);
    assert_eq!(restores.get(), 1);
    assert!(engine.combat_mode_events.is_empty());
    assert!(!engine.combat_mode_waiting_for_physical_up);
    assert_eq!(
        engine.state.applied_combat_mode,
        Some(UniversalCombatRuntimeMode::Legacy)
    );

}

#[test]
fn pending_physical_down_waits_for_raw_up_and_keeps_handoff_order() {

    let mut engine = UniversalEngine::default();
    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::V2,
                |_, _| panic!("initial mode must not capture"),
                |_, _| panic!("initial mode must not restore"),
            )
            .expect("initial mode must not fail")
            .is_none()
    );
    engine.dispatcher_v2.queue_transition_event(PhysicalButtonEvent::Down);
    let disarms = Cell::new(0);
    let restores = Cell::new(0);

    let blocked = engine
        .prepare_combat_mode_with(
            UniversalCombatRuntimeMode::Legacy,
            |engine, outgoing| {
                engine.capture_combat_mode_events_with(outgoing, [], None, false, || {
                    disarms.set(disarms.get() + 1);
                })
            },
            |_, _| {

                restores.set(restores.get() + 1);
                Ok(())

            },
        )
        .expect("pending physical down is retryable")
        .expect("pending physical down must block cleanup");

    assert!(blocked.combat_mode_transition_pending);
    assert_eq!(disarms.get(), 0);
    assert_eq!(restores.get(), 0);
    assert_eq!(
        engine.combat_mode_events,
        VecDeque::from([PhysicalMouseEvent::Down])
    );

    let resumed = engine.prepare_combat_mode_with(
        UniversalCombatRuntimeMode::Legacy,
        |engine, outgoing| {
            engine.capture_combat_mode_events_with(
                outgoing,
                [PhysicalMouseEvent::Up],
                None,
                false,
                || disarms.set(disarms.get() + 1),
            )
        },
        |engine, outgoing| {

            assert_eq!(outgoing, UniversalCombatRuntimeMode::V2);
            assert_eq!(
                engine.combat_mode_events,
                VecDeque::from([PhysicalMouseEvent::Down, PhysicalMouseEvent::Up,])
            );
            restores.set(restores.get() + 1);
            Ok(())

        },
    );

    assert!(resumed.expect("raw up must resume cleanup").is_none());
    assert_eq!(disarms.get(), 1);
    assert_eq!(restores.get(), 1);
    assert!(engine.combat_mode_events.is_empty());

}

#[test]
fn legacy_switch_waits_for_raw_up_after_an_applied_physical_down() {

    let mut engine = UniversalEngine::default();
    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::Legacy,
                |_, _| panic!("initial mode must not capture"),
                |_, _| panic!("initial mode must not restore"),
            )
            .expect("initial mode must not fail")
            .is_none()
    );
    engine.legacy_physical_down = true;
    let disarms = Cell::new(0);
    let restores = Cell::new(0);

    let blocked = engine
        .prepare_combat_mode_with(
            UniversalCombatRuntimeMode::V2,
            |engine, outgoing| {
                engine.capture_combat_mode_events_with(outgoing, [], None, true, || {
                    disarms.set(disarms.get() + 1)
                })
            },
            |_, _| {

                restores.set(restores.get() + 1);
                Ok(())

            },
        )
        .expect("physical hold is retryable")
        .expect("a held physical button must block the transition");

    assert!(blocked.combat_mode_transition_pending);
    assert_eq!(disarms.get(), 0);
    assert_eq!(restores.get(), 0);

    let resumed = engine.prepare_combat_mode_with(
        UniversalCombatRuntimeMode::V2,
        |engine, outgoing| {
            engine.capture_combat_mode_events_with(
                outgoing,
                [PhysicalMouseEvent::Up],
                None,
                false,
                || disarms.set(disarms.get() + 1),
            )
        },
        |engine, outgoing| {

            assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
            assert_eq!(
                engine.combat_mode_events,
                VecDeque::from([PhysicalMouseEvent::Up])
            );
            restores.set(restores.get() + 1);
            Ok(())

        },
    );

    assert!(resumed.expect("captured up must resume cleanup").is_none());
    assert_eq!(disarms.get(), 1);
    assert_eq!(restores.get(), 1);
    assert!(!engine.legacy_physical_down);
    assert!(engine.combat_mode_events.is_empty());

}

#[test]
fn pending_legacy_down_keeps_raw_event_order_until_up() {

    let mut engine = UniversalEngine::default();
    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::Legacy,
                |_, _| panic!("initial mode must not capture"),
                |_, _| panic!("initial mode must not restore"),
            )
            .expect("initial mode must not fail")
            .is_none()
    );

    let blocked = engine
        .prepare_combat_mode_with(
            UniversalCombatRuntimeMode::V2,
            |engine, outgoing| {
                engine.capture_combat_mode_events_with(
                    outgoing,
                    [PhysicalMouseEvent::Down],
                    None,
                    false,
                    || panic!("pending physical down must keep the hook active"),
                )
            },
            |_, _| panic!("pending physical down must not restore"),
        )
        .expect("pending physical down is retryable")
        .expect("pending physical down must block cleanup");

    assert!(blocked.combat_mode_transition_pending);
    assert_eq!(
        engine.combat_mode_events,
        VecDeque::from([PhysicalMouseEvent::Down])
    );

    let resumed = engine.prepare_combat_mode_with(
        UniversalCombatRuntimeMode::V2,
        |engine, outgoing| {
            engine.capture_combat_mode_events_with(outgoing, [PhysicalMouseEvent::Up], None, false, || {})
        },
        |engine, outgoing| {

            assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
            assert_eq!(
                engine.combat_mode_events,
                VecDeque::from([PhysicalMouseEvent::Down, PhysicalMouseEvent::Up])
            );
            Ok(())

        },
    );

    assert!(resumed.expect("raw up must resume cleanup").is_none());
    assert!(engine.combat_mode_events.is_empty());

}

#[test]
fn stale_applied_flags_do_not_wait_after_the_raw_up_was_consumed() {

    for outgoing in [UniversalCombatRuntimeMode::Legacy, UniversalCombatRuntimeMode::V2] {

        let requested = if outgoing == UniversalCombatRuntimeMode::V2 {
            UniversalCombatRuntimeMode::Legacy
        } else {
            UniversalCombatRuntimeMode::V2
        };
        let mut engine = UniversalEngine::default();
        assert!(
            engine
                .prepare_combat_mode_with(
                    outgoing,
                    |_, _| panic!("initial mode must not capture"),
                    |_, _| panic!("initial mode must not restore"),
                )
                .expect("initial mode must not fail")
                .is_none()
        );
        if outgoing == UniversalCombatRuntimeMode::V2 {
            engine.dispatcher_v2.transition_event_applied(PhysicalButtonEvent::Down);
        } else {
            engine.legacy_physical_down = true;
        }
        let restores = Cell::new(0);

        let switched = engine.prepare_combat_mode_with(
            requested,
            |engine, outgoing| {
                engine.capture_combat_mode_events_with(outgoing, [], None, false, || {})
            },
            |_, restored| {

                assert_eq!(restored, outgoing);
                restores.set(restores.get() + 1);
                Ok(())

            },
        );

        assert!(
            switched
                .expect("stale applied state must not block")
                .is_none()
        );
        assert_eq!(restores.get(), 1);

    }

}

#[test]
fn automated_legacy_trigger_state_does_not_count_as_a_physical_hold() {

    let mut engine = UniversalEngine::default();
    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::Legacy,
                |_, _| panic!("initial mode must not capture"),
                |_, _| panic!("initial mode must not restore"),
            )
            .expect("initial mode must not fail")
            .is_none()
    );
    engine.trigger_fired = Some(0x1234);
    let restores = Cell::new(0);

    let switched = engine.prepare_combat_mode_with(
        UniversalCombatRuntimeMode::V2,
        |engine, outgoing| {
            engine.capture_combat_mode_events_with(outgoing, [], None, false, || {})
        },
        |_, outgoing| {

            assert_eq!(outgoing, UniversalCombatRuntimeMode::Legacy);
            restores.set(restores.get() + 1);
            Ok(())

        },
    );

    assert!(
        switched
            .expect("trigger state must not block cleanup")
            .is_none()
    );
    assert_eq!(restores.get(), 1);
    assert!(engine.trigger_fired.is_none());

}

#[test]
fn physical_hold_restores_redirected_memory_on_every_waiting_frame() {

    for outgoing in [UniversalCombatRuntimeMode::Legacy, UniversalCombatRuntimeMode::V2] {

        let requested = if outgoing == UniversalCombatRuntimeMode::V2 {
            UniversalCombatRuntimeMode::Legacy
        } else {
            UniversalCombatRuntimeMode::V2
        };
        let mut engine = UniversalEngine::default();
        assert!(
            engine
                .prepare_combat_mode_with(
                    outgoing,
                    |_, _| panic!("initial mode must not capture"),
                    |_, _| panic!("initial mode must not restore"),
                )
                .expect("initial mode must not fail")
                .is_none()
        );
        let captures = Cell::new(0);
        let memory_restores = Cell::new(0);
        let full_restores = Cell::new(0);

        let first = engine
            .prepare_combat_mode_with_memory(
                requested,
                |_, restored| {

                    assert_eq!(restored, outgoing);
                    captures.set(captures.get() + 1);
                    CombatModeCapture::WaitingForPhysicalUp

                },
                |_, restored| {

                    assert_eq!(restored, outgoing);
                    memory_restores.set(memory_restores.get() + 1);
                    Err("memory write failed".to_string())

                },
                |_, _| {

                    full_restores.set(full_restores.get() + 1);
                    Ok(())

                },
            )
            .expect("physical hold is retryable")
            .expect("physical hold must block cleanup");

        assert!(
            first
                .combat_mode_transition_error
                .as_deref()
                .is_some_and(|error| error.contains("memory restore is still retrying"))
        );
        assert_eq!(memory_restores.get(), 1);
        assert_eq!(full_restores.get(), 0);

        let second = engine
            .prepare_combat_mode_with_memory(
                requested,
                |_, restored| {

                    assert_eq!(restored, outgoing);
                    captures.set(captures.get() + 1);
                    CombatModeCapture::WaitingForPhysicalUp

                },
                |_, restored| {

                    assert_eq!(restored, outgoing);
                    memory_restores.set(memory_restores.get() + 1);
                    Ok(())

                },
                |_, _| {

                    full_restores.set(full_restores.get() + 1);
                    Ok(())

                },
            )
            .expect("memory restore retry must stay recoverable")
            .expect("physical hold must still block cleanup");

        assert!(
            second.combat_mode_transition_error.as_deref().is_some_and(
                |error| !error.contains("memory restore is still retrying")
            )
        );
        assert_eq!(memory_restores.get(), 2);
        assert_eq!(full_restores.get(), 0);

        let finished = engine.prepare_combat_mode_with_memory(
            requested,
            |_, restored| {

                assert_eq!(restored, outgoing);
                captures.set(captures.get() + 1);
                CombatModeCapture::Ready

            },
            |_, _| panic!("ready capture goes directly to full cleanup"),
            |_, restored| {

                assert_eq!(restored, outgoing);
                full_restores.set(full_restores.get() + 1);
                Ok(())

            },
        );

        assert!(finished.expect("full cleanup must succeed").is_none());
        assert_eq!(captures.get(), 3);
        assert_eq!(memory_restores.get(), 2);
        assert_eq!(full_restores.get(), 1);

    }

}

#[test]
fn hook_overflow_is_fatal_and_never_waits_forever_on_a_lost_up() {

    let mut engine = UniversalEngine::default();
    assert!(
        engine
            .prepare_combat_mode_with(
                UniversalCombatRuntimeMode::V2,
                |_, _| panic!("initial mode must not capture"),
                |_, _| panic!("initial mode must not restore"),
            )
            .expect("initial mode must not fail")
            .is_none()
    );
    engine.dispatcher_v2.queue_transition_event(PhysicalButtonEvent::Down);
    let disarms = Cell::new(0);
    let restores = Cell::new(0);

    let fatal = engine.prepare_combat_mode_with(
        UniversalCombatRuntimeMode::Legacy,
        |engine, outgoing| {
            engine.capture_combat_mode_events_with(
                outgoing,
                [],
                Some("physical mouse event queue overflowed".to_string()),
                false,
                || disarms.set(disarms.get() + 1),
            )
        },
        |_, _| {

            restores.set(restores.get() + 1);
            Ok(())

        },
    );

    assert_eq!(
        fatal,
        Err(
            "mouse hook failed during combat mode transition: physical mouse event queue overflowed"
                .to_string()
        )
    );
    assert_eq!(disarms.get(), 1);
    assert_eq!(restores.get(), 0);
    assert!(engine.combat_mode_events.is_empty());
    assert!(!engine.combat_mode_waiting_for_physical_up);

}

#[test]
fn captured_event_order_resolves_the_final_physical_state() {

    assert!(physical_mouse_held_after(true, &VecDeque::new()));
    assert!(!physical_mouse_held_after(false, &VecDeque::new()));
    assert!(!physical_mouse_held_after(
        true,
        &VecDeque::from([PhysicalMouseEvent::Up])
    ));
    assert!(physical_mouse_held_after(
        false,
        &VecDeque::from([PhysicalMouseEvent::Down])
    ));
    assert!(!physical_mouse_held_after(
        false,
        &VecDeque::from([PhysicalMouseEvent::Down, PhysicalMouseEvent::Up])
    ));

}
