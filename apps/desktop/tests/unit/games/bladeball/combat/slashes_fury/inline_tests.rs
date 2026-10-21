use std::sync::{Arc, Mutex};

use super::*;
use crate::games::bladeball::combat::tests::{FakeCalls, FakeInput};

#[derive(Default)]
struct DeferredCalls {
    submitted: Vec<u32>,
    result: Option<(Instant, InputDispatchReceipt)>,
    cancelled: u32,
}

struct DeferredInput(Arc<Mutex<DeferredCalls>>);

impl InputSink for DeferredInput {
    fn send_input(&mut self, _request: InputRequest) -> Result<InputDispatchReceipt, String> {

        panic!("spam must use the deferred path")

    }

    fn submit_spam(
        &mut self,
        request: InputRequest,
        _guard: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    ) -> Result<Option<InputDispatchReceipt>, String> {

        let InputRequest::Spam { pulses, .. } = request else {
            panic!("wrong request")
        };
        self.0.lock().unwrap().submitted.push(pulses);
        Ok(None)

    }

    fn poll_spam(&mut self) -> Option<(Instant, Result<InputDispatchReceipt, String>)> {

        self.0.lock().unwrap().result.take().map(|(at, receipt)| (at, Ok(receipt)))

    }

    fn spam_ready(&self) -> bool {

        self.0.lock().unwrap().result.is_some()

    }

    fn cancel_spam(&mut self) {

        let mut calls = self.0.lock().unwrap();
        calls.result = None;
        calls.cancelled += 1;

    }
}

fn deferred_receipt(completed: u32) -> InputDispatchReceipt {

    InputDispatchReceipt::Spam(SpamReceipt {
        sequence: 7,
        requested_pulses: 1,
        completed_pulses: completed,
        requested_events: 2,
        sent_events: completed * 2,
        dispatch_ms: 5.0,
        emergency_release: false,
    })

}

#[test]
fn fury_pending_start_waits_for_its_receipt_without_repeating_the_batch() {

    let now = Instant::now();
    for external2 in [false, true] {

        let calls = Arc::new(Mutex::new(DeferredCalls::default()));
        let mut engine = CombatEngine {
            input: InputDispatcher::with_sink(Box::new(DeferredInput(calls.clone())), now),
            ..Default::default()
        };
        let settings = AppSettings::default();
        let activity = CombatActivity { auto_parry: true, ..Default::default() };
        let feature = FeatureActivity { input_allowed: true, ..Default::default() };
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(0);
        ball.slashes_fury_active = true;
        engine.slashes_fury.observe(true, true, &ball, now);
        engine.state.owner = CombatOwner::AutoSpam;
        engine.dispatch_owner(
            ball.clone(),
            CombatOwner::AutoSpam,
            None,
            false,
            external2,
            Duration::from_millis(500),
            &settings,
            feature,
            None,
            now,
        );
        assert_eq!(engine.slashes_fury.start_burst_pulses(), 1);
        assert_eq!(engine.auto_rate.value(now), 0.0);
        assert_eq!(engine.next_spam_input(&settings, activity, now), None);
        let pending_at = now + Duration::from_millis(3);
        let pending = engine.dispatch_owner(
            ball.clone(),
            CombatOwner::AutoSpam,
            None,
            false,
            external2,
            Duration::from_millis(500),
            &settings,
            feature,
            None,
            pending_at,
        );
        assert_eq!(pending.decision, "spam_input_pending");
        assert_eq!(calls.lock().unwrap().submitted, vec![1]);
        let completed = now + Duration::from_millis(4);
        calls.lock().unwrap().result = Some((completed, deferred_receipt(1)));
        let poll_at = now + Duration::from_millis(5);
        assert_eq!(engine.next_spam_input(&settings, activity, poll_at), Some(poll_at));
        engine.dispatch_owner(
            ball,
            CombatOwner::AutoSpam,
            None,
            false,
            external2,
            Duration::from_millis(500),
            &settings,
            feature,
            None,
            poll_at,
        );
        assert_eq!(engine.slashes_fury.start_burst_pulses(), 0);
        assert_eq!(calls.lock().unwrap().submitted, vec![1]);
        assert_eq!(engine.auto_rate.samples.front(), Some(&(completed, 1)));

    }

}

#[test]
fn fury_pending_receipt_is_revoked_when_dispatch_context_changes() {

    let now = Instant::now();
    for change in 0..5 {

        let calls = Arc::new(Mutex::new(DeferredCalls::default()));
        let mut engine = CombatEngine {
            input: InputDispatcher::with_sink(Box::new(DeferredInput(calls.clone())), now),
            ..Default::default()
        };
        let settings = AppSettings::default();
        let feature = FeatureActivity { input_allowed: true, ..Default::default() };
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(0);
        ball.slashes_fury_active = true;
        engine.slashes_fury.observe(true, true, &ball, now);
        engine.dispatch_owner(
            ball.clone(),
            CombatOwner::AutoSpam,
            None,
            false,
            true,
            Duration::from_millis(500),
            &settings,
            feature,
            None,
            now,
        );
        calls.lock().unwrap().result = Some((now, deferred_receipt(1)));
        let later = now + Duration::from_millis(5);
        let owner = match change {

            0 => {

                ball.ball_id = Some("replacement".into());
                CombatOwner::AutoSpam

            }
            1 => {

                ball.pass_generation += 1;
                CombatOwner::AutoSpam

            }
            2 => {

                let mut inactive = ball.clone();
                inactive.local_alive = false;
                engine.observe_rally(&inactive, now);
                CombatOwner::AutoSpam

            }
            3 => {

                engine.slashes_fury.start_charging(&ball, later);
                CombatOwner::AutoSpam

            }
            _ => CombatOwner::None,

        };
        engine.dispatch_owner(
            ball,
            owner,
            None,
            false,
            true,
            Duration::from_millis(500),
            &settings,
            feature,
            None,
            later,
        );
        assert_eq!(engine.pending_spam.is_some(), change != 4);
        assert_eq!(engine.slashes_fury.start_burst_pulses(), 1);
        assert_eq!(engine.auto_rate.value(later), 0.0);
        assert_eq!(calls.lock().unwrap().cancelled, 1);

    }

}

#[test]
fn fury_spam_deadline_starts_with_the_first_charge_batch() {

    let now = Instant::now();
    let activity = CombatActivity { auto_parry: true, ..Default::default() };
    for external2 in [false, true] {

        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine::default();
        let mut settings = AppSettings::default();
        settings.auto_spam.slashes_fury_rps = 500;
        engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(0);
        ball.slashes_fury_active = true;
        assert!(engine.slashes_fury.observe(true, true, &ball, now));
        engine.state.owner = CombatOwner::AutoSpam;
        assert_eq!(engine.next_spam_input(&settings, activity, now), Some(now));
        let feature = FeatureActivity {
            input_allowed: true,
            external2_mode: external2,
            ..Default::default()
        };
        engine.dispatch_owner(
            ball.clone(),
            CombatOwner::AutoSpam,
            None,
            false,
            external2,
            Duration::from_millis(500),
            &settings,
            feature,
            None,
            now,
        );

        let due = now + slashes_fury_counter_grace;
        assert_eq!(engine.next_spam_input(&settings, activity, now), Some(due));
        engine.input.begin_tick(due);
        engine.dispatch_owner(
            ball,
            CombatOwner::AutoSpam,
            None,
            false,
            external2,
            Duration::from_millis(500),
            &settings,
            feature,
            None,
            due,
        );
        assert_eq!(engine.next_spam_input(&settings, activity, due), Some(due + slashes_fury_counter_grace));
        let calls = calls.lock().unwrap();
        let sent = if external2 { &calls.external2_spam } else { &calls.spam };
        assert_eq!(sent, &[1, 1]);

    }

}

