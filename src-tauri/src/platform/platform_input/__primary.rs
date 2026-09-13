use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::{PrimaryAcquireOutcome, PrimaryInputOwner, PrimaryReleaseOutcome};

const __owner_mask: u64 = 0x07;
const __generation_mask: u64 = (1 << 60) - 1;
const __generation_shift: u32 = 3;
const __releasing: u64 = 1 << 63;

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
        Self {
            owned: AtomicU64::new(0),
            next_generation: AtomicU64::new(1),
        }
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

pub(super) fn record_primary_error(
    error: &Mutex<Option<(PrimaryClaim, String)>>,
    claim: PrimaryClaim,
    message: &str,
) {
    if let Ok(mut current) = error.lock() {
        *current = Some((claim, message.to_string()));
    }
}

pub(super) fn clear_primary_error(
    error: &Mutex<Option<(PrimaryClaim, String)>>,
    claim: PrimaryClaim,
) {
    if let Ok(mut current) = error.lock()
        && current.as_ref().is_some_and(|(stored, _)| *stored == claim)
    {
        *current = None;
    }
}

pub(super) fn primary_error(
    error: &Mutex<Option<(PrimaryClaim, String)>>,
    claim: PrimaryClaim,
) -> Option<String> {
    error
        .lock()
        .ok()?
        .as_ref()
        .and_then(|(stored, message)| (*stored == claim).then(|| message.clone()))
}

