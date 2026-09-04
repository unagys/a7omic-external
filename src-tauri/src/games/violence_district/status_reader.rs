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
    let evidence   = if let Some(attributes) = attributes {
        ViolenceDistrictStateEvidence {
            health: health.current,
            max_health: health.maximum,
            knocked: attributes.boolean("Knocked"),
            hook_progress_depleting: attributes.boolean("HookProgressDepleting"),
            hooked_progress: attributes.number("HookedProgress"),
            remaining_carry_time: attributes.number("RemainingCarryTime"),
        }
    } else {
        ViolenceDistrictStateEvidence {
            health: health.current,
            max_health: health.maximum,
            knocked: character.attribute_bool("Knocked").ok().flatten(),
            hook_progress_depleting: character
                .attribute_bool("HookProgressDepleting")
                .ok()
                .flatten(),
            hooked_progress: character.attribute_number("HookedProgress").ok().flatten(),
            remaining_carry_time: character
                .attribute_number("RemainingCarryTime")
                .ok()
                .flatten(),
        }
    };

    detect_state(evidence)
}
