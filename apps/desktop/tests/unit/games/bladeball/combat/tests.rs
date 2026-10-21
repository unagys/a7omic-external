use std::sync::{Arc, Mutex};

use super::*;

#[path = "tests/continuous.rs"]
mod continuous;
#[path = "tests/two_ball_replay.rs"]
mod two_ball_replay;

#[test]
fn engine_construction_has_one_input_owner() {

    use crate::services::input::WindowsInput;

    let started = unix_ms();
    let before = WindowsInput::construction_count();
    let default = CombatEngine::default();
    assert_eq!(WindowsInput::construction_count(), before + 1);
    assert!((started..=unix_ms()).contains(&default.state.updated_at_ms));

    let before = WindowsInput::construction_count();
    let engine = CombatEngine::with_auth(AuthService::new(AuthControl::default()));
    assert_eq!(WindowsInput::construction_count(), before + 1);
    let mut expected = default.state.clone();
    assert!((started..=unix_ms()).contains(&engine.state.updated_at_ms));
    expected.updated_at_ms = engine.state.updated_at_ms;
    assert_eq!(engine.state, expected);

    let now = Instant::now();
    let input = Box::new(FakeInput { calls: Arc::default() });
    let auto_parry = AutoParryEngine { ball_generation: 17, ..Default::default() };
    let before = WindowsInput::construction_count();
    let engine = CombatEngine::with_input(input, auto_parry, now);
    assert_eq!(WindowsInput::construction_count(), before);
    assert_eq!(engine.input.now, now);
    assert_eq!(engine.auto_parry.ball_generation, 17);
    assert!((started..=unix_ms()).contains(&engine.state.updated_at_ms));
    expected.updated_at_ms = engine.state.updated_at_ms;
    assert_eq!(engine.state, expected);

}

#[test]
fn profile_reset_keeps_spam_frame_reader() {

    use std::sync::atomic::{AtomicU32, Ordering};

    let mut engine = CombatEngine::default();
    let counter = Arc::new(AtomicU32::new(10));
    let current = counter.clone();
    engine
        .input
        .service
        .set_spam_frame(Arc::new(move || Some((0x10000, current.load(Ordering::Acquire)))));

    for value in [11, 12] {

        let before = crate::services::input::WindowsInput::construction_count();
        engine.reset_profile();
        assert_eq!(crate::services::input::WindowsInput::construction_count(), before + 1);
        counter.store(value, Ordering::Release);
        let reader = engine.input.service.spam_frame().expect("profile reset discarded the session frame reader");
        assert_eq!(reader(), Some((0x10000, value)));

    }

}

#[test]
fn spam_slot_math_preserves_existing_cps_deadlines() {

    let start = Instant::now();
    for rate in [1, 10, 100, 333, 500] {
        for debt in [0, 1, 250_000_000, 999_999_999] {
            for elapsed in [0, 1, 1_000, 2_000_000, 30_000_000] {

                let now = start + Duration::from_nanos(elapsed);
                let accumulator = PulseAccumulator { rate, last_tick: Some(start), debt_nanos: debt, dropped: 0 };
                let accrued = debt + u128::from(elapsed) * u128::from(rate);
                let expected =
                    1_000_000_000u128.saturating_sub(accrued).div_ceil(u128::from(rate)) as f32 / 1_000_000.0;
                let actual =
                    accumulator.next_input(rate, now).unwrap().saturating_duration_since(now).as_secs_f32() * 1_000.0;
                assert!((actual - expected).abs() < 0.000_1, "rate {rate}, debt {debt}, elapsed {elapsed}");

            }
        }
    }

}

