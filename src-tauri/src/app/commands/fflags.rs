use crate::games::registry;
use crate::services::fastflags;
use crate::settings::{AppSettings, FastFlagSettings};
use crate::state::GameProfile;
use crate::state::SharedState;

fn effective_settings(
    settings: &AppSettings,
    selected: Option<GameProfile>,
) -> Result<FastFlagSettings, String> {
    let profile = match selected {
        Some(profile) => registry::create(profile)?.fastflags(settings),
        None => settings.universal.fastflags.as_fastflags(),
    };
    Ok(fastflags::merge_global(
        profile,
        &settings.universal.fastflags,
    ))
}

pub(super) fn configured_fastflag_values(
    state: &SharedState,
) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    state.read(|current| {
        let settings = effective_settings(&current.settings, current.selected_game)?;
        fastflags::configured_values(&settings)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_profile_previews_universal_settings() {
        let mut settings = AppSettings::default();
        settings.universal.fastflags.gray_sky = true;
        let first = effective_settings(&settings, None).unwrap();
        let second = effective_settings(&settings, None).unwrap();
        assert_eq!(first, second);
        assert!(first.gray_sky);
        assert_eq!(
            fastflags::configured_values(&first),
            fastflags::configured_values(&second)
        );
    }

    #[test]
    fn selected_profile_keeps_its_preset_settings() {
        let mut settings = AppSettings::default();
        settings.fastflags.fps_boost = true;
        settings.universal.fastflags.gray_sky = true;
        let bladeball = effective_settings(&settings, Some(GameProfile::BladeBall)).unwrap();
        assert!(bladeball.fps_boost);
        assert!(!bladeball.gray_sky);
    }
}