#[test]
fn fury_spam_deadline_preserves_tail_and_handoff_guards() {

    let now = Instant::now();
    let activity = CombatActivity { auto_parry: true, ..Default::default() };
    let settings = AppSettings::default();
    let mut engine = CombatEngine::default();
    let mut ball = fury_ball();
    engine.state.owner = CombatOwner::AutoSpam;
    assert!(!engine.slashes_fury.observe(true, true, &ball, now));
    assert_eq!(engine.next_spam_input(&settings, activity, now), None);

    ball.slashes_fury_counter = Some(32);
    assert!(engine.slashes_fury.observe(true, true, &ball, now));
    engine.slashes_fury.record_input(1, now);
    engine.auto_spam.rate = settings.auto_spam.slashes_fury_rps;
    engine.auto_spam.last_tick = Some(now);
    assert_eq!(engine.next_spam_input(&settings, activity, now), Some(now + Duration::from_millis(120)));
    assert_eq!(engine.next_spam_input(&settings, CombatActivity::default(), now), None);
    engine.input.backoff_until = Some(now + Duration::from_millis(100));
    assert_eq!(engine.next_spam_input(&settings, activity, now), None);
    engine.input.backoff_until = None;
    ball.slashes_fury_counter = Some(35);
    assert!(!engine.slashes_fury.observe(true, true, &ball, now));
    assert_eq!(engine.next_spam_input(&settings, activity, now), None);

}

#[test]
fn fury_rate_does_not_wait_for_game_frames() {

    assert_eq!(slashes_fury_rate(500, Some(60.0)), 500);
    assert_eq!(slashes_fury_rate(500, Some(120.0)), 500);
    assert_eq!(slashes_fury_rate(50, Some(240.0)), 50);
    assert_eq!(slashes_fury_rate(500, Some(0.0)), 500);
    assert_eq!(slashes_fury_rate(500, Some(f32::NAN)), 500);
    assert_eq!(slashes_fury_rate(500, None), 500);

}

#[test]
fn confirmed_parry_return_releases_handoff_without_a_second_motion_sample() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(35);
    assert!(!state.observe(true, true, &ball, now));
    assert!(state.blocks_auto_parry());
    ball.dribble_rearmed = true;
    ball.local_target = true;
    ball.pass_phase = "armed".into();
    ball.observed_ball_velocity = None;
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(1)));
    assert!(state.released_handoff());
    assert!(!state.blocks_auto_parry());

}

#[test]
fn terminal_contact_role_cycle_does_not_wait_for_charge_motion() {

    let now = Instant::now();
    for invalid in 0..10 {

        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(35);
        assert!(!state.observe(true, true, &ball, now));
        state.handoff_departed = true;
        ball.return_confirmed = true;
        ball.pass_phase = "armed".into();
        ball.local_target = true;
        ball.local_player = Some("local".into());
        ball.from = Some("other".into());
        ball.current_contact = true;
        ball.distance = Some(6.9011188);
        ball.closing_speed = Some(291.9072);
        ball.conservative_tti_ms = Some(3.3753498);
        ball.required_lead_ms = Some(60.0);
        ball.observed_ball_velocity = None;
        ball.velocity = Some(Default::default());
        match invalid {

            1 => state.handoff_departed = false,
            2 => ball.slashes_fury_counter = Some(34),
            3 => ball.snapshot_consistent = false,
            4 => ball.local_target = false,
            5 => ball.return_confirmed = false,
            6 => ball.pass_phase = "outbound_proof".into(),
            7 => ball.current_contact = false,
            8 => ball.from = Some("local".into()),
            9 => ball.conservative_tti_ms = Some(61.0),
            _ => {}

        }
        assert_eq!(
            state.observe(true, true, &ball, now + Duration::from_millis(1)),
            invalid == 2
        );
        assert_eq!(state.released_handoff(), invalid == 0, "case {invalid}");
        assert_eq!(state.blocks_auto_parry(), invalid != 0, "case {invalid}");
        assert_eq!(state.charging(), invalid == 2);

    }

}

#[test]
fn stale_charge_counter_yields_to_a_separated_physical_return() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(0);
    assert!(state.observe(true, true, &ball, now));
    ball.local_player = Some("local".into());
    ball.from = Some("other".into());
    ball.local_target = true;
    ball.pass_phase = "armed".into();
    ball.distance = Some(206.86859);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: -182.41705, y: 25.549822, z: 94.158615 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 218.86902, y: -9.350409, z: -98.75638 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.closing_speed = Some(239.0);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(1)));
    assert!(state.blocks_auto_parry());
    ball.slashes_fury_counter = Some(34);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(1)));
    assert!(state.released_handoff());
    assert!(!state.blocks_auto_parry());
    assert_eq!(state.limit(1, now + Duration::from_millis(2)), 0);

}

fn fury_ball() -> BallTelemetryDto {

    BallTelemetryDto {
        ball_id: Some("ball".to_string()),
        real_ball: true,
        local_alive: true,
        local_target: true,
        snapshot_consistent: true,
        distance: Some(30.0),
        speed: Some(20.0),
        ability_takeover_active: true,
        ability_takeover_name: Some("Slashes of Fury".to_string()),
        ability_takeover_policy: "ball_control".to_string(),
        ability_takeover_reason: "ability_trigger_confirmed".to_string(),
        ..Default::default()
    }

}

#[test]
fn fury_charges_with_auto_parry_when_general_spam_is_off() {

    let mut settings = AppSettings::default();
    let activity = CombatActivity { auto_parry: true, ..Default::default() };
    assert!(slashes_fury_enabled(&settings, activity));
    let feature = CombatEngine::auto_activity(&settings, activity, CombatGuards::default(), None, true);
    assert!(feature.slashes_fury);

    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(1);
    assert!(SlashesFurySpam::default().observe(true, true, &ball, Instant::now()));

    assert!(!slashes_fury_enabled(&settings, CombatActivity::default()));
    settings.auto_spam.slashes_fury = false;
    assert!(!slashes_fury_enabled(&settings, activity));

}

#[test]
fn armed_fury_without_a_catch_keeps_auto_parry_available() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = None;
    ball.distance = Some(121.0);
    ball.speed = Some(750.0);
    ball.closing_speed = Some(750.0);
    ball.conservative_tti_ms = Some(130.0);

    assert!(!state.observe(true, true, &ball, now));
    assert!(state.blocks_normal_spam());
    assert!(!state.blocks_auto_parry());

    ball.slashes_fury_counter = Some(0);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(10)));
    assert!(state.blocks_auto_parry());

}

#[test]
fn confirmed_fury_keeps_the_pre_catch_curve_turn() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.ability_cooldown_component = Some(-0.5);
    ball.slashes_fury_triggered = true;
    ball.distance = Some(105.5013);
    assert!(!state.observe(true, true, &ball, now));
    assert!(state.blocks_auto_parry());
    assert_eq!(state.limit(2, now), 0);

    ball.slashes_fury_triggered = false;
    ball.ability_takeover_active = false;
    ball.ability_takeover_reason = "ability_return_observed".into();
    ball.distance = Some(111.3819);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(80)));
    ball.distance = Some(51.43182);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(725)));
    assert!(state.blocks_auto_parry());
    assert_eq!(state.limit(2, now + Duration::from_millis(725)), 0);

    ball.distance = Some(18.864113);
    ball.slashes_fury_counter = Some(0);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(1_030)));
    assert!(state.charging());
    assert_eq!(state.start_burst_pulses(), slashes_fury_start_burst);

}

#[test]
fn confirmed_fury_releases_when_ready_or_expired() {

    let now = Instant::now();
    for ready in [false, true] {

        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.ability_cooldown_component = Some(-0.5);
        assert!(!state.observe(true, true, &ball, now));
        assert!(state.blocks_auto_parry());
        ball.ability_takeover_active = false;
        if ready {
            ball.ability_cooldown_component = Some(0.5);
        }
        let elapsed = if ready { 100 } else { 3_001 };
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(elapsed)));
        assert!(!state.blocks_auto_parry());

    }

}

#[test]
fn dark_or_missing_ability_without_confirmation_keeps_parry_available() {

    let now = Instant::now();
    for component in [None, Some(f32::NAN), Some(-0.5), Some(0.5)] {

        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.ability_cooldown_component = component;
        ball.ability_takeover_reason = "ability_trigger_pending".into();
        assert!(!state.observe(true, true, &ball, now));
        assert!(!state.blocks_auto_parry());
        assert_eq!(state.limit(2, now), 0);

    }

}

