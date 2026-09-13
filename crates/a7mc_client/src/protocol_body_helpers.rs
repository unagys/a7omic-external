use super::*;

pub(super) fn parse_manifest(raw: &[u8]) -> Result<Manifest, String> {
    let fields = fields(raw, 9)?;
    require_literal(&fields[0], 1u64, "manifest version")?;
    let release_id = parse_uuid(string(&fields[1], "release id")?)?;
    let build_id = string(&fields[2], "build id")?;
    require_token(build_id, "build id")?;
    if string(&fields[3], "core algorithm")? != "aes-256-gcm" {
        return Err("core algorithm is invalid".to_string());
    }
    Ok(Manifest {
        release_id,
        build_id: build_id.to_string(),
        core_nonce: decode_array(string(&fields[4], "core nonce")?, "core nonce")?,
        core_tag: decode_array(string(&fields[5], "core tag")?, "core tag")?,
        cipher_hash: decode_array(string(&fields[6], "core cipher hash")?, "core cipher hash")?,
        plain_hash: decode_array(string(&fields[7], "core plain hash")?, "core plain hash")?,
        min_client_version: require_semver(string(&fields[8], "minimum client version")?)?,
    })
}

pub(super) fn validate_lease_time(lease: &LeaseClaims, server_time_s: u64) -> Result<(), String> {
    if lease.issued_at_s > server_time_s
        || lease.not_before_s > server_time_s
        || server_time_s >= lease.expires_at_s
    {
        return Err("signed lease is not live at the signed server time".to_string());
    }
    Ok(())
}

pub(super) fn push_lp(output: &mut Vec<u8>, value: &[u8]) -> Result<(), String> {
    let length = u32::try_from(value.len()).map_err(|_| "lease field is too large".to_string())?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}

pub(super) fn validate_release(release: &ReleaseIdentity<'_>) -> Result<(), String> {
    require_uuid(release.script_id)?;
    require_semver(release.client_version)?;
    require_token(release.build_id, "build id")?;
    Ok(())
}

pub(super) fn encode_body(value: Value) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&value).map_err(|_| "protocol body serialization failed".to_string())
}

pub(super) fn fields(raw: &[u8], length: usize) -> Result<Vec<Value>, String> {
    require_canonical_array(raw, "body")?;
    let value: Value =
        serde_json::from_slice(raw).map_err(|_| "protocol body JSON is invalid".to_string())?;
    value
        .as_array()
        .filter(|fields| fields.len() == length)
        .cloned()
        .ok_or_else(|| "protocol body shape is invalid".to_string())
}

pub(super) fn require_canonical_array(raw: &[u8], field: &str) -> Result<(), String> {
    let value: Value =
        serde_json::from_slice(raw).map_err(|_| format!("{field} JSON is invalid"))?;
    if !value.is_array()
        || serde_json::to_vec(&value).map_err(|_| format!("{field} is invalid"))? != raw
    {
        return Err(format!("{field} is not a canonical array"));
    }
    Ok(())
}

pub(super) fn string<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    let value = value
        .as_str()
        .ok_or_else(|| format!("{field} type is invalid"))?;
    if !value.is_ascii() {
        return Err(format!("{field} must be ASCII"));
    }
    Ok(value)
}

pub(super) fn require_literal(value: &Value, expected: u64, field: &str) -> Result<(), String> {
    if value.as_u64() != Some(expected) {
        return Err(format!("{field} is invalid"));
    }
    Ok(())
}

pub(super) fn decimal(value: &str) -> Result<u64, String> {
    if value.is_empty()
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("decimal field is not minimal".to_string());
    }
    value
        .parse()
        .map_err(|_| "decimal field is out of range".to_string())
}

pub(super) fn decode(value: &str, field: &str) -> Result<Vec<u8>, String> {
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| format!("{field} base64url is invalid"))?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(format!("{field} base64url is not canonical"));
    }
    Ok(decoded)
}

pub(super) fn decode_array<const N: usize>(value: &str, field: &str) -> Result<[u8; N], String> {
    decode(value, field)?
        .try_into()
        .map_err(|_| format!("{field} length is invalid"))
}

pub(super) fn optional_array<const N: usize>(
    value: &str,
    field: &str,
) -> Result<Option<[u8; N]>, String> {
    if value.is_empty() {
        Ok(None)
    } else {
        decode_array(value, field).map(Some)
    }
}

pub(super) fn parse_uuid(value: &str) -> Result<Uuid, String> {
    let parsed = Uuid::parse_str(value).map_err(|_| "UUID is invalid".to_string())?;
    require_uuid(parsed)?;
    if parsed.to_string() != value {
        return Err("UUID is not canonical".to_string());
    }
    Ok(parsed)
}

pub(super) fn require_uuid(value: Uuid) -> Result<(), String> {
    if value.get_variant() != Variant::RFC4122 || value.get_version() != Some(UuidVersion::Random) {
        return Err("UUID must be RFC 4122 version 4".to_string());
    }
    Ok(())
}

pub(super) fn require_semver(value: &str) -> Result<Version, String> {
    let version = Version::parse(value).map_err(|_| "semantic version is invalid".to_string())?;
    if version.to_string() != value {
        return Err("semantic version is not canonical".to_string());
    }
    Ok(version)
}

pub(super) fn require_token(value: &str, field: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(format!("{field} is invalid"));
    }
    Ok(())
}
