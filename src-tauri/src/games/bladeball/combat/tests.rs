use std::sync::{Arc, Mutex};

use super::*;

#[test]
fn external2_auto_parry_receives_opponent_distance() {
    let settings = AppSettings {
        combat_logic_mode: CombatLogicMode::External2,
        ..Default::default()
    };
    let activity = CombatEngine::auto_activity(
        &settings,
        CombatActivity {
            auto_parry: true,
            humanizer: true,
            ..Default::default()
        },
        CombatGuards::default(),
        Some(12.0),
        true,
    );

    assert_eq!(activity.closest_player_distance, Some(12.0));
}

#[derive(Default)]
pub(super) struct FakeCalls {
    pub(super) single: u32,
    pub(super) external2_single: u32,
    pub(super) spam: Vec<u32>,
    pub(super) external2_spam: Vec<u32>,
    pub(super) external2_spam_types: Vec<ParryType>,
    pub(super) external2_spam_alternating: Vec<bool>,
    pub(super) external2_spam_holds: Vec<u32>,
    pub(super) releases: u32,
    pub(super) fail: bool,
    pub(super) single_sent: Option<u32>,
    pub(super) partial_events: Option<u32>,
    pub(super) pending_error: Option<String>,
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
    latch.observe(
        active,
        gate_open,
        ball_id,
        local_target,
        consistent,
        true,
        false,
        Duration::ZERO,
        Instant::now(),
    )
}

impl InputSink for FakeInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {
        let mut calls = self.calls.lock().unwrap();
        match request {
            InputRequest::MoveMouse { .. } => Ok(InputDispatchReceipt::MouseMoved),
            InputRequest::MouseButton { pressed } => Ok(InputDispatchReceipt::MouseButton(pressed)),
            InputRequest::TimedClick { release_ms } => {
                Ok(InputDispatchReceipt::TimedClick(TimedClickReceipt {
                    sequence: 1,
                    down_sent: true,
                    release_ms,
                }))
            }
            InputRequest::Parry {
                mode: InputMode::Normal,
                ..
            } => {
                calls.single += 1;
                if calls.fail {
                    return Err("SendInput transferred 0/1 parry events".to_string());
                }
                Ok(InputDispatchReceipt::Parry(InputReceipt {
                    sequence: u64::from(calls.single),
                    requested: 1,
                    sent: calls.single_sent.unwrap_or(1).min(1),
                    started_at_ms: 0,
                    completed_at_ms: 0,
                    completed_at: None,
                    dispatch_ms: 0.0,
                    permit_us: 0,
                    ownership_us: 0,
                    send_us: 0,
                    partial: false,
                }))
            }
            InputRequest::Parry {
                mode: InputMode::External2,
                ..
            } => {
                calls.external2_single += 1;
                Ok(InputDispatchReceipt::Parry(InputReceipt {
                    sequence: u64::from(calls.external2_single),
                    requested: 2,
                    sent: calls.single_sent.unwrap_or(2).min(2),
                    started_at_ms: 0,
                    completed_at_ms: 0,
                    completed_at: None,
                    dispatch_ms: 0.0,
                    permit_us: 0,
                    ownership_us: 0,
                    send_us: 0,
                    partial: false,
                }))
            }
            InputRequest::Spam {
                mode: InputMode::Normal,
                pulses,
                ..
            } => {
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
                parry_type,
                alternate_devices,
                press,
                ..
            } => {
                calls.external2_spam.push(pulses);
                calls.external2_spam_types.push(parry_type);
                calls.external2_spam_alternating.push(alternate_devices);
                calls.external2_spam_holds.push(match press {
                    InputPress::NoHold => 0,
                    InputPress::Hold(duration) => duration.as_micros() as u32,
                });
                let requested_events = pulses * 2;
                let sent_events = calls
                    .partial_events
                    .unwrap_or(requested_events)
                    .min(requested_events);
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
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .releases += 1;
    }

    fn take_error(&mut self) -> Option<String> {
        self.calls.lock().unwrap().pending_error.take()
    }
}

mod __clash_turn;
mod __preparry;
mod input;
mod owner;
mod spam;
mod trigger;
