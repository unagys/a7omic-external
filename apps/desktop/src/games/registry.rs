use serde::Serialize;

use crate::games::runtime::GameRuntime;
use crate::games::{bladeball, hypershoot, universal, violence_district};
use crate::state::GameProfile;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum GameProfileAvailability {
    Available,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub(crate) struct GameProfileDescriptorDto {
    pub profile: GameProfile,
    pub label: &'static str,
    pub availability: GameProfileAvailability,
    pub reason: Option<&'static str>,
}

pub(crate) fn list_profiles() -> Vec<GameProfileDescriptorDto> {

    vec![
        descriptor(GameProfile::BladeBall),
        descriptor(GameProfile::Universal),
        descriptor(GameProfile::ViolenceDistrict),
        descriptor(GameProfile::Hypershoot),
    ]

}

pub(crate) fn require_available(profile: GameProfile) -> Result<(), String> {

    let descriptor = descriptor(profile);
    if descriptor.availability == GameProfileAvailability::Available {
        return Ok(());
    }

    Err(descriptor.reason.unwrap_or("game profile is unavailable").to_string())

}

pub(crate) fn create(profile: GameProfile) -> Result<Box<dyn GameRuntime>, String> {

    require_available(profile)?;

    let game: Box<dyn GameRuntime> = match profile {

        GameProfile::BladeBall => Ok(Box::new(bladeball::Runtime) as Box<dyn GameRuntime>),
        GameProfile::Universal => Ok(Box::new(universal::Runtime) as Box<dyn GameRuntime>),
        GameProfile::ViolenceDistrict => {
            Ok(Box::new(violence_district::Runtime) as Box<dyn GameRuntime>)
        }
        GameProfile::Hypershoot => Err("game profile is unavailable".to_string()),

    }?;

    debug_assert_eq!(game.profile(), profile);

    Ok(game)

}

fn descriptor(profile: GameProfile) -> GameProfileDescriptorDto {

    let label = profile_label(profile);

    match profile {

        GameProfile::BladeBall => GameProfileDescriptorDto {
            profile,
            label,
            availability: GameProfileAvailability::Available,
            reason: None,
        },
        GameProfile::Universal => GameProfileDescriptorDto {
            profile,
            label,
            availability: GameProfileAvailability::Available,
            reason: None,
        },
        GameProfile::ViolenceDistrict => GameProfileDescriptorDto {
            profile,
            label,
            availability: GameProfileAvailability::Available,
            reason: None,
        },
        GameProfile::Hypershoot => GameProfileDescriptorDto {
            profile,
            label,
            availability: GameProfileAvailability::Unavailable,
            reason: Some(hypershoot::reason),
        },

    }

}

pub(crate) fn profile_label(profile: GameProfile) -> &'static str {

    match profile {

        GameProfile::BladeBall => "Blade Ball",
        GameProfile::Hypershoot => "Hypershoot",
        GameProfile::Universal => "Universal",
        GameProfile::ViolenceDistrict => "Violence District",

    }

}

#[cfg(test)]
#[path = "../../tests/unit/games/registry/inline_tests.rs"]
mod tests;
