use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use super::*;
use crate::process::ProcessError;
use crate::services::input::{TimedClickReceipt, WindowsInput};

#[path = "inward_handoff.rs"]
mod inward_handoff;
#[path = "near_loss.rs"]
mod near_loss;
#[path = "multi_ball.rs"]
mod multi_ball;

#[derive(Default)]
pub(crate) struct FakeProcess {
    pub(super) bytes: Mutex<HashMap<usize, u8>>,
}

impl FakeProcess {
    pub(crate) fn set<T: Pod>(&self, address: usize, value: T) {

        for (index, byte) in bytes_of(&value).iter().enumerate() {
            self.bytes.lock().unwrap().insert(address + index, *byte);
        }

    }
}

impl ProcessIo for FakeProcess {
    fn read_bytes(&self, address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        let bytes = self.bytes.lock().unwrap();
        for (index, output) in buffer.iter_mut().enumerate() {
            *output = *bytes.get(&(address + index)).unwrap_or(&0);
        }
        Ok(())

    }
}

#[derive(Default)]
pub(super) struct FakeInput {
    pub(super) parries: u32,
    pub(super) external2_parries: u32,
    pub(super) last_type: Option<ParryType>,
    pub(super) last_key: Option<u16>,
    pub(super) last_press: Option<InputPress>,
    pub(super) sent: Option<u32>,
    pub(super) completed_at: Option<Instant>,
}

impl InputSink for FakeInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {

        let curved = matches!(request, InputRequest::CurvedParry { .. });
        let press = match request {

            InputRequest::Parry { press, .. } => Some(press),
            _ => None,

        };
        match request {

            InputRequest::MoveMouse { .. } => Ok(InputDispatchReceipt::MouseMoved),
            InputRequest::MouseButton { pressed } => Ok(InputDispatchReceipt::MouseButton(pressed)),
            InputRequest::TimedClick { release_ms } => {
                Ok(InputDispatchReceipt::TimedClick(TimedClickReceipt { sequence: 1, down_sent: true, release_ms }))
            }
            InputRequest::Parry { mode, parry_type, key, .. }
            | InputRequest::CurvedParry { mode, parry_type, key, .. } => {

                self.parries += 1;
                if mode == InputMode::External2 {
                    self.external2_parries += 1;
                }
                self.last_type = Some(parry_type);
                self.last_key = Some(key);
                self.last_press = press;
                let requested = if matches!(press, Some(InputPress::Hold(_))) {
                    1
                } else {
                    2
                };
                let receipt = InputReceipt {
                    sequence: self.parries as u64,
                    requested,
                    sent: self.sent.unwrap_or(requested),
                    started_at_ms: 1,
                    completed_at_ms: 1,
                    completed_at: self.completed_at,
                    dispatch_ms: 0.1,
                    permit_us: 0,
                    ownership_us: 0,
                    send_us: 0,
                    partial: false,
                };
                Ok(if curved {
                    InputDispatchReceipt::CurvedParry { receipt, camera_moved: true }
                } else {
                    InputDispatchReceipt::Parry(receipt)
                })

            }
            InputRequest::Spam { .. } => Err("spam input is unavailable".to_string()),

        }

    }
}

#[path = "external2_input.rs"]
mod external2_input;
#[path = "external2_state.rs"]
mod external2_state;
use external2_state::estimate;
#[path = "ack_replay.rs"]
mod ack_replay;
#[path = "camera.rs"]
mod camera;
#[path = "curve_dispatch.rs"]
mod curve_dispatch;
#[path = "curved_handoff.rs"]
mod curved_handoff;
#[path = "dribble.rs"]
mod dribble;
#[path = "origin_return.rs"]
mod origin_return;
#[path = "pretarget_return.rs"]
mod pretarget_return;
#[path = "return_deadline.rs"]
mod return_deadline;
#[path = "recorded_return.rs"]
mod recorded_return;
#[path = "sof_turn.rs"]
mod sof_turn;
#[path = "transient_command.rs"]
mod transient_command;
#[path = "turn_replay.rs"]
mod turn_replay;
#[path = "generation.rs"]
pub(crate) mod generation;
#[path = "safety.rs"]
mod safety;
#[path = "source_logic.rs"]
mod source_logic;
#[path = "special_signals.rs"]
mod special_signals;
#[path = "timing.rs"]
mod timing;
#[path = "trajectory.rs"]
mod trajectory;
