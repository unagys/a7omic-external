use serde::Serialize;

use crate::games::game_runtime::GameRuntime;
use crate::games::{universal, violence_district};
use crate::state::GameProfile;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum GameProfileAvailability {
    Available,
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
        descriptor(GameProfile::Universal),
        descriptor(GameProfile::Hypershot),
        descriptor(GameProfile::ViolenceDistrict),
    ]
}

pub(crate) fn require_available(profile: GameProfile) -> Result<(), String> {
    let _ = descriptor(profile);
    Ok(())
}

pub(crate) fn create(profile: GameProfile) -> Result<Box<dyn GameRuntime>, String> {
    require_available(profile)?;
    let game = match profile {
        GameProfile::Universal => Box::new(universal::Runtime::default()) as Box<dyn GameRuntime>,
        GameProfile::Hypershot => Box::new(universal::Runtime::for_profile(GameProfile::Hypershot))
            as Box<dyn GameRuntime>,
        GameProfile::ViolenceDistrict => {
            Box::new(violence_district::Runtime::default()) as Box<dyn GameRuntime>
        }
    };
    debug_assert_eq!(game.profile(), profile);
    Ok(game)
}

pub(crate) fn create_default() -> Result<Box<dyn GameRuntime>, String> {
    create(default_profile())
}

pub(crate) fn profile_for_identity(universe_id: Option<u64>) -> GameProfile {
    if universe_id == Some(violence_district::__universe_id) {
        GameProfile::ViolenceDistrict
    } else if universe_id == Some(universal::__hypershot::__universe_id) {
        GameProfile::Hypershot
    } else {
        default_profile()
    }
}

pub(crate) fn default_profile() -> GameProfile {
    GameProfile::Universal
}

fn descriptor(profile: GameProfile) -> GameProfileDescriptorDto {
    GameProfileDescriptorDto {
        profile,
        label: match profile {
            GameProfile::Universal => "Universal",
            GameProfile::Hypershot => "Hypershot",
            GameProfile::ViolenceDistrict => "Violence District",
        },
        availability: GameProfileAvailability::Available,
        reason: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_exposes_every_active_profile() {
        let profiles = list_profiles();

        assert_eq!(profiles.len(), 3);
        assert_eq!(profiles[0].profile, GameProfile::Universal);
        assert_eq!(profiles[0].availability, GameProfileAvailability::Available);
        assert_eq!(profiles[1].profile, GameProfile::Hypershot);
        assert_eq!(profiles[1].availability, GameProfileAvailability::Available);
        assert_eq!(profiles[2].profile, GameProfile::ViolenceDistrict);
        assert_eq!(profiles[2].availability, GameProfileAvailability::Available);
        assert_eq!(
            create(GameProfile::Universal).unwrap().profile(),
            GameProfile::Universal
        );
        assert_eq!(
            create(GameProfile::Hypershot).unwrap().profile(),
            GameProfile::Hypershot
        );
        assert_eq!(
            create(GameProfile::ViolenceDistrict).unwrap().profile(),
            GameProfile::ViolenceDistrict
        );
        assert_eq!(
            serde_json::to_string(&GameProfile::Hypershot).unwrap(),
            "\"hypershot\""
        );
        assert_eq!(
            serde_json::to_string(&GameProfile::ViolenceDistrict).unwrap(),
            "\"violence_district\""
        );
    }

    #[test]
    fn exact_violence_district_identity_selects_its_profile() {
        assert_eq!(
            profile_for_identity(Some(violence_district::__universe_id)),
            GameProfile::ViolenceDistrict
        );
        assert_eq!(profile_for_identity(None), GameProfile::Universal);
        assert_eq!(profile_for_identity(Some(1)), GameProfile::Universal);
    }

    #[test]
    fn exact_hypershot_identity_selects_its_profile() {
        assert_eq!(
            profile_for_identity(Some(universal::__hypershot::__universe_id)),
            GameProfile::Hypershot
        );
    }
}
