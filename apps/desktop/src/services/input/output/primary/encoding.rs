use super::*;

const owner_mask: u64 = 0x07;
const generation_shift: u32 = 3;
pub(super) const generation_mask: u64 = (1 << 60) - 1;
pub(super) const releasing_bit: u64 = 1 << 63;

impl From<PrimaryClaim> for super::super::PrimaryClaimToken {
    fn from(claim: PrimaryClaim) -> Self {

        Self { owner: claim.owner, generation: claim.generation }

    }
}

pub(super) fn encode(claim: PrimaryClaim) -> u64 {

    (claim.owner as u64) | (claim.generation << generation_shift)

}

pub(super) fn encode_blocker(claim: PrimaryBlockClaim) -> u64 {

    let owner = match claim.blocker {

        PrimaryBlocker::GameHold => 6,
        PrimaryBlocker::MacroReplay => 7,

    };

    owner | (claim.generation << generation_shift)

}

pub(super) fn decode(value: u64) -> PrimaryState {

    if value == 0 {
        return PrimaryState::Vacant;
    }

    let generation = (value & !releasing_bit) >> generation_shift;
    let owner = match value & owner_mask {

        1 => PrimaryInputOwner::Legacy,
        2 => PrimaryInputOwner::V2,
        3 => PrimaryInputOwner::GameRuntime,
        4 => PrimaryInputOwner::SessionTools,
        5 => PrimaryInputOwner::MousePulse,
        6 => {
            return PrimaryState::Held(PrimaryBlockClaim { blocker: PrimaryBlocker::GameHold, generation });
        }
        7 => {
            return PrimaryState::Held(PrimaryBlockClaim { blocker: PrimaryBlocker::MacroReplay, generation });
        }
        _ => return PrimaryState::Unowned,

    };

    let claim = PrimaryClaim { owner, generation };

    if value & releasing_bit != 0 {
        PrimaryState::Releasing(claim)
    } else {
        PrimaryState::Claimed(claim)
    }

}
