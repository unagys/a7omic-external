use super::*;
use serde_json::json;

fn profile() -> Value {

    json!([
        1,
        "123456789012345678",
        "user",
        "Display",
        "https://cdn.discordapp.com/avatars/123456789012345678/a_0123456789abcdef0123456789abcdef.webp?size=128",
        "1787700000",
        "1700000000"
    ])

}

#[test]
fn accepts_signed_profile_and_lifetime_without_identity() {

    let parsed = parse_account_profile(&profile()).unwrap();
    assert_eq!(parsed.discord_id.as_deref(), Some("123456789012345678"));
    assert_eq!(parsed.license_expires_at_s, Some(1_787_700_000));
    assert!(
        parse_account_profile(&json!([1, "", "", "", "", "", ""]))
            .unwrap()
            .license_expires_at_s
            .is_none()
    );

}

#[test]
fn rejects_identity_spoofing_and_unsafe_avatar_urls() {

    let mut value = profile();
    for id in ["012345678901234567", "1234567890123456", "18446744073709551616"] {

        value[1] = json!(id);
        assert!(parse_account_profile(&value).is_err(), "{id}");

    }
    let mut value = profile();
    for url in [
        "http://cdn.discordapp.com/embed/avatars/1.png",
        "https://cdn.discordapp.com.evil/embed/avatars/1.png",
        "https://cdn.discordapp.com/avatars/999999999999999999/0123456789abcdef0123456789abcdef.png",
        "https://media.discordapp.net/embed/avatars/6.png",
        "https://cdn.discordapp.com/embed/avatars/1.png?size=20",
        "https://cdn.discordapp.com/embed/avatars/1.png#fragment",
    ] {

        value[4] = json!(url);
        assert!(parse_account_profile(&value).is_err(), "{url}");

    }

}

#[test]
fn rejects_unsafe_names_and_noncanonical_times() {

    let mut value = profile();
    for name in ["bad\u{0001}name".to_string(), "bad\u{202e}name".to_string(), "é".repeat(65)] {

        value[2] = json!(name);
        assert!(parse_account_profile(&value).is_err());

    }
    let mut value = profile();
    for time in ["0", "01", "9007199254740992", "-1", "1.0"] {

        value[5] = json!(time);
        assert!(parse_account_profile(&value).is_err(), "{time}");

    }
    value[5] = json!(1);
    assert!(parse_account_profile(&value).is_err());

}