#[test]
fn visible_zero_counter_can_start_before_the_ball_slows() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.ability_takeover_active = false;
    ball.slashes_fury_triggered = false;
    ball.slashes_fury_counter = Some(0);
    ball.distance = Some(27.8);
    ball.speed = Some(177.6);
    assert!(state.observe(true, true, &ball, now));
    assert!(state.blocks_auto_parry());
    assert!(state.charging());

    ball.slashes_fury_counter = Some(1);
    ball.speed = Some(0.0);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(104)));
    assert_eq!(state.limit(1, now + Duration::from_millis(104)), 1);

}

#[test]
fn moving_visible_counter_does_not_release_after_one_click() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(0);
    assert!(state.observe(true, true, &ball, now));
    ball.slashes_fury_counter = Some(1);
    ball.distance = Some(8.0);
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 16.0, y: 0.0, z: 0.0 });
    ball.player_velocity = ball.observed_ball_velocity;
    ball.closing_speed = Some(-16.0);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(8)));
    assert!(state.charging());

}

#[test]
fn terminal_dispatch_starts_immediately_and_never_exceeds_one_pulse() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(32);
    assert!(state.observe(true, true, &ball, now));
    assert_eq!(state.limit(1, now), 1);
    assert_eq!(state.limit(4, now + slashes_fury_counter_grace), 1);

}

#[test]
fn charge_counter_progress_releases_the_next_click_before_the_tail() {

    let now = Instant::now();
    for counter in [0, 10, 28, 29, 30, 31] {

        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(counter);
        assert!(state.observe(true, true, &ball, now));
        assert_eq!(state.limit(15, now), 1);
        state.prepare_input();
        state.record_input(1, now);
        for delay in [2, 8, 16] {
            assert_eq!(state.limit(15, now + Duration::from_millis(delay)), 0);
        }
        ball.slashes_fury_counter = Some(counter + 1);
        let advanced = now + Duration::from_millis(17);
        state.observe(true, true, &ball, advanced);
        assert_eq!(state.limit(15, advanced), 1);

    }

}

#[test]
fn tail_charge_click_keeps_the_retry_deadline_across_counter_progress() {

    let now = Instant::now();
    for counter in [32, 33, 34] {

        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(counter);
        assert!(state.observe(true, true, &ball, now));
        assert_eq!(state.limit(1, now), 1);
        state.record_input(0, now);
        assert_eq!(state.limit(1, now), 1);
        state.record_input(1, now);
        for delay in [4, 17, 34, 64, 119] {

            let at = now + Duration::from_millis(delay);
            assert!(state.observe(true, true, &ball, at));
            assert_eq!(state.limit(1, at), 0);

        }
        let retry_at = now + slashes_fury_counter_grace;
        assert_eq!(state.limit(1, retry_at), 1);
        state.record_input(1, retry_at);
        assert_eq!(state.limit(1, retry_at + Duration::from_millis(1)), 0);
        if counter < 34 {

            ball.slashes_fury_counter = Some(counter + 1);
            let acknowledged_at = retry_at + Duration::from_millis(4);
            assert!(state.observe(true, true, &ball, acknowledged_at));
            assert_eq!(state.limit(4, acknowledged_at), 0);
            ball.slashes_fury_counter = Some(counter);
            let stale_at = acknowledged_at + Duration::from_millis(4);
            assert!(state.observe(true, true, &ball, stale_at));
            assert_eq!(state.limit(4, stale_at), 0);

        }
        ball.slashes_fury_counter = Some(35);
        assert!(!state.observe(true, true, &ball, retry_at + Duration::from_millis(12)));
        assert_eq!(state.limit(1, retry_at + Duration::from_millis(12)), 0);
        ball.slashes_fury_counter = Some(0);
        assert!(state.observe(true, true, &ball, retry_at + Duration::from_millis(16)));
        assert_eq!(state.limit(1, retry_at + Duration::from_millis(16)), 1);

    }

}

#[test]
fn terminal_handoff_recognizes_a_short_physical_return_without_target_edges() {

    let now = Instant::now();
    for case in 0..4 {

        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.local_player = Some("local".into());
        ball.from = Some("other".into());
        ball.slashes_fury_counter = Some(35);
        ball.distance = Some(2.919267);
        ball.ability_takeover_active = false;
        assert!(!state.observe(true, true, &ball, now));
        assert!(state.blocks_auto_parry());

        ball.distance = Some(7.994594);
        ball.relative_position = Some(crate::shared::math::Vec3 { x: 7.6708374, y: -1.4596901, z: 1.714962 });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 130.51085, y: -26.343542, z: 119.16977 });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        match case {

            1 => ball.snapshot_consistent = false,
            2 => {

                ball.player_velocity = Some(crate::shared::math::Vec3 { x: -130.51085, y: 26.343542, z: -119.16977 });
                ball.observed_ball_velocity = Some(crate::shared::math::Vec3::default());

            }
            3 => ball.distance = Some(2.919267),
            _ => {}

        }
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(175)));
        assert!(state.blocks_auto_parry());

        ball.snapshot_consistent = true;
        ball.distance = Some(12.507957);
        ball.relative_position = Some(crate::shared::math::Vec3 { x: 9.070297, y: -1.783598, z: 8.426001 });
        ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -26.35915, y: 30.69208, z: 8.836474 });
        ball.player_velocity = Some(crate::shared::math::Vec3::default());
        ball.closing_speed = Some(17.65623);
        ball.pass_phase = "armed".into();
        ball.conservative_tti_ms = Some(83.62985);
        assert!(!state.observe(true, true, &ball, now + Duration::from_millis(277)));
        assert_eq!(state.blocks_auto_parry(), case != 0, "case {case}");
        assert_eq!(state.blocks_normal_spam(), case != 0, "case {case}");

    }

}

#[test]
fn terminal_counter_seen_first_blocks_automatic_input() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(35);
    ball.ability_takeover_active = false;
    assert!(!state.observe(true, true, &ball, now));
    assert!(state.blocks_auto_parry());
    assert!(!state.charging());

}

#[test]
fn repeated_charge_counter_ignores_cooldown_and_keeps_scheduled_pulses_bounded() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(0);
    ball.game_fps = Some(120.0);
    ball.game_fps_age_ms = Some(10.0);
    ball.block_cooldown_known = true;
    ball.block_cooldown_active = true;
    assert!(state.observe(true, true, &ball, now));
    assert_eq!(state.limit(4, now), 1);
    for ms in [1, 4, 8] {

        let at = now + Duration::from_millis(ms);
        assert!(state.observe(true, true, &ball, at));
        assert_eq!(state.limit(1, at), 1);

    }
    assert_eq!(state.limit(1, now + Duration::from_millis(9)), 1);
    assert_eq!(state.limit(100, now + Duration::from_secs(1)), 1);
    ball.slashes_fury_counter = Some(1);
    let at = now + Duration::from_millis(101);
    ball.game_fps_age_ms = Some(300.0);
    assert!(state.observe(true, true, &ball, at));
    assert_eq!(state.limit(1, at), 1);
    assert_eq!(state.limit(1, at + Duration::from_millis(16)), 1);
    assert_eq!(state.limit(1, at + Duration::from_millis(17)), 1);

}

#[test]
fn counter_updates_do_not_add_a_drain_delay_before_finishing() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(31);
    assert!(state.observe(true, true, &ball, now));
    for (ms, count) in [(12, 32), (31, 33), (58, 34)] {

        ball.slashes_fury_counter = Some(count);
        let at = now + Duration::from_millis(ms);
        assert!(state.observe(true, true, &ball, at));
        assert_eq!(state.limit(4, at), 1);

    }
    ball.slashes_fury_counter = Some(35);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(91)));
    assert_eq!(state.limit(4, now + Duration::from_millis(200)), 0);
    assert!(state.blocks_auto_parry());

}

#[test]
fn settled_counter_still_allows_one_final_click() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(31);
    assert!(state.observe(true, true, &ball, now));
    ball.slashes_fury_counter = Some(34);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(10)));
    assert_eq!(state.limit(4, now + Duration::from_millis(16)), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(17)), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(33)), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(34)), 1);

}