#[test]
fn spam_deadline_follows_fractional_debt_and_current_owner() {

    let now = Instant::now();
    let mut engine = CombatEngine::default();
    let mut settings = AppSettings::default();
    settings.auto_spam.rps = 500;
    let auto = CombatActivity { auto_spam: true, ..Default::default() };
    engine.state.owner = CombatOwner::AutoSpam;
    engine.auto_spam.rate = 500;
    engine.auto_spam.last_tick = Some(now);
    engine.auto_spam.debt_nanos = 250_000_000;
    assert_eq!(engine.next_spam_input(&settings, auto, now), Some(now + Duration::from_micros(1_500)));
    assert_eq!(engine.next_spam_input(&settings, auto, now + Duration::from_millis(3)), Some(now + Duration::from_micros(1_500)));
    assert_eq!(engine.next_spam_input(&settings, CombatActivity::default(), now), None);
    engine.state.owner = CombatOwner::None;
    assert_eq!(engine.next_spam_input(&settings, auto, now), None);

    let manual = CombatActivity { manual_spam: true, ..Default::default() };
    engine.state.owner = CombatOwner::ManualSpam;
    assert_eq!(engine.manual_spam.tick(true, 500, now), 1);
    assert_eq!(engine.next_spam_input(&settings, manual, now), Some(now + Duration::from_millis(2)));
    engine.manual_spam.pause();
    assert_eq!(engine.next_spam_input(&settings, manual, now), None);

}

#[test]
fn external2_auto_parry_receives_opponent_distance() {

    let settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    let activity = CombatEngine::auto_activity(
        &settings,
        CombatActivity { auto_parry: true, humanizer: true, ..Default::default() },
        CombatGuards::default(),
        Some(12.0),
        true,
    );

    assert_eq!(activity.closest_player_distance, Some(12.0));

}

#[test]
fn curve_activity_is_available_in_both_combat_modes() {

    for mode in [CombatLogicMode::Modern, CombatLogicMode::External2] {

        let settings = AppSettings { combat_logic_mode: mode, ..Default::default() };
        let activity = CombatEngine::auto_activity(
            &settings,
            CombatActivity { auto_parry: true, auto_curve: true, ..Default::default() },
            CombatGuards::default(),
            None,
            true,
        );
        assert!(activity.auto_curve, "mode={mode:?}");

    }

}

#[derive(Default)]
pub(super) struct FakeCalls {
    pub(super) single: u32,
    pub(super) external2_single: u32,
    pub(super) spam: Vec<u32>,
    pub(super) external2_spam: Vec<u32>,
    pub(super) external2_spam_keys: Vec<u16>,
    pub(super) external2_spam_types: Vec<ParryType>,
    pub(super) external2_spam_alternating: Vec<bool>,
    pub(super) external2_spam_holds: Vec<u32>,
    pub(super) releases: u32,
    pub(super) fail: bool,
    pub(super) single_sent: Option<u32>,
    pub(super) partial_events: Option<u32>,
    pub(super) pending_error: Option<String>,
    pub(super) camera_error: bool,
    pub(super) camera_moves: u32,
}

pub(super) struct FakeInput {
    pub(super) calls: Arc<Mutex<FakeCalls>>,
}

pub(super) fn observe_trigger(
    latch: &mut TriggerLatch,
    active: bool,
    gate_open: bool,
    ball_id: Option<&str>,
    local_target: bool,
    consistent: bool,
) -> TriggerResult {

    latch.observe(active, gate_open, ball_id, local_target, consistent, true, false, Duration::ZERO, Instant::now())

}

impl InputSink for FakeInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {

