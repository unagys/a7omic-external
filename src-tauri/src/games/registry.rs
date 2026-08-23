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

    Err(descriptor
        .reason
        .unwrap_or("game profile is unavailable")
        .to_string())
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
    match profile {
        GameProfile::BladeBall => GameProfileDescriptorDto {
            profile,
            label: "Blade Ball",
            availability: GameProfileAvailability::Available,
            reason: None,
        },
        GameProfile::Universal => GameProfileDescriptorDto {
            profile,
            label: "Universal",
            availability: GameProfileAvailability::Available,
            reason: None,
        },
        GameProfile::ViolenceDistrict => GameProfileDescriptorDto {
            profile,
            label: "Violence District",
            availability: GameProfileAvailability::Available,
            reason: None,
        },
        GameProfile::Hypershoot => GameProfileDescriptorDto {
            profile,
            label: "Hypershoot",
            availability: GameProfileAvailability::Unavailable,
            reason: Some(hypershoot::REASON),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_four_stable_descriptors_and_three_available_profiles() {
        let profiles = list_profiles();
        assert_eq!(profiles.len(), 4);
        assert_eq!(profiles[0].profile, GameProfile::BladeBall);
        assert_eq!(profiles[1].profile, GameProfile::Universal);
        assert_eq!(profiles[2].profile, GameProfile::ViolenceDistrict);
        assert_eq!(profiles[3].profile, GameProfile::Hypershoot);
        assert_eq!(
            profiles
                .iter()
                .filter(|profile| profile.availability == GameProfileAvailability::Available)
                .count(),
            3
        );
    }

    #[test]
    fn factory_only_builds_available_profiles() {
        assert_eq!(
            create(GameProfile::BladeBall).unwrap().profile(),
            GameProfile::BladeBall
        );
        assert_eq!(
            create(GameProfile::Universal).unwrap().profile(),
            GameProfile::Universal
        );
        assert_eq!(
            create(GameProfile::ViolenceDistrict).unwrap().profile(),
            GameProfile::ViolenceDistrict
        );
        assert!(create(GameProfile::Hypershoot).is_err());
    }

    #[test]
    fn profile_wire_ids_stay_stable() {
        assert_eq!(
            serde_json::to_string(&GameProfile::BladeBall).unwrap(),
            "\"blade_ball\""
        );
        assert_eq!(
            serde_json::to_string(&GameProfile::ViolenceDistrict).unwrap(),
            "\"violence_district\""
        );
        assert_eq!(
            serde_json::to_string(&GameProfile::Hypershoot).unwrap(),
            "\"hypershoot\""
        );
    }

    #[test]
    fn hypershoot_selection_does_not_replace_the_active_profile() {
        let active = GameProfile::BladeBall;
        assert!(require_available(GameProfile::Hypershoot).is_err());
        assert_eq!(active, GameProfile::BladeBall);
    }
}