#[test]
fn refine_fury_return_rejects_sideways_motion_and_player_chase() {

    let mut ball = fury_ball();
    ball.local_player = Some("local".into());
    ball.from = Some("other".into());
    ball.local_target = true;
    ball.pass_phase = "armed".into();
    ball.closing_speed = Some(46.5474);
    ball.conservative_tti_ms = Some(154.64876);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: -6.181732, y: -0.20732689, z: 8.851946 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 6.112587, y: -40.697033, z: -3.7501695 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    assert!(
        !slashes_fury_returned(&ball),
        "vertical motion is not a returned shot"
    );
    ball.relative_position = Some(crate::shared::math::Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3 { x: 40.0, y: 0.0, z: 0.0 });
    assert!(
        !slashes_fury_returned(&ball),
        "chasing an outgoing ball is not a return"
    );
    ball.observed_ball_velocity.as_mut().unwrap().x = -50.0;
    assert!(slashes_fury_returned(&ball));

}

#[test]
fn terminal_retarget_does_not_accept_outgoing_physical_motion() {

    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(35);
    ball.local_player = Some("local".into());
    ball.from = Some("other".into());
    ball.local_target = true;
    ball.pass_phase = "armed".into();
    ball.conservative_tti_ms = Some(63.43925);
    ball.closing_speed = Some(73.90619);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: -6.3936462, y: 0.023490906, z: 7.423973 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -30.515312, y: 0.0, z: 40.28078 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    assert!(!slashes_fury_returned(&ball));
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 30.515312, y: 0.0, z: -40.28078 });
    assert!(slashes_fury_returned(&ball));

}

#[test]
fn charging_has_no_counter_drain_and_terminal_holds_until_a_new_return() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    ball.slashes_fury_counter = Some(31);
    assert!(state.observe(true, true, &ball, now));
    assert_eq!(state.limit(4, now), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(3)), 1);

    ball.slashes_fury_counter = Some(32);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(4)));
    assert_eq!(state.limit(4, now + Duration::from_millis(4)), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(124)), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(125)), 1);

    ball.slashes_fury_counter = Some(33);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(164)));
    assert_eq!(state.limit(4, now + Duration::from_millis(164)), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(284)), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(285)), 1);

    ball.slashes_fury_counter = Some(34);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(324)));
    assert_eq!(state.limit(4, now + Duration::from_millis(324)), 1);
    assert_eq!(state.limit(4, now + Duration::from_millis(444)), 1);

    ball.slashes_fury_counter = Some(35);
    ball.local_player = Some("local".to_string());
    ball.from = Some("local".to_string());
    ball.local_target = false;
    ball.pass_phase = "outbound_proof".to_string();
    ball.distance = Some(30.0);
    ball.closing_speed = Some(-100.0);
    ball.reported_velocity_valid = true;
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 100.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(464)));
    assert!(state.blocks_auto_parry());
    assert_eq!(state.limit(4, now + Duration::from_millis(464)), 0);

    ball.from = Some("other".to_string());
    ball.local_target = true;
    ball.pass_phase = "armed".to_string();
    ball.closing_speed = Some(100.0);
    ball.conservative_tti_ms = Some(100.0);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: ball.distance.unwrap(), y: 0.0, z: 0.0 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -100.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -100.0, y: 0.0, z: 0.0 });
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(472)));
    assert!(state.released_handoff());
    assert!(!state.blocks_auto_parry());

}

#[test]
fn released_fury_return_cannot_fire_either_triggerbot() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(34);
    assert!(engine.slashes_fury.observe(true, true, &ball, now));
    ball.slashes_fury_counter = Some(35);
    assert!(
        !engine
            .slashes_fury
            .observe(true, true, &ball, now + Duration::from_millis(40))
    );
    ball.local_player = Some("local".into());
    ball.from = Some("local".into());
    ball.local_target = false;
    assert!(
        !engine
            .slashes_fury
            .observe(true, true, &ball, now + Duration::from_millis(80))
    );
    assert!(!engine.slashes_fury.released_handoff());
    assert!(engine.slashes_fury.blocks_auto_parry());
    for trigger in [&mut engine.triggerbot, &mut engine.ability_triggerbot] {
        assert!(
            !trigger
                .observe(
                    true,
                    true,
                    ball.ball_id.as_deref(),
                    false,
                    true,
                    true,
                    false,
                    Duration::ZERO,
                    now
                )
                .fire
        );
    }
    // captured return: target changed while the ball was still 272 ms from contact.
    ball.local_target = true;
    ball.from = Some("other".into());
    ball.distance = Some(131.49239);
    ball.conservative_tti_ms = Some(272.2712);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: ball.distance.unwrap(), y: 0.0, z: 0.0 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -100.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.closing_speed = Some(100.0);
    ball.pass_phase = "armed".to_string();
    assert!(
        !engine
            .slashes_fury
            .observe(true, true, &ball, now + Duration::from_millis(432))
    );
    engine.prime_fury_handoff(&ball);
    assert!(!engine.slashes_fury.blocks_auto_parry());
    assert!(!engine.slashes_fury.blocks_normal_spam());
    for trigger in [&mut engine.triggerbot, &mut engine.ability_triggerbot] {

        assert!(
            !trigger
                .observe(
                    true,
                    true,
                    ball.ball_id.as_deref(),
                    true,
                    true,
                    true,
                    false,
                    Duration::ZERO,
                    now
                )
                .fire
        );
        // ending handoff must not replay the consumed target edge later.
        assert!(
            !trigger
                .observe(
                    true,
                    true,
                    ball.ball_id.as_deref(),
                    true,
                    true,
                    true,
                    false,
                    Duration::ZERO,
                    now + Duration::from_secs(4)
                )
                .fire
        );

    }

}

#[test]
fn handoff_timeout_cannot_release_a_slow_outward_ball() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.ability_takeover_active = false;
    ball.slashes_fury_counter = Some(35);
    ball.local_player = Some("local".into());
    ball.from = Some("local".into());
    ball.local_target = false;
    ball.relative_position = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    ball.distance = Some(20.0);
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 50.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    assert!(!state.observe(true, true, &ball, now));
    assert!(state.blocks_auto_parry());

    ball.slashes_fury_counter = None;
    ball.local_target = true;
    ball.from = Some("opponent".into());
    ball.pass_phase = "armed".into();
    ball.closing_speed = Some(420.0);
    ball.conservative_tti_ms = Some(10.0);
    assert!(!state.observe(true, true, &ball, now + Duration::from_secs(4)));
    assert!(state.blocks_auto_parry());
    assert!(state.blocks_normal_spam());

    ball.observed_ball_velocity.as_mut().unwrap().x = -50.0;
    ball.closing_speed = Some(50.0);
    assert!(!state.observe(true, true, &ball, now + Duration::from_secs(5)));
    assert!(state.released_handoff());
    assert!(!state.blocks_auto_parry());
    assert!(!state.blocks_normal_spam());

}

#[test]
fn lingering_35_keeps_handoff_until_a_return_or_a_new_trigger() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(35);
    assert!(!state.observe(true, true, &ball, now));
    assert!(state.blocks_auto_parry());
    assert!(!state.observe(true, true, &ball, now + Duration::from_secs(4)));
    assert!(state.blocks_auto_parry());
    assert!(!state.observe(true, true, &ball, now + Duration::from_secs(5)));
    assert!(state.blocks_auto_parry());
    ball.slashes_fury_counter = Some(0);
    ball.slashes_fury_triggered = true;
    assert!(state.observe(true, true, &ball, now + Duration::from_secs(6)));

}

#[test]
fn restarted_counter_does_not_need_a_second_trigger_edge() {

    let now = Instant::now();
    for counter in [0, 1] {

        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(35);
        ball.slashes_fury_triggered = true;
        assert!(!state.observe(true, true, &ball, now));
        ball.slashes_fury_counter = Some(counter);
        assert!(state.observe(true, true, &ball, now + Duration::from_millis(80)));
        assert!(state.charging());

    }

}

fn catch_ball(ball: &mut BallTelemetryDto) {

    ball.distance = Some(3.191_054);
    ball.speed = Some(0.000_930_749_6);
    ball.closing_speed = Some(0.0);
    ball.ability_takeover_active = false;
    ball.ability_takeover_reason = "repeated_sample".to_string();

}

fn arm_and_catch(state: &mut SlashesFurySpam, ball: &mut BallTelemetryDto, now: Instant) {

    assert!(!state.observe(true, true, ball, now));
    assert!(!state.blocks_auto_parry());
    assert!(state.blocks_normal_spam());
    catch_ball(ball);
    assert!(!state.observe(true, true, ball, now + Duration::from_millis(8)));
    assert!(state.blocks_auto_parry());
    assert!(state.observe(true, true, ball, now + Duration::from_millis(16)));
    assert!(state.charging());

}

