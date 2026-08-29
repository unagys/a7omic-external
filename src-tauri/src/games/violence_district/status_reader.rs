use crate::process::ProcessIo;
use crate::sdk::Instance;
use crate::services::players::read_character_health;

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
    let health = read_character_health(process, character);
    let root = character.find_child("HumanoidRootPart").ok().flatten();

    detect_state(ViolenceDistrictStateEvidence {
        health: health.current,
        max_health: health.maximum,
        knocked: read_bool(character, "Knocked"),
        hooked: read_bool(character, "IsHooked"),
        carried: read_bool(character, "IsCarried"),
        can_get_healed: root.and_then(|root| read_bool(root, "CanGetHealed")),
    })
}

fn read_bool(instance: Instance<'_>, name: &str) -> Option<bool> {
    instance.attribute_bool(name).ok().flatten()
}
