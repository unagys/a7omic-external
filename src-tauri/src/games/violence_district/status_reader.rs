use crate::process::ProcessIo;
use crate::sdk::Instance;

use super::player_state::{
    ViolenceDistrictPlayerState, ViolenceDistrictStateEvidence, detect_state,
};

pub(crate) fn read_survivor_state(
    process: &dyn ProcessIo,
    character_address: usize,
) -> ViolenceDistrictPlayerState {
    if character_address == 0 {
        return ViolenceDistrictPlayerState::Unknown;
    }

    let character = Instance::new(process, character_address);
    let Some(attributes) = character.typed_attributes().ok().flatten() else {
        return ViolenceDistrictPlayerState::Unknown;
    };

    detect_state(ViolenceDistrictStateEvidence {
        knocked: attributes.boolean("Knocked"),
        hook_progress_depleting: attributes.boolean("HookProgressDepleting"),
        hooked_progress: attributes.number("HookedProgress"),
        remaining_carry_time: attributes.number("RemainingCarryTime"),
    })
}
