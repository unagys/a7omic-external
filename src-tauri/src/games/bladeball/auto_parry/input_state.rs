use parking_lot::Mutex;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static __INPUT_OWNER: AtomicU64 = AtomicU64::new(0);

pub(super) struct DispatchGate<'a> {
    pub(super) armed: &'a AtomicBool,
    pub(super) revision: &'a AtomicU64,
    pub(super) expected: u64,
}

impl DispatchGate<'_> {
    pub(super) fn active(&self) -> bool {
        self.armed.load(Ordering::Acquire) && self.revision.load(Ordering::Acquire) == self.expected
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum InputPhase {
    Active,
    Quiescing,
    #[default]
    Quiescent,
    Rejected,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct InputLifecycleReceipt {
    pub(crate) owner: u64,
    pub(crate) sequence: u64,
    pub(crate) phase: InputPhase,
    pub(crate) error: Option<String>,
}

impl InputLifecycleReceipt {
    pub(super) fn accepts(&self, next: &Self) -> bool {
        (next.owner, next.sequence) >= (self.owner, self.sequence)
    }
}

#[derive(Debug)]
pub(super) struct InputState {
    state: Mutex<InputLifecycleReceipt>,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            state: Mutex::new(InputLifecycleReceipt {
                owner: __INPUT_OWNER
                    .fetch_add(1, Ordering::Relaxed)
                    .wrapping_add(1),
                ..Default::default()
            }),
        }
    }
}

impl InputState {
    pub(super) fn request(&self, active: bool) -> (u64, bool) {
        let mut state = self.state.lock();
        match (active, state.phase) {
            (true, InputPhase::Quiescent) => {
                state.sequence = state.sequence.wrapping_add(1).max(1);
                state.phase = InputPhase::Active;
            }
            (false, InputPhase::Active) => {
                state.sequence = state.sequence.wrapping_add(1).max(1);
                state.phase = InputPhase::Quiescing;
            }
            _ => {}
        }
        (state.sequence, active && state.phase == InputPhase::Active)
    }

    pub(super) fn complete(&self, sequence: u64, result: Result<(), String>) {
        let mut state = self.state.lock();
        if state.sequence != sequence || state.phase == InputPhase::Active {
            return;
        }
        state.error = result.err();
        state.phase = if state.error.is_some() {
            InputPhase::Rejected
        } else {
            InputPhase::Quiescent
        };
    }

    pub(super) fn receipt(&self) -> InputLifecycleReceipt {
        self.state.lock().clone()
    }

    pub(super) fn receipt_for(&self, sequence: u64) -> Option<InputLifecycleReceipt> {
        let state = self.state.lock();
        (state.sequence == sequence).then(|| state.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rearming_waits_for_matching_release_acknowledgement() {
        let state = InputState::default();
        let (active, allowed) = state.request(true);
        assert!(allowed);
        let (stopping, allowed) = state.request(false);
        assert!(!allowed);
        assert!(state.receipt_for(active).is_none());
        assert_eq!(
            state.receipt_for(stopping).unwrap().phase,
            InputPhase::Quiescing
        );
        state.complete(active, Ok(()));
        assert_eq!(state.receipt().phase, InputPhase::Quiescing);
        assert!(!state.request(true).1);
        state.complete(stopping, Err("release failed".into()));
        assert!(!state.request(true).1);
        state.complete(stopping, Ok(()));
        assert!(state.request(true).1);
        assert!(state.receipt_for(stopping).is_none());
    }

    #[test]
    fn new_worker_rejects_receipts_from_the_previous_input_owner() {
        let mut old = InputState::default().receipt();
        let current = InputState::default().receipt();
        old.sequence = 1000;
        assert!(!current.accepts(&old));
        assert!(old.accepts(&current));
        let active = InputLifecycleReceipt {
            sequence: 2,
            phase: InputPhase::Active,
            ..current.clone()
        };
        assert!(!active.accepts(&current));
        assert!(current.accepts(&active));
    }
}
