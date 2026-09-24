use std::collections::HashMap;
use std::sync::Mutex;

use bytemuck::{Pod, bytes_of};

use super::*;
use crate::process::ProcessError;

mod __inward_handoff;

#[derive(Default)]
pub(super) struct FakeProcess {
    pub(super) bytes: Mutex<HashMap<usize, u8>>,
}

impl FakeProcess {
    pub(super) fn set<T: Pod>(&self, address: usize, value: T) {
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
    pub(super) sent: Option<u32>,
    pub(super) completed_at: Option<Instant>,
}

impl InputSink for FakeInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {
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
                mode,
                parry_type,
                key,
                ..
            } => {
                self.parries += 1;
                if mode == InputMode::External2 {
                    self.external2_parries += 1;
                }
                self.last_type = Some(parry_type);
                self.last_key = Some(key);
                Ok(InputDispatchReceipt::Parry(InputReceipt {
                    sequence: self.parries as u64,
                    requested: 2,
                    sent: self.sent.unwrap_or(2),
                    started_at_ms: 1,
                    completed_at_ms: 1,
                    completed_at: self.completed_at,
                    dispatch_ms: 0.1,
                    permit_us: 0,
                    ownership_us: 0,
                    send_us: 0,
                    partial: false,
                }))
            }
            InputRequest::Spam { .. } => Err("spam input is unavailable".to_string()),
        }
    }
}

mod external2_input;
mod external2_state;
use external2_state::estimate;
mod __ack_replay;
mod __curve_dispatch;
mod __curved_handoff;
mod __dribble;
mod __origin_return;
mod __pretarget_return;
mod __return_deadline;
mod __sof_turn;
mod __transient_command;
mod __turn_replay;
mod generation;
mod safety;
mod source_logic;
mod special_signals;
mod timing;
mod trajectory;