        let curved = matches!(request, InputRequest::CurvedParry { .. });
        let mut calls = self.calls.lock().unwrap();
        match request {

            InputRequest::MoveMouse { .. } => {

                calls.camera_moves += 1;
                if calls.camera_error {
                    Err("camera unavailable".to_string())
                } else {
                    Ok(InputDispatchReceipt::MouseMoved)
                }

            }
            InputRequest::MouseButton { pressed } => Ok(InputDispatchReceipt::MouseButton(pressed)),
            InputRequest::TimedClick { release_ms } => {
                Ok(InputDispatchReceipt::TimedClick(TimedClickReceipt { sequence: 1, down_sent: true, release_ms }))
            }
            InputRequest::Parry { mode: InputMode::Normal, .. }
            | InputRequest::CurvedParry { mode: InputMode::Normal, .. } => {

                calls.single += 1;
                if calls.fail {
                    return Err("SendInput transferred 0/1 parry events".to_string());
                }
                let receipt = InputReceipt {
                    sequence: u64::from(calls.single),
                    requested: if curved { 2 } else { 1 },
                    sent: calls.single_sent.unwrap_or(if curved { 2 } else { 1 }).min(if curved { 2 } else { 1 }),
                    started_at_ms: 0,
                    completed_at_ms: 0,
                    completed_at: None,
                    dispatch_ms: 0.0,
                    permit_us: 0,
                    ownership_us: 0,
                    send_us: 0,
                    partial: false,
                };
                Ok(if curved {

                    calls.camera_moves += 1;
                    InputDispatchReceipt::CurvedParry { receipt, camera_moved: !calls.camera_error }

                } else {
                    InputDispatchReceipt::Parry(receipt)
                })

            }
            InputRequest::Parry { mode: InputMode::External2, .. }
            | InputRequest::CurvedParry { mode: InputMode::External2, .. } => {

                calls.external2_single += 1;
                let sent = calls.single_sent.unwrap_or(2).min(2);
                let receipt = InputReceipt {
                    sequence: u64::from(calls.external2_single),
                    requested: 2,
                    sent,
                    started_at_ms: 0,
                    completed_at_ms: 0,
                    completed_at: None,
                    dispatch_ms: 0.0,
                    permit_us: 0,
                    ownership_us: 0,
                    send_us: 0,
                    partial: sent == 1,
                };
                Ok(if curved {

                    calls.camera_moves += 1;
                    InputDispatchReceipt::CurvedParry { receipt, camera_moved: !calls.camera_error }

                } else {
                    InputDispatchReceipt::Parry(receipt)
                })

            }
            InputRequest::Spam { mode: InputMode::Normal, pulses, .. } => {

                calls.spam.push(pulses);
                if calls.fail {
                    return Err("SendInput transferred 0/16 spam events".to_string());
                }
                let requested_events = pulses * 2;
                let sent_events = calls.partial_events.unwrap_or(requested_events);
                Ok(InputDispatchReceipt::Spam(SpamReceipt {
                    sequence: calls.spam.len() as u64,
                    requested_pulses: pulses,
                    completed_pulses: sent_events / 2,
                    requested_events,
                    sent_events,
                    dispatch_ms: 0.0,
                    emergency_release: !sent_events.is_multiple_of(2),
                }))

            }
            InputRequest::Spam {
                mode: InputMode::External2,
                pulses,
                key,
                parry_type,
                alternate_devices,
                press,
                ..
            } => {

                calls.external2_spam.push(pulses);
                calls.external2_spam_keys.push(key);
                calls.external2_spam_types.push(parry_type);
                calls.external2_spam_alternating.push(alternate_devices);
                calls.external2_spam_holds.push(match press {

                    InputPress::NoHold => 0,
                    InputPress::Hold(duration) => duration.as_micros() as u32,

                });
                let requested_events = pulses * 2;
                let sent_events = calls.partial_events.unwrap_or(requested_events).min(requested_events);
                Ok(InputDispatchReceipt::Spam(SpamReceipt {
                    sequence: calls.external2_spam.len() as u64,
                    requested_pulses: pulses,
                    completed_pulses: sent_events / 2,
                    requested_events,
                    sent_events,
                    dispatch_ms: 0.0,
                    emergency_release: !sent_events.is_multiple_of(2),
                }))

            }

        }

    }

    fn release(&mut self, _parry_type: ParryType, _key: u16) {

        self.calls.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).releases += 1;

    }

    fn take_error(&mut self) -> Option<String> {

        self.calls.lock().unwrap().pending_error.take()

    }
}

#[path = "tests/clash_turn.rs"]
mod clash_turn;
#[path = "tests/preparry.rs"]
mod preparry;
#[path = "tests/input.rs"]
mod input;
#[path = "tests/owner.rs"]
mod owner;
#[path = "tests/spam.rs"]
mod spam;
#[path = "tests/trigger.rs"]
mod trigger;
#[path = "tests/pending_single.rs"]
mod pending_single;
