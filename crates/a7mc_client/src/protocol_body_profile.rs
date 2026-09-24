use super::*;

const __MAX_PROFILE_TIME_S: u64 = 9_007_199_254_740_991;

pub(super) fn parse_account_profile(value: &Value) -> Result<AccountProfile, String> {
    let fields = value
        .as_array()
        .filter(|fields| fields.len() == 7)
        .ok_or_else(|| "account profile shape is invalid".to_string())?;
    require_literal(&fields[0], 1, "account profile version")?;
    let discord_id = optional_id(&fields[1])?;
    let discord_username = optional_name(&fields[2], "discord username")?;
    let discord_display_name = optional_name(&fields[3], "discord display name")?;
    let discord_avatar_url = optional_avatar(&fields[4], discord_id.as_deref())?;
    if discord_id.is_none()
        && (discord_username.is_some()
            || discord_display_name.is_some()
            || discord_avatar_url.is_some())
    {
        return Err("discord identity is incomplete".to_string());
    }
    let license_expires_at_s = optional_time(&fields[5], "license expiry")?;
    let account_created_at_s = optional_time(&fields[6], "account creation time")?;
    Ok(AccountProfile {
        discord_id,
        discord_username,
        discord_display_name,
        discord_avatar_url,
        license_expires_at_s,
        account_created_at_s,
    })
}

fn optional_id(value: &Value) -> Result<Option<String>, String> {
    let value = string(value, "discord id")?;
    if value.is_empty() {
        return Ok(None);
    }
    if !(17..=20).contains(&value.len()) || decimal(value).is_err() {
        return Err("discord id is invalid".to_string());
    }
    Ok(Some(value.to_string()))
}

fn optional_name(value: &Value, field: &str) -> Result<Option<String>, String> {
    let value = value
        .as_str()
        .ok_or_else(|| format!("{field} type is invalid"))?;
    if value.is_empty() {
        return Ok(None);
    }
    if value.len() > 128
        || value.chars().any(|character| {
            character.is_control()
                || matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return Err(format!("{field} is invalid"));
    }
    Ok(Some(value.to_string()))
}

fn optional_time(value: &Value, field: &str) -> Result<Option<u64>, String> {
    let value = string(value, field)?;
    if value.is_empty() {
        return Ok(None);
    }
    let time = decimal(value)?;
    if time == 0 || time > __MAX_PROFILE_TIME_S {
        return Err(format!("{field} is invalid"));
    }
    Ok(Some(time))
}

fn optional_avatar(value: &Value, discord_id: Option<&str>) -> Result<Option<String>, String> {
    let value = string(value, "discord avatar url")?;
    if value.is_empty() {
        return Ok(None);
    }
    if value.len() > 2048 {
        return Err("discord avatar url is invalid".to_string());
    }
    let path = value
        .strip_prefix("https://cdn.discordapp.com")
        .or_else(|| value.strip_prefix("https://media.discordapp.net"))
        .ok_or_else(|| "discord avatar url is invalid".to_string())?;
    let (path, query) = path.split_once('?').map_or((path, None), |(path, query)| (path, Some(query)));
    if let Some(query) = query {
        let size = query
            .strip_prefix("size=")
            .ok_or_else(|| "discord avatar size is invalid".to_string())?;
        if !matches!(size, "16" | "32" | "64" | "128" | "256" | "512" | "1024" | "2048" | "4096") {
            return Err("discord avatar size is invalid".to_string());
        }
    }
    let valid = if let Some(index) = path.strip_prefix("/embed/avatars/") {
        matches!(index, "0.png" | "1.png" | "2.png" | "3.png" | "4.png" | "5.png")
    } else if let Some((id, file)) = path.strip_prefix("/avatars/").and_then(|path| path.split_once('/')) {
        let (hash, extension) = file.rsplit_once('.').unwrap_or(("", ""));
        let hash = hash.strip_prefix("a_").unwrap_or(hash);
        Some(id) == discord_id
            && hash.len() == 32
            && hash.bytes().all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
            && matches!(extension, "png" | "webp" | "gif" | "jpg" | "jpeg")
    } else {
        false
    };
    if !valid {
        return Err("discord avatar url is invalid".to_string());
    }
    Ok(Some(value.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn profile() -> Value {
        json!([1, "123456789012345678", "user", "Display", "https://cdn.discordapp.com/avatars/123456789012345678/a_0123456789abcdef0123456789abcdef.webp?size=128", "1787700000", "1700000000"])
    }

    #[test]
    fn accepts_signed_profile_and_lifetime_without_identity() {
        let parsed = parse_account_profile(&profile()).unwrap();
        assert_eq!(parsed.discord_id.as_deref(), Some("123456789012345678"));
        assert_eq!(parsed.license_expires_at_s, Some(1_787_700_000));
        assert!(parse_account_profile(&json!([1, "", "", "", "", "", ""])).unwrap().license_expires_at_s.is_none());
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
}
