use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::INPUT;

use super::{PhysicalKey, send_count};

const __GENERATION_MASK: u64 = (1 << 46) - 1;
const __GENERATION_SHIFT: u32 = 17;
const __RELEASING: u64 = 1 << 63;

pub(super) enum ReleaseCommand {
    Mouse {
        hold: Duration,
        generation: u64,
    },
    Keyboard {
        claim: KeyboardClaim,
        hold: Duration,
    },
    Quiesce {
        waiter: super::quiesce::QuiescenceWaiter,
    },
    Stop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct KeyboardClaim {
    pub(super) key: PhysicalKey,
    generation: u64,
}

#[derive(Clone, Default)]
pub(super) struct KeyboardRelease {
    owned: Arc<AtomicU64>,
}

impl KeyboardRelease {
    pub(super) fn claim(&self, key: PhysicalKey, sequence: u64) -> Option<KeyboardClaim> {
        let claim = KeyboardClaim {
            key,
            generation: (sequence & __GENERATION_MASK).max(1),
        };
        self.owned
            .compare_exchange(0, encode(claim), Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
            .then_some(claim)
    }

    pub(super) fn abandon(&self, claim: KeyboardClaim) {
        let _ = self
            .owned
            .compare_exchange(encode(claim), 0, Ordering::AcqRel, Ordering::Acquire);
    }

    pub(super) fn begin_release(&self, claim: KeyboardClaim) -> bool {
        self.owned
            .compare_exchange(
                encode(claim),
                encode(claim) | __RELEASING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    pub(super) fn finish_release(&self, claim: KeyboardClaim, released: bool) {
        let next = if released { 0 } else { encode(claim) };
        let _ = self.owned.compare_exchange(
            encode(claim) | __RELEASING,
            next,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    pub(super) fn current(&self) -> Option<KeyboardClaim> {
        decode(self.owned.load(Ordering::Acquire))
    }

    pub(super) fn owns(&self, claim: KeyboardClaim) -> bool {
        self.current() == Some(claim)
    }
}

pub(super) fn record_error(error: &Mutex<Option<String>>, message: &str) {
    if let Ok(mut current) = error.lock() {
        *current = Some(message.to_string());
    }
}

pub(super) fn release_input(input: INPUT, error: &Mutex<Option<String>>) -> bool {
    if send_count(&[input]) == 1 || send_count(&[input]) == 1 {
        return true;
    }
    record_error(error, "SendInput transferred 0/1 release events");
    false
}

pub(super) fn release_keyboard_input(input: INPUT, error: &Mutex<Option<String>>) -> bool {
    if send_count(&[input]) == 0 && send_count(&[input]) == 0 {
        if let Ok(mut current) = error.lock() {
            *current = Some("SendInput transferred 0/1 keyboard release events".to_string());
        }
        return false;
    }
    true
}

fn encode(claim: KeyboardClaim) -> u64 {
    u64::from(claim.key.scan_code)
        | if claim.key.extended { 1 << 16 } else { 0 }
        | (claim.generation << __GENERATION_SHIFT)
}

fn decode(value: u64) -> Option<KeyboardClaim> {
    let value = value & !__RELEASING;
    (value != 0).then_some(KeyboardClaim {
        key: PhysicalKey {
            scan_code: value as u16,
            extended: value & (1 << 16) != 0,
        },
        generation: value >> __GENERATION_SHIFT,
    })
}
