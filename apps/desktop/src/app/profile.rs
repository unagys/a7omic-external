use serde::Serialize;

use crate::protocol_body::AccountProfile;
use crate::settings::SecuritySettings;

#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct ProfileStateDto {
    pub session_since_s: Option<String>,
    pub profile_available: bool,
    pub identity_available: bool,

    pub discord_avatar_url: Option<String>,
    pub discord_display_name: Option<String>,
    pub discord_id: Option<String>,
    pub discord_username: Option<String>,

    pub license_available: bool,
    pub license_key: Option<String>,
    pub license_expires_at_s: Option<String>,

    pub account_created_at_s: Option<String>,
    pub streak_days: Option<u32>,
}

pub(crate) fn profile_state(
    session_since_s: Option<u64>,
    license_key: Option<String>,
    profile: Option<&AccountProfile>,
    security: &SecuritySettings,
) -> ProfileStateDto {

    let hidden = security.streamer_mode || security.hide_account_details;
    let key = (!hidden).then_some(license_key).flatten();
    let profile = (!hidden).then_some(profile).flatten();

    ProfileStateDto {
        session_since_s: (!hidden).then_some(session_since_s).flatten().map(|time| time.to_string()),
        profile_available: profile.is_some(),
        identity_available: profile.is_some_and(|profile| profile.discord_id.is_some()),

        discord_avatar_url: profile.and_then(|profile| profile.discord_avatar_url.clone()),
        discord_display_name: profile.and_then(|profile| profile.discord_display_name.clone()),
        discord_id: profile.and_then(|profile| profile.discord_id.clone()),
        discord_username: profile.and_then(|profile| profile.discord_username.clone()),

        license_available: key.is_some(),
        license_key: key,
        license_expires_at_s: profile.and_then(|profile| profile.license_expires_at_s.map(|time| time.to_string())),

        account_created_at_s: profile.and_then(|profile| profile.account_created_at_s.map(|time| time.to_string())),
        streak_days: None,
    }

}

#[cfg(test)]
#[path = "../../tests/unit/app/profile/inline_tests.rs"]
mod tests;