impl PrimaryRelease {
    pub(super) fn shared() -> Self {
        static __coordinator: OnceLock<Arc<PrimaryCoordinator>> = OnceLock::new();

        Self {
            coordinator: Arc::clone(
                __coordinator.get_or_init(|| Arc::new(PrimaryCoordinator::default())),
            ),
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
        let claim = PrimaryClaim {
            owner,
            generation: self.next_generation(),
        };
        match self.coordinator.owned.compare_exchange(
            0,
            encode(claim),
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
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

    pub(super) fn claim_blocker(&self, blocker: PrimaryBlocker) -> Option<PrimaryBlockClaim> {
        if self.local_current().is_some() || self.local_blocker().is_some() {
            return None;
        }
        let claim = PrimaryBlockClaim {
            blocker,
            generation: self.next_generation(),
        };
        self.coordinator
            .owned
            .compare_exchange(
                0,
                encode_blocker(claim),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .ok()?;
        if let Ok(mut local) = self.local.lock() {
            local.blocker = Some(claim);
        }
        Some(claim)
    }

    pub(super) fn abandon_blocker(&self, claim: PrimaryBlockClaim) {
        self.finish_blocker(claim);
    }

    pub(super) fn finish_blocker(&self, claim: PrimaryBlockClaim) {
        if self.local_blocker() != Some(claim) {
            return;
        }
        let released = self
            .coordinator
            .owned
            .compare_exchange(
                encode_blocker(claim),
                0,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok();
        if released || !matches!(self.state(), PrimaryState::Held(current) if current == claim) {
            self.clear_blocker(claim);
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
            encode(claim) | __releasing,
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
            .compare_exchange(
                encode(claim) | __releasing,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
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
        let claim = PrimaryClaim {
            owner: token.owner,
            generation: token.generation,
        };
        self.local_current() == Some(claim) && self.current() == Some(claim)
    }

    pub(super) fn local_blocker(&self) -> Option<PrimaryBlockClaim> {
        self.local.lock().ok().and_then(|local| local.blocker)
    }

    pub(super) fn owns_blocker(&self, claim: PrimaryBlockClaim) -> bool {
        self.local_blocker() == Some(claim)
            && matches!(self.state(), PrimaryState::Held(current) if current == claim)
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
            let current = (current & __generation_mask).max(1);
            let next = if current == __generation_mask {
                1
            } else {
                current + 1
            };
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
            PrimaryState::Claimed(current) | PrimaryState::Releasing(current)
                if current != claim =>
            {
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

    fn clear_blocker(&self, claim: PrimaryBlockClaim) {
        if let Ok(mut local) = self.local.lock()
            && local.blocker == Some(claim)
        {
            local.blocker = None;
        }
    }
}

impl From<PrimaryClaim> for super::PrimaryClaimToken {
    fn from(claim: PrimaryClaim) -> Self {
        Self {
            owner: claim.owner,
            generation: claim.generation,
        }
    }
}

fn encode(claim: PrimaryClaim) -> u64 {
    (claim.owner as u64) | (claim.generation << __generation_shift)
}

fn encode_blocker(claim: PrimaryBlockClaim) -> u64 {
    let owner = match claim.blocker {
        PrimaryBlocker::GameHold => 6,
        PrimaryBlocker::MacroReplay => 7,
    };
    owner | (claim.generation << __generation_shift)
}

fn decode(value: u64) -> PrimaryState {
    if value == 0 {
        return PrimaryState::Vacant;
    }
    let generation = (value & !__releasing) >> __generation_shift;
    let owner = match value & __owner_mask {
        1 => PrimaryInputOwner::Legacy,
        2 => PrimaryInputOwner::V2,
        3 => PrimaryInputOwner::GameRuntime,
        4 => PrimaryInputOwner::SessionTools,
        5 => PrimaryInputOwner::MousePulse,
        6 => {
            return PrimaryState::Held(PrimaryBlockClaim {
                blocker: PrimaryBlocker::GameHold,
                generation,
            });
        }
        7 => {
            return PrimaryState::Held(PrimaryBlockClaim {
                blocker: PrimaryBlocker::MacroReplay,
                generation,
            });
        }
        _ => return PrimaryState::Unowned,
    };
    let claim = PrimaryClaim { owner, generation };
    if value & __releasing != 0 {
        PrimaryState::Releasing(claim)
    } else {
        PrimaryState::Claimed(claim)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(release: &PrimaryRelease, owner: PrimaryInputOwner) -> PrimaryClaim {
        let PrimaryAcquireOutcome::Acquired(token) = release.claim(owner) else {
            panic!("primary owner was not acquired");
        };
        PrimaryClaim {
            owner: token.owner,
            generation: token.generation,
        }
    }

    #[test]
    fn stale_claim_cannot_release_replacement_or_later_same_owner() {
        let first_client = PrimaryRelease::default();
        let second_client = first_client.sibling();
        let first = claim(&first_client, PrimaryInputOwner::Legacy);
        assert_eq!(first_client.begin_release(first), Ok(()));
        first_client.finish_release(first, true);

        let second = claim(&second_client, PrimaryInputOwner::V2);
        assert_eq!(
            first_client.begin_release(first),
            Err(PrimaryReleaseOutcome::Foreign(second.into()))
        );
        first_client.finish_release(first, true);
        assert_eq!(second_client.current(), Some(second));
        assert_eq!(second_client.begin_release(second), Ok(()));
        second_client.finish_release(second, true);

        let third = claim(&second_client, PrimaryInputOwner::Legacy);
        assert_eq!(
            first_client.begin_release(first),
            Err(PrimaryReleaseOutcome::Foreign(third.into()))
        );
        first_client.finish_release(first, true);
        assert_eq!(second_client.current(), Some(third));
    }

    #[test]
    fn failed_matching_release_keeps_the_exact_claim_for_retry() {
        let release = PrimaryRelease::default();
        let claim = claim(&release, PrimaryInputOwner::SessionTools);

        assert_eq!(release.begin_release(claim), Ok(()));
        release.finish_release(claim, false);
        assert_eq!(release.local_current(), Some(claim));
        assert_eq!(release.current(), Some(claim));
        assert_eq!(release.begin_release(claim), Ok(()));
        release.finish_release(claim, true);
        assert_eq!(release.local_current(), None);
        assert_eq!(release.current(), None);
    }

    #[test]
    fn sibling_clients_share_busy_state_but_keep_exact_local_ownership() {
        let first = PrimaryRelease::default();
        let second = first.sibling();
        let first_claim = claim(&first, PrimaryInputOwner::V2);

        assert_eq!(
            second.claim(PrimaryInputOwner::Legacy),
            PrimaryAcquireOutcome::Busy(first_claim.into())
        );
        assert_eq!(second.owner(), Some(PrimaryInputOwner::V2));
        assert!(second.busy());
        assert_eq!(second.local_current(), None);
        assert_eq!(
            second.begin_release(first_claim),
            Err(PrimaryReleaseOutcome::Foreign(first_claim.into()))
        );
        assert_eq!(first.current(), Some(first_claim));
    }

    #[test]
    fn idle_client_cleanup_cannot_release_a_sibling_claim() {
        let first = PrimaryRelease::default();
        let second = first.sibling();
        let second_claim = claim(&second, PrimaryInputOwner::MousePulse);

        assert_eq!(first.local_current(), None);
        assert_eq!(first.current(), Some(second_claim));
        assert_eq!(
            first.begin_release(second_claim),
            Err(PrimaryReleaseOutcome::Foreign(second_claim.into()))
        );
        assert_eq!(second.local_current(), Some(second_claim));
        assert_eq!(second.current(), Some(second_claim));
    }

    #[test]
    fn cross_client_hold_and_replay_block_every_exact_primary_owner_as_held() {
        for blocker in [PrimaryBlocker::GameHold, PrimaryBlocker::MacroReplay] {
            let blocker_client = PrimaryRelease::default();
            let exact_client = blocker_client.sibling();
            let claim = blocker_client
                .claim_blocker(blocker)
                .expect("left-button blocker was not acquired");

            for owner in [
                PrimaryInputOwner::Legacy,
                PrimaryInputOwner::V2,
                PrimaryInputOwner::GameRuntime,
                PrimaryInputOwner::SessionTools,
                PrimaryInputOwner::MousePulse,
            ] {
                assert_eq!(exact_client.claim(owner), PrimaryAcquireOutcome::Held);
                assert!(blocker_client.owns_blocker(claim));
            }
            assert!(
                exact_client
                    .claim_blocker(PrimaryBlocker::GameHold)
                    .is_none()
            );
            exact_client.finish_blocker(claim);
            assert!(blocker_client.owns_blocker(claim));
            blocker_client.finish_blocker(claim);
            assert!(!blocker_client.busy());
        }
    }

    #[test]
    fn production_shared_constructor_connects_independent_clients() {
        let first = PrimaryRelease::shared();
        let second = PrimaryRelease::shared();
        let claim = claim(&first, PrimaryInputOwner::GameRuntime);

        assert_eq!(
            second.claim(PrimaryInputOwner::V2),
            PrimaryAcquireOutcome::Busy(claim.into())
        );
        assert_eq!(second.local_current(), None);
        assert_eq!(first.begin_release(claim), Ok(()));
        first.finish_release(claim, true);
        assert!(!second.busy());
    }
}
