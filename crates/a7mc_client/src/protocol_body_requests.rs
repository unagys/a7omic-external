use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::json;

use super::*;

pub fn init_request(
    release: &ReleaseIdentity<'_>,
    sign_spki: &[u8],
    wrap_spki: &[u8],
) -> Result<Vec<u8>, String> {
    validate_release(release)?;
    if sign_spki.len() != 91 || wrap_spki.len() != 91 {
        return Err("device public key length is invalid".to_string());
    }
    encode_body(json!([
        1,
        "a7mc-desktop",
        "1",
        release.script_id.to_string(),
        release.client_version,
        release.build_id,
        URL_SAFE_NO_PAD.encode(release.cipher_hash),
        "ecdsa-p256-sha256",
        STANDARD.encode(sign_spki),
        "ecdh-p256",
        STANDARD.encode(wrap_spki),
        "claimed"
    ]))
}

pub fn init_request_v2(
    release: &ReleaseIdentity<'_>,
    hardware_id: &[u8; 32],
    sign_spki: &[u8],
    wrap_spki: &[u8],
) -> Result<Vec<u8>, String> {
    validate_release(release)?;
    if sign_spki.len() != 91 || wrap_spki.len() != 91 {
        return Err("device public key length is invalid".to_string());
    }
    encode_body(json!([
        2,
        "a7mc-desktop",
        "1",
        release.script_id.to_string(),
        release.client_version,
        release.build_id,
        URL_SAFE_NO_PAD.encode(release.cipher_hash),
        "tpm-ek-sha256-v1",
        URL_SAFE_NO_PAD.encode(hardware_id),
        "ecdsa-p256-sha256",
        STANDARD.encode(sign_spki),
        "ecdh-p256",
        STANDARD.encode(wrap_spki),
        "claimed"
    ]))
}

pub fn init_request_v3(
    identity: &AuthIdentity<'_>,
    hardware_id: &[u8; 32],
    sign_spki: &[u8],
    wrap_spki: &[u8],
) -> Result<Vec<u8>, String> {
    validate_auth_identity(identity)?;
    if sign_spki.len() != 91 || wrap_spki.len() != 91 {
        return Err("device public key length is invalid".to_string());
    }
    encode_body(json!([
        3,
        "a7mc-desktop",
        "1",
        identity.script_id.to_string(),
        identity.client_version,
        identity.auth_build_id,
        URL_SAFE_NO_PAD.encode(identity.auth_binding_hash),
        "tpm-ek-sha256-v1",
        URL_SAFE_NO_PAD.encode(hardware_id),
        "ecdsa-p256-sha256",
        STANDARD.encode(sign_spki),
        "ecdh-p256",
        STANDARD.encode(wrap_spki),
        "claimed",
        identity.purpose.as_str(),
        identity.client_release_id.to_string(),
        identity.client_build_id
    ]))
}

pub fn start_request(
    challenge: &[u8; 32],
    sign_spki: &[u8],
    wrap_spki: &[u8],
    release: &ReleaseIdentity<'_>,
) -> Result<Vec<u8>, String> {
    validate_release(release)?;
    if sign_spki.len() != 91 || wrap_spki.len() != 91 {
        return Err("device public key length is invalid".to_string());
    }
    encode_body(json!([
        1,
        URL_SAFE_NO_PAD.encode(challenge),
        STANDARD.encode(sign_spki),
        STANDARD.encode(wrap_spki),
        release.client_version,
        release.build_id,
        URL_SAFE_NO_PAD.encode(release.cipher_hash)
    ]))
}

pub fn start_request_v2(
    challenge: &[u8; 32],
    hardware_id: &[u8; 32],
    sign_spki: &[u8],
    wrap_spki: &[u8],
    release: &ReleaseIdentity<'_>,
) -> Result<Vec<u8>, String> {
    validate_release(release)?;
    if sign_spki.len() != 91 || wrap_spki.len() != 91 {
        return Err("device public key length is invalid".to_string());
    }
    encode_body(json!([
        2,
        URL_SAFE_NO_PAD.encode(challenge),
        "tpm-ek-sha256-v1",
        URL_SAFE_NO_PAD.encode(hardware_id),
        STANDARD.encode(sign_spki),
        STANDARD.encode(wrap_spki),
        release.client_version,
        release.build_id,
        URL_SAFE_NO_PAD.encode(release.cipher_hash)
    ]))
}

pub fn start_request_v3(
    challenge: &[u8; 32],
    hardware_id: &[u8; 32],
    sign_spki: &[u8],
    wrap_spki: &[u8],
    identity: &AuthIdentity<'_>,
) -> Result<Vec<u8>, String> {
    validate_auth_identity(identity)?;
    if sign_spki.len() != 91 || wrap_spki.len() != 91 {
        return Err("device public key length is invalid".to_string());
    }
    encode_body(json!([
        3,
        URL_SAFE_NO_PAD.encode(challenge),
        "tpm-ek-sha256-v1",
        URL_SAFE_NO_PAD.encode(hardware_id),
        STANDARD.encode(sign_spki),
        STANDARD.encode(wrap_spki),
        identity.client_version,
        identity.auth_build_id,
        URL_SAFE_NO_PAD.encode(identity.auth_binding_hash),
        identity.purpose.as_str(),
        identity.client_release_id.to_string(),
        identity.client_build_id
    ]))
}

pub fn refresh_request(
    device_id: Uuid,
    generation: u64,
    prior_lease_hash: &[u8; 32],
    client_version: &str,
    build_id: &str,
) -> Result<Vec<u8>, String> {
    require_uuid(device_id)?;
    require_semver(client_version)?;
    require_token(build_id, "build id")?;
    if generation == 0 {
        return Err("device generation is invalid".to_string());
    }
    encode_body(json!([
        1,
        device_id.to_string(),
        generation.to_string(),
        URL_SAFE_NO_PAD.encode(prior_lease_hash),
        client_version,
        build_id
    ]))
}
