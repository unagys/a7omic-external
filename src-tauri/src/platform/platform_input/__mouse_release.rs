use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::MouseButton;

const __releasing: u64 = 1 << 63;
const __generation_mask: u64 = (1 << 59) - 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct MouseClaim {
    pub(super) button: MouseButton,
    generation: u64,
}

#[derive(Clone, Default)]
pub(super) struct MouseRelease {
    owned: Arc<AtomicU64>,
}

impl MouseRelease {
    pub(super) fn claim(&self, button: MouseButton, sequence: u64) -> Option<MouseClaim> {
        let claim = MouseClaim {
            button,
            generation: (sequence & __generation_mask).max(1),
        };
        self.owned
            .compare_exchange(0, encode(claim), Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
            .then_some(claim)
    }

    pub(super) fn abandon(&self, claim: MouseClaim) {
        let _ = self
            .owned
            .compare_exchange(encode(claim), 0, Ordering::AcqRel, Ordering::Acquire);
    }

    pub(super) fn begin_release(&self, claim: MouseClaim) -> bool {
        self.owned
            .compare_exchange(
                encode(claim),
                encode(claim) | __releasing,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    pub(super) fn finish_release(&self, claim: MouseClaim, released: bool) {
        let next = if released { 0 } else { encode(claim) };
        let _ = self.owned.compare_exchange(
            encode(claim) | __releasing,
            next,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    pub(super) fn current(&self) -> Option<MouseClaim> {
        let value = self.owned.load(Ordering::Acquire) & !__releasing;
        Some(MouseClaim {
            button: MouseButton::from_key((value & 0x0f) as u16)?,
            generation: value >> 4,
        })
    }
}

fn encode(claim: MouseClaim) -> u64 {
    (claim.button as u64) | (claim.generation << 4)
}
