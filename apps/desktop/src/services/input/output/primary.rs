#![allow(non_upper_case_globals)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::{PrimaryAcquireOutcome, PrimaryInputOwner, PrimaryReleaseOutcome};

#[path = "primary/blocker.rs"]
mod blocker;

#[path = "primary/encoding.rs"]
mod encoding;

use encoding::{decode, encode, generation_mask, releasing_bit};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PrimaryClaim {
    pub(super) owner: PrimaryInputOwner,
    pub(super) generation: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PrimaryState {
    Vacant,
    Claimed(PrimaryClaim),
    Releasing(PrimaryClaim),
    Held(PrimaryBlockClaim),
    Unowned,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PrimaryBlocker {
    GameHold,
    MacroReplay,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PrimaryBlockClaim {
    pub(super) blocker: PrimaryBlocker,
    generation: u64,
}

#[derive(Default)]
struct PrimaryLocal {
    exact: Option<PrimaryClaim>,
    blocker: Option<PrimaryBlockClaim>,
}

struct PrimaryCoordinator {
    owned: AtomicU64,
    next_generation: AtomicU64,
}

impl Default for PrimaryCoordinator {
    fn default() -> Self {

        Self { owned: AtomicU64::new(0), next_generation: AtomicU64::new(1) }

    }
}

#[derive(Clone)]
pub(super) struct PrimaryRelease {
    coordinator: Arc<PrimaryCoordinator>,
    local: Arc<Mutex<PrimaryLocal>>,
}

impl Default for PrimaryRelease {
    fn default() -> Self {

        Self {
            coordinator: Arc::new(PrimaryCoordinator::default()),
            local: Arc::new(Mutex::new(PrimaryLocal::default())),
        }

    }
}

pub(super) fn record_primary_error(error: &Mutex<Option<(PrimaryClaim, String)>>, claim: PrimaryClaim, message: &str) {

    if let Ok(mut current) = error.lock() {
        *current = Some((claim, message.to_string()));
    }

}

pub(super) fn clear_primary_error(error: &Mutex<Option<(PrimaryClaim, String)>>, claim: PrimaryClaim) {

    if let Ok(mut current) = error.lock()
        && current.as_ref().is_some_and(|(stored, _)| *stored == claim)
    {
        *current = None;
    }

}

pub(super) fn primary_error(error: &Mutex<Option<(PrimaryClaim, String)>>, claim: PrimaryClaim) -> Option<String> {

    error
        .lock()
        .ok()?
        .as_ref()
        .and_then(|(stored, message)| (*stored == claim).then(|| message.clone()))

}

impl PrimaryRelease {
    pub(super) fn shared() -> Self {

        static shared_coordinator: OnceLock<Arc<PrimaryCoordinator>> = OnceLock::new();

        Self {
            coordinator: Arc::clone(shared_coordinator.get_or_init(|| Arc::new(PrimaryCoordinator::default()))),
            local: Arc::new(Mutex::new(PrimaryLocal::default())),
        }

    }

    #[cfg(test)]
    pub(super) fn sibling(&self) -> Self {

        Self {
            coordinator: Arc::clone(&self.coordinator),
            local: Arc::new(Mutex::new(PrimaryLocal::default())),
        }

    }

    pub(super) fn claim(&self, owner: PrimaryInputOwner) -> PrimaryAcquireOutcome {

        if self.local_blocker().is_some() {
            return PrimaryAcquireOutcome::Held;
        }

        if let Some(local) = self.local_current() {
            return match self.state() {

                PrimaryState::Claimed(current) if current == local => {
                    PrimaryAcquireOutcome::Busy(current.into())
                }
                PrimaryState::Releasing(current) if current == local => {
                    PrimaryAcquireOutcome::InFlight(current.into())
                }
                PrimaryState::Claimed(current) => PrimaryAcquireOutcome::Busy(current.into()),
                PrimaryState::Releasing(current) => PrimaryAcquireOutcome::InFlight(current.into()),
                PrimaryState::Held(_) => PrimaryAcquireOutcome::Held,
                PrimaryState::Vacant | PrimaryState::Unowned => PrimaryAcquireOutcome::Unowned,

            };
        }

        let claim = PrimaryClaim { owner, generation: self.next_generation() };
        match self.coordinator.owned.compare_exchange(0, encode(claim), Ordering::AcqRel, Ordering::Acquire) {

            Ok(_) => {

                self.set_local(Some(claim));
                PrimaryAcquireOutcome::Acquired(claim.into())

            }
            Err(_) => match self.state() {

                PrimaryState::Claimed(current) => PrimaryAcquireOutcome::Busy(current.into()),
                PrimaryState::Releasing(current) => PrimaryAcquireOutcome::InFlight(current.into()),
                PrimaryState::Held(_) => PrimaryAcquireOutcome::Held,
                PrimaryState::Vacant | PrimaryState::Unowned => PrimaryAcquireOutcome::Unowned,

            },

        }

    }

    pub(super) fn abandon(&self, claim: PrimaryClaim) {

        if self.local_current() != Some(claim) {
            return;
        }

        let abandoned = self
            .coordinator
            .owned
            .compare_exchange(encode(claim), 0, Ordering::AcqRel, Ordering::Acquire)
            .is_ok();

        if abandoned || self.current() != Some(claim) {
            self.clear_local(claim);
        }

    }

    pub(super) fn begin_release(&self, claim: PrimaryClaim) -> Result<(), PrimaryReleaseOutcome> {

        if self.local_current() != Some(claim) {
            return Err(match self.state() {

                PrimaryState::Vacant => PrimaryReleaseOutcome::Vacant,
                PrimaryState::Claimed(current) | PrimaryState::Releasing(current) => {
                    PrimaryReleaseOutcome::Foreign(current.into())
                }
                PrimaryState::Held(_) => PrimaryReleaseOutcome::Unowned,
                PrimaryState::Unowned => PrimaryReleaseOutcome::Unowned,

            });
        }

        match self.coordinator.owned.compare_exchange(
            encode(claim),
            encode(claim) | releasing_bit,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {

            Ok(_) => Ok(()),
            Err(_) => {

                let outcome = self.release_mismatch(claim);
                if !matches!(outcome, PrimaryReleaseOutcome::Pending) {
                    self.clear_local(claim);
                }
                Err(outcome)

            }

        }

    }

    pub(super) fn finish_release(&self, claim: PrimaryClaim, released: bool) {

        let next = if released { 0 } else { encode(claim) };
        let finished = self
            .coordinator
            .owned
            .compare_exchange(encode(claim) | releasing_bit, next, Ordering::AcqRel, Ordering::Acquire)
            .is_ok();

        if (released && finished) || self.current() != Some(claim) {
            self.clear_local(claim);
        }

    }

    pub(super) fn state(&self) -> PrimaryState {

        decode(self.coordinator.owned.load(Ordering::Acquire))

    }

    pub(super) fn current(&self) -> Option<PrimaryClaim> {

        match self.state() {

            PrimaryState::Claimed(claim) | PrimaryState::Releasing(claim) => Some(claim),
            PrimaryState::Vacant | PrimaryState::Held(_) | PrimaryState::Unowned => None,

        }

    }

    pub(super) fn local_current(&self) -> Option<PrimaryClaim> {

        self.local.lock().ok().and_then(|local| local.exact)

    }

    pub(super) fn owns_exact(&self, token: super::PrimaryClaimToken) -> bool {

        let claim = PrimaryClaim { owner: token.owner, generation: token.generation };
        self.local_current() == Some(claim) && self.current() == Some(claim)

    }

    pub(super) fn owner(&self) -> Option<PrimaryInputOwner> {

        self.current().map(|claim| claim.owner)

    }

    pub(super) fn busy(&self) -> bool {

        !matches!(self.state(), PrimaryState::Vacant)

    }

    fn next_generation(&self) -> u64 {

        loop {

            let current = self.coordinator.next_generation.load(Ordering::Acquire);
            let current = (current & generation_mask).max(1);
            let next = if current == generation_mask { 1 } else { current + 1 };
            if self
                .coordinator
                .next_generation
                .compare_exchange(current, next, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                return current;
            }

        }

    }

    fn release_mismatch(&self, claim: PrimaryClaim) -> PrimaryReleaseOutcome {

        match self.state() {

            PrimaryState::Vacant => PrimaryReleaseOutcome::Vacant,
            PrimaryState::Claimed(current) | PrimaryState::Releasing(current) if current != claim => {
                PrimaryReleaseOutcome::Foreign(current.into())
            }
            PrimaryState::Releasing(_) => PrimaryReleaseOutcome::Pending,
            PrimaryState::Claimed(_) | PrimaryState::Held(_) | PrimaryState::Unowned => {
                PrimaryReleaseOutcome::Unowned
            }

        }

    }

    fn set_local(&self, claim: Option<PrimaryClaim>) {

        if let Ok(mut local) = self.local.lock() {
            local.exact = claim;
        }

    }

    fn clear_local(&self, claim: PrimaryClaim) {

        if let Ok(mut local) = self.local.lock()
            && local.exact == Some(claim)
        {
            local.exact = None;
        }

    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/services/input/output/primary/inline_tests.rs"]
mod tests;
