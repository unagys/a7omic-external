use crate::offsets;
use crate::process::{ProcessIo, read_value};
use crate::sdk::Instance;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CharacterHealth {
    pub(crate) current: Option<f32>,
    pub(crate) maximum: Option<f32>,
}

pub(crate) fn read_character_health(
    process: &dyn ProcessIo,
    character: Instance<'_>,
) -> CharacterHealth {
    let Some(humanoid) = character.find_class("Humanoid").ok().flatten() else {
        return CharacterHealth::default();
    };

    CharacterHealth {
        current: read_value::<f32>(process, humanoid.address + offsets::humanoid::HEALTH)
            .ok()
            .filter(|value| value.is_finite()),
        maximum: read_value::<f32>(process, humanoid.address + offsets::humanoid::MAX_HEALTH)
            .ok()
            .filter(|value| value.is_finite() && *value > 0.0),
    }
}