#[test]
fn dispatched_inputs_do_not_end_charge_before_release() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    assert_eq!(state.limit(100, now + Duration::from_millis(16)), 1);
    assert!(state.charging());
    assert!(state.observe(true, true, &ball, now + Duration::from_secs(1)));
    assert_eq!(state.limit(100, now + Duration::from_secs(1)), 1);

    ball.local_player = Some("local".to_string());
    ball.from = Some("local".to_string());
    ball.local_target = false;
    ball.slashes_fury_counter = Some(34);
    ball.speed = Some(12.0);
    assert!(!state.observe(true, true, &ball, now + Duration::from_secs(1)));
    assert!(!state.charging());
    assert!(state.blocks_auto_parry());

}

#[test]
fn terminal_counter_repeats_without_a_counter_ack_and_stops_at_35() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    for counter in 32..35 {

        ball.slashes_fury_counter = Some(counter);
        let at = now + Duration::from_millis(u64::from(counter - 32) * 160);
        assert!(state.observe(true, true, &ball, at));
        assert_eq!(state.limit(4, at), 1);
        assert_eq!(state.limit(4, at + Duration::from_millis(119)), 1);
        assert_eq!(state.limit(4, at + slashes_fury_counter_grace), 1);
        assert_eq!(state.limit(4, at + Duration::from_millis(136)), 1);
        assert_eq!(state.limit(4, at + Duration::from_millis(137)), 1);

    }
    ball.slashes_fury_counter = Some(35);
    assert!(!state.observe(true, true, &ball, now + Duration::from_secs(2)));
    assert!(!state.charging());
    assert!(state.blocks_auto_parry());
    assert_eq!(state.limit(4, now + Duration::from_secs(2)), 0);

}

#[test]
fn blocked_terminal_input_does_not_consume_the_last_click() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls { partial_events: Some(0), ..Default::default() }));
    let mut engine = CombatEngine::default();
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    let mut ball = fury_ball();
    ball.slashes_fury_counter = Some(34);
    assert!(engine.slashes_fury.observe(true, true, &ball, now));
    let ready_at = now + slashes_fury_counter_grace;
    let pulses = engine.slashes_fury.limit(4, ready_at);
    assert!(
        engine
            .dispatch_spam(
                CombatOwner::AutoSpam,
                pulses,
                ParryType::Keyboard,
                70,
                true,
                1,
                ready_at,
                Duration::from_millis(500)
            )
            .is_none()
    );
    assert_eq!(engine.slashes_fury.limit(4, ready_at), 1);
    calls.lock().unwrap().partial_events = None;
    assert!(
        engine
            .dispatch_spam(
                CombatOwner::AutoSpam,
                1,
                ParryType::Keyboard,
                70,
                true,
                1,
                ready_at,
                Duration::from_millis(500)
            )
            .is_some()
    );
    assert_eq!(engine.slashes_fury.limit(4, ready_at), 1);
    assert_eq!(calls.lock().unwrap().external2_spam, vec![1, 1]);

}

#[test]
fn exact_ability_edge_waits_for_the_counter_or_physical_catch() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    ball.ability_takeover_active = false;
    ball.slashes_fury_triggered = true;
    assert!(!state.observe(true, true, &ball, now));
    assert!(!state.charging());
    assert!(!state.blocks_auto_parry());
    assert!(state.blocks_normal_spam());
    assert_eq!(state.limit(4, now), 0);

    ball.slashes_fury_triggered = false;
    ball.local_player = Some("local".to_string());
    ball.from = Some("other".to_string());
    ball.local_target = true;
    ball.distance = Some(20.0);
    ball.speed = Some(100.0);
    ball.closing_speed = Some(100.0);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(300)));
    assert!(!state.charging());
    assert!(!state.blocks_auto_parry());

    ball.slashes_fury_counter = Some(10);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(350)));
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(900)));
    assert!(state.charging());

}

#[test]
fn incoming_ball_does_not_look_released_before_the_capture() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    ball.ability_takeover_active = false;
    ball.slashes_fury_triggered = true;
    ball.distance = Some(30.0);
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -100.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.closing_speed = Some(100.0);
    assert!(!state.observe(true, true, &ball, now));
    assert!(!state.blocks_auto_parry());
    assert!(!state.charging());

    ball.slashes_fury_triggered = false;
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(300)));
    assert!(!state.charging());
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(601)));
    assert!(!state.blocks_auto_parry());

}

#[test]
fn local_movement_does_not_end_a_captured_fury_ball() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.distance = Some(10.0);
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3::default());
    ball.player_velocity = Some(crate::shared::math::Vec3 { x: 16.0, y: 0.0, z: 0.0 });
    ball.closing_speed = Some(-16.0);

    assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(state.charging());

}

#[test]
fn exact_ability_edge_never_dispatches_before_counter_or_catch() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    let settings = AppSettings::default();
    let mut ball = fury_ball();

    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    ball.ability_takeover_active = false;
    ball.slashes_fury_triggered = true;
    assert!(!engine.slashes_fury.observe(true, true, &ball, now));
    assert!(!engine.slashes_fury.charging());
    assert!(!engine.slashes_fury.blocks_auto_parry());
    assert!(engine.slashes_fury.blocks_normal_spam());
    assert_eq!(engine.slashes_fury.limit(4, now), 0);

    ball.slashes_fury_triggered = false;
    ball.slashes_fury_counter = Some(0);
    assert!(
        engine
            .slashes_fury
            .observe(true, true, &ball, now + Duration::from_millis(1))
    );
    ball.slashes_fury_active = true;

    engine.dispatch_cps_spam(
        ball,
        &settings,
        FeatureActivity {
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        },
        now + Duration::from_millis(1),
        Duration::from_millis(500),
    );

    assert_eq!(
        calls.lock().unwrap().external2_spam,
        vec![slashes_fury_start_burst]
    );

}

#[test]
fn visible_counter_arms_when_the_ability_edge_was_missed() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    ball.ability_takeover_active = false;
    ball.ability_takeover_reason = "inactive".to_string();
    ball.snapshot_consistent = false;
    ball.slashes_fury_counter = Some(0);

    assert!(state.observe(true, true, &ball, now));
    assert!(state.blocks_auto_parry());
    assert!(state.charging());
    assert_eq!(state.limit(4, now), 1);

}

#[test]
fn visible_counter_dispatches_before_the_catch_snapshot_settles() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    let settings = AppSettings::default();
    let mut ball = fury_ball();

    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    ball.snapshot_consistent = false;
    ball.slashes_fury_counter = Some(0);
    assert!(engine.slashes_fury.observe(true, true, &ball, now));
    ball.slashes_fury_active = true;

    engine.dispatch_cps_spam(
        ball,
        &settings,
        FeatureActivity {
            input_allowed: true,
            external2_mode: true,
            ..Default::default()
        },
        now,
        Duration::from_millis(500),
    );

    assert_eq!(
        calls.lock().unwrap().external2_spam,
        vec![slashes_fury_start_burst]
    );

}

#[test]
fn enabled_fury_spam_keeps_the_counter_probe_live_before_the_catch() {

    let mut settings = AppSettings::default();
    settings.auto_spam.slashes_fury = true;

    let activity = CombatEngine::auto_activity(
        &settings,
        CombatActivity { auto_spam: true, ..Default::default() },
        CombatGuards::default(),
        None,
        true,
    );

    assert!(activity.slashes_fury);
    assert!(activity.input_allowed);

}

#[test]
fn missing_counter_keeps_the_physical_release_fallback() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    assert_eq!(state.limit(4, now + Duration::from_millis(20)), 1);
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(state.charging());

}

#[test]
fn q_without_a_catch_or_an_unrelated_ability_never_starts_fury_spam() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut pending = fury_ball();

    assert!(!state.observe(true, true, &pending, now));
    assert!(!state.charging());
    assert!(!state.blocks_auto_parry());
    assert!(state.blocks_normal_spam());

    assert!(!state.observe(true, true, &pending, now + Duration::from_millis(50)));
    assert!(!state.charging());

    state.reset();
    pending.ability_takeover_name = Some("Infinity".to_string());
    assert!(!state.observe(true, true, &pending, now));
    assert!(!state.blocks_auto_parry());

}

