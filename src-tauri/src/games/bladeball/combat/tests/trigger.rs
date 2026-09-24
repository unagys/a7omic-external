const __TEST_FURY_BURST_LIMIT: u32 = 4;

#[test]
fn trigger_fires_once_and_rearms_on_target_or_ball_change() {
    let mut latch = TriggerLatch::default();
    assert!(observe_trigger(&mut latch, true, true, Some("a"), true, true).fire);
    assert!(!observe_trigger(&mut latch, true, true, Some("a"), true, true).fire);
    assert!(observe_trigger(&mut latch, true, true, Some("a"), false, true).armed);
    assert!(observe_trigger(&mut latch, true, true, Some("a"), true, true).fire);
    assert!(observe_trigger(&mut latch, true, true, Some("b"), true, true).fire);
    assert!(!observe_trigger(&mut latch, true, true, None, false, true).fire);
    assert!(!observe_trigger(&mut latch, false, true, Some("b"), true, true).fire);
    assert!(observe_trigger(&mut latch, true, true, Some("b"), true, true).fire);
}

#[test]
fn trigger_primes_current_target_after_focus_returns() {
    let mut latch = TriggerLatch::default();
    assert!(!observe_trigger(&mut latch, true, false, Some("a"), true, true).fire);
    assert!(!observe_trigger(&mut latch, true, true, Some("a"), true, true).fire);
    assert!(!observe_trigger(&mut latch, true, true, Some("a"), true, true).fire);
    assert!(observe_trigger(&mut latch, true, true, Some("a"), false, true).armed);
    assert!(observe_trigger(&mut latch, true, true, Some("a"), true, true).fire);
}

#[test]
fn trigger_interrupt_drops_stale_work_without_losing_a_new_ball() {
    let mut latch = TriggerLatch::default();
    assert!(observe_trigger(&mut latch, true, true, Some("a"), true, true).fire);

    latch.interrupt(true, true);
    assert!(observe_trigger(&mut latch, true, true, Some("b"), true, true).fire);

    latch.interrupt(true, false);
    assert!(!observe_trigger(&mut latch, true, true, Some("c"), true, true).fire);
    assert!(observe_trigger(&mut latch, true, true, Some("c"), false, true).armed);
    assert!(observe_trigger(&mut latch, true, true, Some("c"), true, true).fire);
}

#[test]
fn suppressed_trigger_does_not_fire_late() {
    let mut latch = TriggerLatch::default();
    let trigger = observe_trigger(&mut latch, true, true, Some("a"), true, true);
    assert_eq!(
        choose_owner(true, false, false, trigger.fire, false, false),
        CombatOwner::ManualSpam
    );
    let next = observe_trigger(&mut latch, true, true, Some("a"), true, true);
    assert!(!next.fire);
    assert_eq!(
        choose_owner(false, false, false, next.fire, false, false),
        CombatOwner::None
    );
}

#[test]
fn scheduler_drops_catch_up_and_emits_one_pulse_per_tick() {
    let start = Instant::now();
    for rate in [50, 100, 300, 1_000] {
        let mut scheduler = PulseAccumulator::default();
        assert_eq!(scheduler.tick(true, rate, start), 0);
        assert_eq!(
            scheduler.tick(true, rate, start + Duration::from_secs(1)),
            1
        );
        assert_eq!(scheduler.dropped, u64::from(rate - 1));
    }
}

#[test]
fn scheduler_tracks_requested_rates_with_a_fake_clock() {
    let start = Instant::now();
    for rate in [50, 100, 300, 1_000] {
        let mut scheduler = PulseAccumulator::default();
        let mut pulses = scheduler.tick(true, rate, start);
        for millisecond in 1..=1_000 {
            pulses += scheduler.tick(true, rate, start + Duration::from_millis(millisecond));
        }
        assert_eq!(pulses, u32::from(rate));
        assert_eq!(scheduler.dropped, 0);
    }
}

#[test]
fn fury_scheduler_emits_bounded_bursts_without_stall_backlog() {
    let start = Instant::now();
    let mut scheduler = PulseAccumulator::default();

    assert_eq!(
        scheduler.tick_burst(true, 500, start, __TEST_FURY_BURST_LIMIT),
        0
    );
    assert_eq!(
        scheduler.tick_burst(
            true,
            500,
            start + Duration::from_millis(4),
            __TEST_FURY_BURST_LIMIT,
        ),
        2
    );
    assert_eq!(scheduler.dropped, 0);
    assert_eq!(
        scheduler.tick_burst(
            true,
            500,
            start + Duration::from_secs(1),
            __TEST_FURY_BURST_LIMIT,
        ),
        1
    );
    assert_eq!(scheduler.dropped, 497);
}

#[test]
fn fury_default_rate_stays_small_per_control_pass() {
    let start = Instant::now();
    let mut scheduler = PulseAccumulator::default();
    let mut pulses = 0;

    assert_eq!(
        scheduler.tick_burst(true, 500, start, __TEST_FURY_BURST_LIMIT),
        0
    );
    for tick in 1..=250 {
        let due = scheduler.tick_burst(
            true,
            500,
            start + Duration::from_millis(tick * 4),
            __TEST_FURY_BURST_LIMIT,
        );
        assert!(due <= 2);
        pulses += due;
    }

    assert_eq!(pulses, 500);
    assert_eq!(scheduler.dropped, 0);
}

#[test]
fn scheduler_resets_debt_on_rate_change_and_pause() {
    let start = Instant::now();
    let mut scheduler = PulseAccumulator::default();
    assert_eq!(scheduler.tick(true, 100, start), 0);
    assert_eq!(
        scheduler.tick(true, 100, start + Duration::from_millis(50)),
        1
    );
    assert_eq!(scheduler.dropped, 4);
    assert_eq!(
        scheduler.tick(true, 300, start + Duration::from_millis(51)),
        0
    );
    assert_eq!(
        scheduler.tick(false, 300, start + Duration::from_secs(1)),
        0
    );
    assert_eq!(scheduler.tick(true, 300, start + Duration::from_secs(2)), 0);
}

#[test]
fn partial_batches_count_complete_pairs_only() {
    let calls = Arc::new(Mutex::new(FakeCalls {
        partial_events: Some(5),
        ..Default::default()
    }));
    let now = Instant::now();
    let mut dispatcher = InputDispatcher::with_sink(
        Box::new(FakeInput {
            calls: calls.clone(),
        }),
        now,
    );
    assert!(dispatcher.begin_tick(now).is_none());
    let receipt = dispatcher
        .send_input(InputRequest::Spam {
            mode: InputMode::Normal,
            parry_type: ParryType::Keyboard,
            key: 70,
            pulses: 4,
            alternate_devices: false,
            press: InputPress::NoHold,
        })
        .unwrap();
    let InputDispatchReceipt::Spam(receipt) = receipt else {
        panic!("wrong receipt");
    };
    assert_eq!(receipt.completed_pulses, 2);
    assert!(receipt.emergency_release);
    assert_eq!(calls.lock().unwrap().spam, vec![4]);
}
use super::*;
