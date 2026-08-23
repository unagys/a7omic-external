use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use semver::Version;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::{Uuid, Variant, Version as UuidVersion};
use zeroize::Zeroize;

use crate::protocol::ServerPins;

const __LEASE_DOMAIN: &[u8] = b"A7MC-LEASE-V1";

pub struct ReleaseIdentity<'a> {
    pub script_id: Uuid,
    pub client_version: &'a str,
    pub build_id: &'a str,
    pub cipher_hash: [u8; 32],
}

pub struct InitResponse {
    pub session_id: Uuid,
    pub challenge: [u8; 32],
    pub pre_session_secret: [u8; 32],
    pub pre_session_expires_at_s: u64,
    pub server_time_s: u64,
    pub device_state: String,
    pub sign_thumbprint: Option<[u8; 32]>,
    pub wrap_thumbprint: Option<[u8; 32]>,
    pub release_id: Uuid,
    pub build_id: String,
    pub cipher_hash: [u8; 32],
    pub min_client_version: Version,
}

impl Drop for InitResponse {
    fn drop(&mut self) {
        self.challenge.zeroize();
        self.pre_session_secret.zeroize();
    }
}

pub struct Manifest {
    pub release_id: Uuid,
    pub build_id: String,
    pub core_nonce: [u8; 12],
    pub core_tag: [u8; 16],
    pub cipher_hash: [u8; 32],
    pub plain_hash: [u8; 32],
    pub min_client_version: Version,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaseClaims {
    pub session_id: Uuid,
    pub device_id: Uuid,
    pub generation: u64,
    pub release_id: Uuid,
    pub build_id: String,
    pub cipher_hash: [u8; 32],
    pub plain_hash: [u8; 32],
    pub min_client_version: Version,
    pub issued_at_s: u64,
    pub not_before_s: u64,
    pub expires_at_s: u64,
    pub sequence: u64,
}

pub struct StartResponse {
    pub device_id: Uuid,
    pub generation: u64,
    pub manifest: Manifest,
    pub server_sec1: [u8; 65],
    pub wrap_salt: [u8; 32],
    pub wrap_iv: [u8; 12],
    pub wrapped_ciphertext: [u8; 84],
    pub wrap_tag: [u8; 16],
    pub lease: Vec<u8>,
    pub lease_claims: LeaseClaims,
    pub lease_kid: String,
    pub lease_sig: [u8; 64],
    pub server_time_s: u64,
}

pub struct RefreshResponse {
    pub generation: u64,
    pub lease: Vec<u8>,
    pub lease_claims: LeaseClaims,
    pub lease_kid: String,
    pub lease_sig: [u8; 64],
    pub server_time_s: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorBody {
    pub machine_code: String,
    pub retryable: bool,
    pub retry_after_ms: u64,
    pub server_time_s: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorAction {
    Terminal,
    FreshInit,
    UpdateRequired,
    RetryWhileLeaseValid,
}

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
        URL_SAFE_NO_PAD.encode(sign_spki),
        "ecdh-p256",
        URL_SAFE_NO_PAD.encode(wrap_spki),
        "claimed"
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
        URL_SAFE_NO_PAD.encode(sign_spki),
        URL_SAFE_NO_PAD.encode(wrap_spki),
        release.client_version,
        release.build_id,
        URL_SAFE_NO_PAD.encode(release.cipher_hash)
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

pub fn parse_init_response(raw: &[u8]) -> Result<InitResponse, String> {
    let fields = fields(raw, 14)?;
    require_literal(&fields[0], 1u64, "init version")?;
    let session_id = parse_uuid(string(&fields[1], "session id")?)?;
    let challenge = decode_array(string(&fields[2], "challenge")?, "challenge")?;
    let pre_session_secret = decode_array(
        string(&fields[3], "pre-session secret")?,
        "pre-session secret",
    )?;
    let pre_session_expires_at_s = decimal(string(&fields[4], "pre-session expiry")?)?;
    let server_time_s = decimal(string(&fields[5], "server time")?)?;
    let device_state = string(&fields[6], "device state")?;
    if device_state != "new" && device_state != "known" {
        return Err("device state is invalid".to_string());
    }
    let sign_thumbprint =
        optional_array(string(&fields[7], "sign thumbprint")?, "sign thumbprint")?;
    let wrap_thumbprint =
        optional_array(string(&fields[8], "wrap thumbprint")?, "wrap thumbprint")?;
    match (device_state, sign_thumbprint, wrap_thumbprint) {
        ("new", None, None) | ("known", Some(_), Some(_)) => {}
        _ => return Err("device state identity is inconsistent".to_string()),
    }
    if string(&fields[9], "assurance")? != "claimed" {
        return Err("device assurance is invalid".to_string());
    }
    let release_id = parse_uuid(string(&fields[10], "release id")?)?;
    let build_id = string(&fields[11], "build id")?;
    require_token(build_id, "build id")?;
    let cipher_hash = decode_array(string(&fields[12], "cipher hash")?, "cipher hash")?;
    let min_client_version = require_semver(string(&fields[13], "minimum client version")?)?;
    if pre_session_expires_at_s <= server_time_s || pre_session_expires_at_s - server_time_s > 30 {
        return Err("pre-session lifetime is invalid".to_string());
    }
    Ok(InitResponse {
        session_id,
        challenge,
        pre_session_secret,
        pre_session_expires_at_s,
        server_time_s,
        device_state: device_state.to_string(),
        sign_thumbprint,
        wrap_thumbprint,
        release_id,
        build_id: build_id.to_string(),
        cipher_hash,
        min_client_version,
    })
}

pub fn parse_start_response(raw: &[u8]) -> Result<StartResponse, String> {
    let fields = fields(raw, 16)?;
    require_literal(&fields[0], 1u64, "start version")?;
    let device_id = parse_uuid(string(&fields[1], "device id")?)?;
    if string(&fields[2], "assurance")? != "claimed" {
        return Err("device assurance is invalid".to_string());
    }
    let generation = decimal(string(&fields[3], "generation")?)?;
    if generation == 0 {
        return Err("device generation is invalid".to_string());
    }
    let manifest_raw = decode(string(&fields[4], "manifest")?, "manifest")?;
    let manifest = parse_manifest(&manifest_raw)?;
    if string(&fields[5], "wrap algorithm")? != "p256-hkdf-sha256-aes256gcm-v1" {
        return Err("device wrap algorithm is invalid".to_string());
    }
    let server_sec1 = decode_array(
        string(&fields[6], "server ephemeral key")?,
        "server ephemeral key",
    )?;
    if server_sec1[0] != 4 {
        return Err("server ephemeral key is not uncompressed SEC1".to_string());
    }
    let wrap_salt = decode_array(string(&fields[7], "wrap salt")?, "wrap salt")?;
    let wrap_iv = decode_array(string(&fields[8], "wrap iv")?, "wrap iv")?;
    let wrapped_ciphertext = decode_array(
        string(&fields[9], "wrapped ciphertext")?,
        "wrapped ciphertext",
    )?;
    let wrap_tag = decode_array(string(&fields[10], "wrap tag")?, "wrap tag")?;
    let lease = decode(string(&fields[11], "lease")?, "lease")?;
    let lease_claims = parse_lease(&lease)?;
    let lease_kid = string(&fields[12], "lease kid")?;
    let _: [u8; 32] = decode_array(lease_kid, "lease kid")?;
    let lease_sig = decode_array(string(&fields[13], "lease signature")?, "lease signature")?;
    let server_time_s = decimal(string(&fields[14], "server time")?)?;
    let refresh_after_s = decimal(string(&fields[15], "refresh interval")?)?;
    if refresh_after_s != 30 {
        return Err("refresh interval is invalid".to_string());
    }
    Ok(StartResponse {
        device_id,
        generation,
        manifest,
        server_sec1,
        wrap_salt,
        wrap_iv,
        wrapped_ciphertext,
        wrap_tag,
        lease,
        lease_claims,
        lease_kid: lease_kid.to_string(),
        lease_sig,
        server_time_s,
    })
}

pub fn parse_refresh_response(raw: &[u8]) -> Result<RefreshResponse, String> {
    let fields = fields(raw, 8)?;
    require_literal(&fields[0], 1u64, "refresh version")?;
    if string(&fields[1], "refresh status")? != "ok" {
        return Err("refresh status is invalid".to_string());
    }
    let generation = decimal(string(&fields[2], "generation")?)?;
    if generation == 0 {
        return Err("device generation is invalid".to_string());
    }
    let lease = decode(string(&fields[3], "lease")?, "lease")?;
    let lease_claims = parse_lease(&lease)?;
    let lease_kid = string(&fields[4], "lease kid")?;
    let _: [u8; 32] = decode_array(lease_kid, "lease kid")?;
    let lease_sig = decode_array(string(&fields[5], "lease signature")?, "lease signature")?;
    let server_time_s = decimal(string(&fields[6], "server time")?)?;
    let refresh_after_s = decimal(string(&fields[7], "refresh interval")?)?;
    if refresh_after_s != 30 {
        return Err("refresh interval is invalid".to_string());
    }
    Ok(RefreshResponse {
        generation,
        lease,
        lease_claims,
        lease_kid: lease_kid.to_string(),
        lease_sig,
        server_time_s,
    })
}

pub fn parse_lease(raw: &[u8]) -> Result<LeaseClaims, String> {
    let fields = fields(raw, 14)?;
    require_literal(&fields[0], 1u64, "lease version")?;
    if string(&fields[1], "lease host")? != "ext.luaegis.net" {
        return Err("lease host is invalid".to_string());
    }
    let session_id = parse_uuid(string(&fields[2], "lease session id")?)?;
    let device_id = parse_uuid(string(&fields[3], "lease device id")?)?;
    let generation = decimal(string(&fields[4], "lease generation")?)?;
    let release_id = parse_uuid(string(&fields[5], "lease release id")?)?;
    let build_id = string(&fields[6], "lease build id")?;
    require_token(build_id, "lease build id")?;
    let cipher_hash = decode_array(
        string(&fields[7], "lease cipher hash")?,
        "lease cipher hash",
    )?;
    let plain_hash = decode_array(string(&fields[8], "lease plain hash")?, "lease plain hash")?;
    let min_client_version = require_semver(string(&fields[9], "lease minimum client version")?)?;
    let issued_at_s = decimal(string(&fields[10], "lease issue time")?)?;
    let not_before_s = decimal(string(&fields[11], "lease not-before time")?)?;
    let expires_at_s = decimal(string(&fields[12], "lease expiry time")?)?;
    let sequence = decimal(string(&fields[13], "lease sequence")?)?;
    if generation == 0 || sequence == 0 {
        return Err("lease generation or sequence is invalid".to_string());
    }
    let lifetime_s = expires_at_s
        .checked_sub(issued_at_s)
        .ok_or_else(|| "lease time window is invalid".to_string())?;
    if issued_at_s > not_before_s || not_before_s >= expires_at_s || lifetime_s > 90 {
        return Err("lease time window is invalid".to_string());
    }
    Ok(LeaseClaims {
        session_id,
        device_id,
        generation,
        release_id,
        build_id: build_id.to_string(),
        cipher_hash,
        plain_hash,
        min_client_version,
        issued_at_s,
        not_before_s,
        expires_at_s,
        sequence,
    })
}

#[path = "protocol_body_helpers.rs"]
mod helpers;
#[path = "protocol_body_validation.rs"]
mod validation;
use helpers::*;
pub use validation::*;

#[cfg(test)]
#[path = "protocol_body_tests.rs"]
mod protocol_body_tests;