#[test]
fn live_trace_catch_starts_after_two_stationary_samples() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    assert!(!state.observe(true, true, &ball, now));
    catch_ball(&mut ball);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(8)));
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(16)));
    assert!(state.blocks_auto_parry());

}

#[test]
fn confirmed_local_catch_starts_on_the_first_stationary_sample() {

    for (confirmed, local_target) in [(true, true), (false, true), (true, false)] {

        let now = Instant::now();
        let mut state = SlashesFurySpam::default();
        let mut ball = fury_ball();
        ball.ability_cooldown_component = confirmed.then_some(0.0);
        ball.local_target = local_target;
        assert!(!state.observe(true, true, &ball, now));
        catch_ball(&mut ball);
        let caught_at = now + Duration::from_millis(1);
        assert_eq!(
            state.observe(true, true, &ball, caught_at),
            confirmed && local_target
        );
        assert_eq!(state.charging(), confirmed && local_target);
        if confirmed && local_target {
            assert_eq!(state.limit(state.start_burst_pulses(), caught_at), 1);
        }

    }

}

#[test]
fn confirmed_catch_seen_first_does_not_wait_for_an_armed_tick() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    ball.ability_cooldown_component = Some(0.0);
    ball.distance = Some(3.0);
    ball.speed = Some(0.0);
    assert!(state.observe(true, true, &ball, now));
    assert!(state.charging());
    assert_eq!(state.limit(state.start_burst_pulses(), now), 1);

}

#[test]
fn late_charge_receipt_keeps_the_counter_from_submission() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(DeferredCalls::default()));
    let mut engine = CombatEngine {
        input: InputDispatcher::with_sink(Box::new(DeferredInput(calls.clone())), now),
        ..Default::default()
    };
    let settings = AppSettings::default();
    let mut ball = fury_ball();
    ball.slashes_fury_active = true;
    for (delay, counter) in [(0, 0), (4, 1)] {

        let at = now + Duration::from_millis(delay);
        ball.slashes_fury_counter = Some(counter);
        engine.slashes_fury.observe(true, true, &ball, at);
        if delay > 0 {
            calls.lock().unwrap().result = Some((now + Duration::from_millis(3), deferred_receipt(1)));
        }
        engine.dispatch_owner(
            ball.clone(),
            CombatOwner::AutoSpam,
            None,
            false,
            true,
            Duration::from_millis(500),
            &settings,
            FeatureActivity { input_allowed: true, ..Default::default() },
            None,
            at,
        );

    }
    assert_eq!(calls.lock().unwrap().submitted, vec![1, 1]);

}

#[test]
fn visible_charge_progress_releases_one_input_without_repeating_unaccepted_clicks() {

    for external2 in [false, true] {

        let now = Instant::now();
        let calls = Arc::new(Mutex::new(FakeCalls::default()));
        let mut engine = CombatEngine::default();
        engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
        let mut settings = AppSettings::default();
        settings.auto_spam.slashes_fury_rps = 500;
        let mut ball = fury_ball();
        ball.slashes_fury_counter = Some(0);
        ball.slashes_fury_active = true;
        for (delay, counter) in [(0, 0), (2, 0), (8, 0), (16, 1), (24, 0), (100, 1), (136, 1)] {

            let at = now + Duration::from_millis(delay);
            ball.slashes_fury_counter = Some(counter);
            engine.slashes_fury.observe(true, true, &ball, at);
            engine.dispatch_owner(
                ball.clone(),
                CombatOwner::AutoSpam,
                None,
                false,
                external2,
                Duration::from_millis(500),
                &settings,
                FeatureActivity { input_allowed: true, ..Default::default() },
                None,
                at,
            );

        }
        let calls = calls.lock().unwrap();
        let pulses = if external2 { &calls.external2_spam } else { &calls.spam };
        assert_eq!(pulses, &[1, 1, 1]);

    }

}

#[test]
fn slow_charge_updates_never_replay_a_batch_of_missed_inputs() {

    for external2 in [false, true] {
        for counter in [None, Some(0), Some(20)] {

            let now = Instant::now();
            let calls = Arc::new(Mutex::new(FakeCalls::default()));
            let mut engine = CombatEngine::default();
            engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
            let mut settings = AppSettings::default();
            settings.auto_spam.slashes_fury_rps = 500;
            let mut ball = fury_ball();
            arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
            ball.slashes_fury_counter = counter;
            ball.slashes_fury_active = true;
            for delay in [0, 2, 8, 16, 24, 100] {

                let at = now + Duration::from_millis(delay);
                engine.slashes_fury.observe(true, true, &ball, at);
                engine.dispatch_owner(
                    ball.clone(),
                    CombatOwner::AutoSpam,
                    None,
                    false,
                    external2,
                    Duration::from_millis(500),
                    &settings,
                    FeatureActivity { input_allowed: true, ..Default::default() },
                    None,
                    at,
                );

            }
            let calls = calls.lock().unwrap();
            let pulses = if external2 { &calls.external2_spam } else { &calls.spam };
            let expected: &[u32] = if counter.is_some() { &[1] } else { &[1, 1, 1, 1, 1, 1] };
            assert_eq!(pulses, expected, "counter {counter:?}, external2 {external2}");

        }
    }

}

#[test]
fn fury_starts_and_uses_the_next_due_slot_in_both_modes() {

    for external2_mode in [false, true] {
        for delay_ms in [2, 4, 8, 16] {

            let now = Instant::now();
            let calls = Arc::new(Mutex::new(FakeCalls::default()));
            let mut engine = CombatEngine::default();
            engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
            let mut settings = AppSettings::default();
            settings.auto_spam.slashes_fury_rps = 500;
            let mut ball = fury_ball();
            ball.slashes_fury_counter = Some(0);
            assert!(engine.slashes_fury.observe(true, true, &ball, now));
            ball.slashes_fury_active = true;
            for at in [now, now, now + Duration::from_millis(delay_ms)] {

                if at > now {

                    ball.slashes_fury_counter = Some(1);
                    engine.slashes_fury.observe(true, true, &ball, at);

                }
                engine.dispatch_owner(
                    ball.clone(),
                    CombatOwner::AutoSpam,
                    None,
                    false,
                    external2_mode,
                    Duration::from_millis(500),
                    &settings,
                    FeatureActivity { input_allowed: true, ..Default::default() },
                    None,
                    at,
                );

            }
            let calls = calls.lock().unwrap();
            let pulses = if external2_mode {
                &calls.external2_spam
            } else {
                &calls.spam
            };
            assert_eq!(*pulses, vec![1, 1]);

        }
    }

}

#[test]
fn moving_with_the_caught_ball_still_starts_fury_spam() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    assert!(!state.observe(true, true, &ball, now));
    catch_ball(&mut ball);
    ball.speed = Some(16.0);
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 16.0, y: 0.0, z: 0.0 });
    ball.player_velocity = ball.observed_ball_velocity;

    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(8)));
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(16)));
    assert!(state.charging());

}

#[test]
fn moving_after_the_catch_does_not_look_like_a_release() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.speed = Some(16.0);
    ball.observed_ball_velocity = None;
    ball.player_velocity = None;
    ball.dribble_position_velocity = None;
    ball.dribble_local_velocity = None;

    assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(state.charging());

}

#[test]
fn outbound_motion_stops_before_target_replication_changes() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.distance = Some(3.5);
    ball.speed = Some(20.0);
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.closing_speed = Some(-20.0);

    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(!state.charging());
    assert!(state.blocks_auto_parry());
    assert!(state.blocks_normal_spam());
    assert!(!state.released_handoff());
    assert_eq!(state.limit(4, now + Duration::from_millis(24)), 0);

}

#[test]
fn visible_counter_stops_when_ball_leaves_before_target_changes() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.slashes_fury_counter = Some(1);
    ball.distance = Some(3.5);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: 3.5, y: 0.0, z: 0.0 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.closing_speed = Some(-20.0);

    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(!state.charging());
    assert_eq!(state.limit(4, now + Duration::from_millis(24)), 0);

    ball.slashes_fury_triggered = true;
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(28)));
    assert!(!state.charging());
    assert_eq!(state.limit(4, now + Duration::from_millis(28)), 0);

}

