use std::sync::atomic::Ordering;

use super::encoding::encode_blocker;
use super::{PrimaryBlockClaim, PrimaryBlocker, PrimaryRelease, PrimaryState};

impl PrimaryRelease {
    pub(in super::super) fn claim_blocker(&self, blocker: PrimaryBlocker) -> Option<PrimaryBlockClaim> {

        if self.local_current().is_some() || self.local_blocker().is_some() {
            return None;
        }

        let claim = PrimaryBlockClaim { blocker, generation: self.next_generation() };
        self.coordinator
            .owned
            .compare_exchange(0, encode_blocker(claim), Ordering::AcqRel, Ordering::Acquire)
            .ok()?;

        if let Ok(mut local) = self.local.lock() {
            local.blocker = Some(claim);
        }

        Some(claim)

    }

    pub(in super::super) fn abandon_blocker(&self, claim: PrimaryBlockClaim) {

        self.finish_blocker(claim);

    }

    pub(in super::super) fn finish_blocker(&self, claim: PrimaryBlockClaim) {

        if self.local_blocker() != Some(claim) {
            return;
        }

        let released = self
            .coordinator
            .owned
            .compare_exchange(encode_blocker(claim), 0, Ordering::AcqRel, Ordering::Acquire)
            .is_ok();

        if released || !matches!(self.state(), PrimaryState::Held(current) if current == claim) {
            self.clear_blocker(claim);
        }

    }

    pub(in super::super) fn local_blocker(&self) -> Option<PrimaryBlockClaim> {

        self.local.lock().ok().and_then(|local| local.blocker)

    }

    pub(in super::super) fn owns_blocker(&self, claim: PrimaryBlockClaim) -> bool {

        self.local_blocker() == Some(claim) && matches!(self.state(), PrimaryState::Held(current) if current == claim)

    }

    fn clear_blocker(&self, claim: PrimaryBlockClaim) {

        if let Ok(mut local) = self.local.lock()
            && local.blocker == Some(claim)
        {
            local.blocker = None;
        }

    }
}
