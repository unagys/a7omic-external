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