#[test]
fn moving_with_caught_ball_keeps_visible_counter_charging() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.slashes_fury_counter = Some(1);
    ball.distance = Some(3.5);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: 3.5, y: 0.0, z: 0.0 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 20.0, y: 0.0, z: 0.0 });
    ball.player_velocity = ball.observed_ball_velocity;
    ball.closing_speed = Some(0.0);

    assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(state.charging());

}

#[test]
fn outward_motion_during_charge_does_not_stop_at_29() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.slashes_fury_counter = Some(29);
    ball.distance = Some(4.8);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: 4.8, y: 0.0, z: 0.0 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 11.1, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3 { x: -12.1, y: 0.0, z: 0.0 });
    ball.closing_speed = Some(0.0);

    assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(state.charging());

}

#[test]
fn local_departure_stops_before_the_first_released_ball_batch() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.local_player = Some("local".to_string());
    ball.from = Some("local".to_string());
    ball.local_target = false;
    ball.distance = Some(3.1);
    ball.speed = Some(420.0);
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 420.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.closing_speed = Some(0.0);
    ball.slashes_fury_counter = None;

    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(!state.charging());
    assert!(state.blocks_auto_parry());
    assert!(!state.released_handoff());
    assert_eq!(state.limit(4, now + Duration::from_millis(24)), 0);

}

#[test]
fn stable_physical_catch_recovers_when_the_local_q_edge_is_missed() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    catch_ball(&mut ball);
    ball.ability_takeover_active = false;
    ball.ability_takeover_reason = "motion_observed".to_string();

    assert!(!state.observe(true, true, &ball, now));
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(8)));
    assert!(!state.blocks_auto_parry());
    assert!(state.observe(true, true, &ball, now + Duration::from_millis(16)));
    assert!(state.charging());
    assert!(state.blocks_auto_parry());

}

#[test]
fn brief_contact_without_a_local_q_edge_does_not_start() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    catch_ball(&mut ball);
    assert!(!state.observe(true, true, &ball, now));
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(8)));
    ball.speed = Some(20.0);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(16)));
    assert!(!state.charging());
    assert!(!state.blocks_auto_parry());

}

#[test]
fn disabling_fury_clears_an_active_transaction() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    assert!(!state.observe(false, true, &ball, now + Duration::from_millis(20)));
    assert!(!state.charging());
    assert!(!state.blocks_normal_spam());

}

#[test]
fn catch_survives_takeover_expiry_and_stops_on_launch() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.local_target = false;
    ball.local_player = Some("local".to_string());

    assert!(state.observe(true, true, &ball, now + Duration::from_millis(24)));
    ball.from = ball.local_player.clone().or_else(|| Some("local".to_string()));
    ball.slashes_fury_counter = Some(34);
    ball.speed = Some(12.68);

    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
    assert!(state.blocks_auto_parry());
    assert!(state.blocks_normal_spam());
    assert_eq!(state.limit(100, now + Duration::from_millis(32)), 0);

}

#[test]
fn refine_early_fury_release_waits_for_the_physical_return() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();
    arm_and_catch(&mut state, &mut ball, now);
    ball.local_player = Some("local".into());
    ball.from = Some("local".into());
    ball.local_target = false;
    ball.slashes_fury_counter = Some(34);
    ball.distance = Some(10.0);
    ball.speed = Some(50.0);
    ball.closing_speed = Some(-50.0);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 50.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
    assert!(state.blocks_auto_parry());
    assert!(state.blocks_normal_spam());
    ball.local_target = true;
    ball.from = Some("opponent".into());
    ball.pass_phase = "armed".into();
    ball.closing_speed = Some(420.0);
    ball.conservative_tti_ms = Some(10.0);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(40)));
    assert!(state.blocks_auto_parry());
    ball.observed_ball_velocity.as_mut().unwrap().x = -50.0;
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(50)));
    assert!(state.released_handoff());
    assert!(!state.blocks_auto_parry());

}

#[test]
fn released_handoff_returns_ownership_to_normal_combat() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.local_player = Some("local".to_string());
    ball.from = Some("local".to_string());
    ball.local_target = false;
    ball.speed = Some(180.0);
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: 180.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.closing_speed = Some(-175.0);
    ball.approach_dot = Some(-0.97);
    ball.pass_phase = "outbound_proof".to_string();

    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(state.blocks_auto_parry());
    assert!(state.blocks_normal_spam());
    assert!(!state.released_handoff());

    ball.distance = Some(210.0);
    ball.local_target = true;
    ball.from = Some("other".to_string());
    ball.closing_speed = Some(170.0);
    ball.conservative_tti_ms = Some(260.0);
    ball.pass_phase = "armed".to_string();
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
    assert!(state.blocks_auto_parry());
    ball.relative_position = Some(crate::shared::math::Vec3 { x: 210.0, y: 0.0, z: 0.0 });
    ball.observed_ball_velocity.as_mut().unwrap().x = -170.0;
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(36)));
    assert!(!state.blocks_auto_parry());
    assert!(!state.blocks_normal_spam());
    assert!(state.released_handoff());
    assert_eq!(
        state.spam_player_distance(Some(18.0), Some(2.0)),
        Some(18.0)
    );
    assert_eq!(state.spam_player_distance(None, Some(2.0)), Some(f32::MAX));

    ball.distance = Some(198.0);
    ball.conservative_tti_ms = Some(186.0);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(40)));
    assert!(!state.blocks_auto_parry());

    ball.distance = Some(62.0);
    ball.conservative_tti_ms = Some(82.0);
    ball.block_cooldown_known = true;
    ball.block_cooldown_active = true;
    ball.cooldown_rescue_available = false;
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(48)));
    assert!(!state.blocks_auto_parry());

    ball.distance = Some(52.0);
    ball.conservative_tti_ms = Some(83.0);
    ball.block_cooldown_active = false;
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(56)));
    assert!(!state.blocks_auto_parry());
    assert!(!state.blocks_normal_spam());

}

#[test]
fn terminal_counter_does_not_treat_the_caught_ball_as_returned() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut ball = fury_ball();

    arm_and_catch(&mut state, &mut ball, now);
    ball.slashes_fury_counter = Some(35);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(24)));
    assert!(state.blocks_auto_parry());

    ball.local_player = Some("local".to_string());
    ball.from = Some("other".to_string());
    ball.local_target = true;
    ball.closing_speed = Some(80.0);
    ball.conservative_tti_ms = Some(48.0);
    ball.approach_dot = Some(0.8);
    ball.pass_phase = "committed".to_string();

    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(32)));
    assert!(state.blocks_auto_parry());

    ball.from = Some("local".to_string());
    ball.local_target = false;
    ball.distance = Some(80.0);
    ball.speed = Some(500.0);
    ball.closing_speed = Some(-400.0);
    ball.conservative_tti_ms = None;
    ball.pass_phase = "outbound_proof".to_string();
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(40)));
    assert!(state.blocks_auto_parry());
    assert!(!state.released_handoff());

    ball.from = Some("other".to_string());
    ball.local_target = true;
    ball.distance = Some(160.0);
    ball.closing_speed = Some(450.0);
    ball.conservative_tti_ms = Some(190.0);
    ball.relative_position = Some(crate::shared::math::Vec3 { x: ball.distance.unwrap(), y: 0.0, z: 0.0 });
    ball.observed_ball_velocity = Some(crate::shared::math::Vec3 { x: -100.0, y: 0.0, z: 0.0 });
    ball.player_velocity = Some(crate::shared::math::Vec3::default());
    ball.pass_phase = "armed".to_string();
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(48)));
    assert!(!state.blocks_auto_parry());

    ball.distance = Some(55.0);
    ball.conservative_tti_ms = Some(75.0);
    assert!(!state.observe(true, true, &ball, now + Duration::from_millis(56)));
    assert!(!state.blocks_auto_parry());
    assert!(!state.blocks_normal_spam());

}

#[test]
fn death_focus_loss_and_ball_change_clear_the_transaction() {

    let now = Instant::now();
    let mut state = SlashesFurySpam::default();
    let mut changed = fury_ball();

    assert!(!state.observe(true, true, &changed, now));
    changed.ball_id = Some("next-ball".to_string());
    assert!(!state.observe(true, true, &changed, now + Duration::from_millis(1)));
    assert!(!state.blocks_normal_spam());

    let mut state = SlashesFurySpam::default();
    let mut dead = fury_ball();
    assert!(!state.observe(true, true, &dead, now));
    dead.local_alive = false;
    assert!(!state.observe(true, true, &dead, now + Duration::from_millis(1)));
    assert!(!state.blocks_normal_spam());

    let mut state = SlashesFurySpam::default();
    assert!(!state.observe(true, true, &fury_ball(), now));
    assert!(!state.observe(true, false, &fury_ball(), now + Duration::from_millis(1)));
    assert!(!state.blocks_normal_spam());

}

