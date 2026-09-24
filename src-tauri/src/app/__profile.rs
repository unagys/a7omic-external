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

/**BEGIN profile_state */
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
mod tests {
    use super::*;

    #[test]
    fn profile_exposes_only_verified_session_facts() {

        let profile = profile_state(Some(1_000), Some("SAVED-KEY".to_string()), None, &SecuritySettings::default());

        assert_eq!(profile.session_since_s.as_deref(), Some("1000"));
        assert_eq!(profile.license_key.as_deref(), Some("SAVED-KEY"));
        assert!(profile.license_available);
        assert!(!profile.identity_available);
        assert!(profile.discord_username.is_none());
        assert!(profile.discord_id.is_none());
        assert!(profile.streak_days.is_none());

    }

    #[test]
    fn privacy_flags_redact_profile_before_serialization() {

        let signed = AccountProfile {
            discord_id: Some("123456789012345678".to_string()),
            discord_username: Some("signed-user".to_string()),
            discord_display_name: Some("Signed User".to_string()),
            discord_avatar_url: Some("https://cdn.discordapp.com/embed/avatars/1.png".to_string()),
            license_expires_at_s: Some(1_234),
            account_created_at_s: Some(900),
        };
        for security in [
            SecuritySettings { hide_account_details: true, ..SecuritySettings::default() },
            SecuritySettings { streamer_mode: true, ..SecuritySettings::default() },
        ] {
            let profile = profile_state(Some(1_000), Some("SAVED-KEY".to_string()), Some(&signed), &security);
            let json = serde_json::to_string(&profile).unwrap();

            assert!(profile.session_since_s.is_none());
            assert!(profile.license_key.is_none());
            assert!(!profile.license_available);
            assert!(!profile.profile_available);
            assert!(!profile.identity_available);
            assert!(!json.contains("SAVED-KEY"));
            assert!(!json.contains("1000"));
            assert!(!json.contains("signed-user"));
            assert!(!json.contains("1234"));
        }

    }

    #[test]
    fn signed_profile_distinguishes_lifetime_from_missing_profile() {

        let signed = AccountProfile {
            discord_id: None,
            discord_username: None,
            discord_display_name: None,
            discord_avatar_url: None,
            license_expires_at_s: None,
            account_created_at_s: None,
        };
        let unknown = profile_state(None, None, None, &SecuritySettings::default());
        let lifetime = profile_state(None, None, Some(&signed), &SecuritySettings::default());

        assert!(!unknown.profile_available);
        assert!(lifetime.profile_available);
        assert!(!lifetime.identity_available);
        assert!(lifetime.license_expires_at_s.is_none());

    }
}
