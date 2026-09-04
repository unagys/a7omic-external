use crate::process::ProcessIo;
use crate::sdk::Instance;
use crate::services::players::CharacterHealth;

use super::player_state::{
    ViolenceDistrictPlayerState, ViolenceDistrictStateEvidence, detect_state,
};

pub(crate) fn read_survivor_state(
    process: &dyn ProcessIo,
    character_address: usize,
    health: CharacterHealth,
) -> ViolenceDistrictPlayerState {
    if character_address == 0 {
        return ViolenceDistrictPlayerState::Unknown;
    }

    let character  = Instance::new(process, character_address);
    let attributes = character.typed_attributes().ok().flatten();
    let read_bool  = |name| {
        attributes
            .as_ref()
            .and_then(|attributes| attributes.boolean(name))
            .or_else(|| character.attribute_bool(name).ok().flatten())
    };
    let evidence   = ViolenceDistrictStateEvidence {
        health: health.current,
        max_health: health.maximum,
        knocked: read_bool("Knocked"),
        is_carried: read_bool("IsCarried"),
        is_hooked: read_bool("IsHooked"),
        hook_progress_depleting: read_bool("HookProgressDepleting"),
    };

    detect_state(evidence)
}