#[test]
fn external2_starts_the_frame_batch_without_using_receipts_as_the_game_counter() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    let mut settings = AppSettings::default();
    let mut ball = fury_ball();

    ball.local_target = false;

    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    settings.auto_spam.rps = 50;
    settings.auto_spam.slashes_fury_rps = 500;
    engine.auto_spam.rate = settings.auto_spam.rps;
    engine.auto_spam.last_tick = Some(now);
    engine.auto_spam.debt_nanos = 750_000_000;
    arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
    ball.slashes_fury_active = true;

    for tick in 0..20 {
        engine.dispatch_cps_spam(
            ball.clone(),
            &settings,
            FeatureActivity {
                input_allowed: true,
                external2_mode: true,
                ..Default::default()
            },
            now + Duration::from_millis(tick * 16),
            Duration::from_millis(500),
        );
    }

    let calls = calls.lock().unwrap();
    assert_eq!(
        calls.external2_spam.first(),
        Some(&slashes_fury_start_burst)
    );
    assert_eq!(calls.external2_spam.len(), 20);
    assert!(calls.external2_spam_holds.iter().all(|hold| *hold == 0));
    assert!(
        calls
            .external2_spam
            .iter()
            .skip(1)
            .all(|pulses| *pulses == 1)
    );
    assert!(
        calls
            .external2_spam_alternating
            .iter()
            .all(|alternate| !alternate)
    );
    assert!(engine.slashes_fury.charging());

}

#[test]
fn fury_drops_input_backlog_and_keeps_each_batch_bounded() {

    for parry_type in [ParryType::Keyboard, ParryType::Mouse] {
        for rate in [10, 100, 500] {

            let now = Instant::now();
            let calls = Arc::new(Mutex::new(FakeCalls::default()));
            let mut engine = CombatEngine::default();
            engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
            let mut settings = AppSettings::default();
            settings.auto_spam.parry_type = parry_type;
            settings.auto_spam.slashes_fury_rps = rate;
            let mut ball = fury_ball();
            arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
            ball.slashes_fury_active = true;
            for elapsed in [0, 2, 16, 18, 20] {
                engine.dispatch_cps_spam(
                    ball.clone(),
                    &settings,
                    FeatureActivity {
                        input_allowed: true,
                        external2_mode: true,
                        ..Default::default()
                    },
                    now + Duration::from_millis(elapsed),
                    Duration::from_millis(500),
                );
            }
            let calls = calls.lock().unwrap();
            assert!(
                calls
                    .external2_spam
                    .iter()
                    .all(|pulses| *pulses == 1),
                "{:?}",
                calls.external2_spam
            );
            assert!(
                calls
                    .external2_spam_alternating
                    .iter()
                    .all(|alternate| !alternate)
            );
            assert!(
                calls
                    .external2_spam_types
                    .iter()
                    .all(|kind| *kind == ParryType::Keyboard)
            );
            assert_eq!(
                calls.external2_spam.len(),
                match rate {
                    10 => 1,
                    100 => 3,
                    _ => 5,
                }
            );

        }
    }

}

#[test]
fn normal_mode_also_starts_with_the_frame_batch() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls::default()));
    let mut engine = CombatEngine::default();
    let mut settings = AppSettings::default();
    let mut ball = fury_ball();

    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    settings.auto_spam.slashes_fury_rps = 500;
    arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
    ball.slashes_fury_active = true;

    engine.dispatch_owner(
        ball,
        CombatOwner::AutoSpam,
        None,
        false,
        false,
        Duration::from_millis(500),
        &settings,
        FeatureActivity::default(),
        None,
        now + Duration::from_millis(24),
    );

    assert_eq!(calls.lock().unwrap().spam, vec![slashes_fury_start_burst]);

}

#[test]
fn failed_start_batch_stays_pending_until_a_batch_is_submitted() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls { fail: true, ..Default::default() }));
    let mut engine = CombatEngine::default();
    let mut settings = AppSettings::default();
    let mut ball = fury_ball();

    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    settings.auto_spam.slashes_fury_rps = 500;
    arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
    ball.slashes_fury_active = true;

    engine.dispatch_owner(
        ball.clone(),
        CombatOwner::AutoSpam,
        None,
        false,
        false,
        Duration::from_millis(500),
        &settings,
        FeatureActivity::default(),
        None,
        now + Duration::from_millis(24),
    );
    assert_eq!(
        engine.slashes_fury.start_burst_pulses(),
        slashes_fury_start_burst
    );

    calls.lock().unwrap().fail = false;
    engine.input.begin_tick(now + Duration::from_millis(124));
    engine.dispatch_owner(
        ball,
        CombatOwner::AutoSpam,
        None,
        false,
        false,
        Duration::from_millis(500),
        &settings,
        FeatureActivity::default(),
        None,
        now + Duration::from_millis(124),
    );

    assert_eq!(engine.slashes_fury.start_burst_pulses(), 0);
    assert_eq!(
        calls.lock().unwrap().spam,
        vec![slashes_fury_start_burst, slashes_fury_start_burst]
    );

}

#[test]
fn partial_start_press_does_not_consume_a_complete_pair() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls { partial_events: Some(1), ..Default::default() }));
    let mut engine = CombatEngine::default();
    let mut settings = AppSettings::default();
    let mut ball = fury_ball();

    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    settings.auto_spam.slashes_fury_rps = 500;
    arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
    ball.slashes_fury_active = true;

    engine.dispatch_owner(
        ball.clone(),
        CombatOwner::AutoSpam,
        None,
        false,
        false,
        Duration::from_millis(500),
        &settings,
        FeatureActivity::default(),
        None,
        now + Duration::from_millis(24),
    );
    assert_eq!(engine.slashes_fury.start_burst_pulses(), slashes_fury_start_burst);

    calls.lock().unwrap().partial_events = None;
    engine.input.begin_tick(now + Duration::from_millis(124));
    engine.dispatch_owner(
        ball,
        CombatOwner::AutoSpam,
        None,
        false,
        false,
        Duration::from_millis(500),
        &settings,
        FeatureActivity::default(),
        None,
        now + Duration::from_millis(124),
    );

    assert_eq!(engine.slashes_fury.start_burst_pulses(), 0);
    assert_eq!(calls.lock().unwrap().spam, vec![slashes_fury_start_burst, slashes_fury_start_burst]);

}

#[test]
fn partial_frame_batches_keep_running_without_a_game_counter() {

    let now = Instant::now();
    let calls = Arc::new(Mutex::new(FakeCalls { partial_events: Some(1), ..Default::default() }));
    let mut engine = CombatEngine::default();
    let mut settings = AppSettings::default();
    let mut ball = fury_ball();

    ball.local_target = false;
    engine.input = InputDispatcher::with_sink(Box::new(FakeInput { calls: calls.clone() }), now);
    settings.auto_spam.slashes_fury_rps = 500;
    arm_and_catch(&mut engine.slashes_fury, &mut ball, now);
    ball.slashes_fury_active = true;

    for tick in 0..30 {
        engine.dispatch_cps_spam(
            ball.clone(),
            &settings,
            FeatureActivity {
                input_allowed: true,
                external2_mode: true,
                ..Default::default()
            },
            now + Duration::from_millis(tick * 20),
            Duration::from_millis(500),
        );
    }

    let (requested, completed) = {

        let calls = calls.lock().unwrap();
        let requested = calls.external2_spam.iter().sum::<u32>();
        let completed = calls
            .external2_spam
            .iter()
            .map(|pulses| calls.partial_events.unwrap_or(pulses * 2).min(pulses * 2) / 2)
            .sum::<u32>();
        (requested, completed)

    };
    assert_eq!(requested, 30 * slashes_fury_start_burst);
    assert_eq!(completed, 0);
    assert!(engine.slashes_fury.charging());

}
