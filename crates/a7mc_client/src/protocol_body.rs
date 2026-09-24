use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::{Uuid, Variant, Version as UuidVersion};
use zeroize::Zeroize;

use crate::protocol::ServerPins;

const __LEASE_DOMAIN: &[u8] = b"A7MC-LEASE-V1";
const __LEASE_V2_DOMAIN: &[u8] = b"A7MC-LEASE-V2";

pub struct ReleaseIdentity<'a> {
    pub script_id: Uuid,
    pub client_version: &'a str,
    pub build_id: &'a str,
    pub cipher_hash: [u8; 32],
}

pub struct AuthIdentity<'a> {
    pub script_id: Uuid,
    pub client_version: &'a str,
    pub auth_release_id: Uuid,
    pub auth_build_id: &'a str,
    pub auth_binding_hash: [u8; 32],
    pub client_release_id: Uuid,
    pub client_build_id: &'a str,
    pub purpose: AuthPurpose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthPurpose {
    Runtime,
    Bootstrapper,
}

impl AuthPurpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Runtime => "runtime",
            Self::Bootstrapper => "bootstrapper",
        }
    }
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

pub struct BootstrapperStartResponse {
    pub device_id: Uuid,
    pub generation: u64,
    pub server_sec1: [u8; 65],
    pub wrap_salt: [u8; 32],
    pub wrap_iv: [u8; 12],
    pub wrapped_session_ciphertext: [u8; 52],
    pub wrap_tag: [u8; 16],
    pub lease: Vec<u8>,
    pub lease_claims: LeaseClaimsV2,
    pub lease_kid: String,
    pub lease_sig: [u8; 64],
    pub server_time_s: u64,
    pub profile: AccountProfile,
}

pub struct RuntimeStartResponseV3 {
    pub device_id: Uuid,
    pub generation: u64,
    pub manifest: Manifest,
    pub server_sec1: [u8; 65],
    pub wrap_salt: [u8; 32],
    pub wrap_iv: [u8; 12],
    pub wrapped_ciphertext: [u8; 84],
    pub wrap_tag: [u8; 16],
    pub lease: Vec<u8>,
    pub lease_claims: LeaseClaimsV2,
    pub lease_kid: String,
    pub lease_sig: [u8; 64],
    pub server_time_s: u64,
    pub profile: AccountProfile,
}

pub struct RefreshResponse {
    pub generation: u64,
    pub lease: Vec<u8>,
    pub lease_claims: LeaseClaims,
    pub lease_kid: String,
    pub lease_sig: [u8; 64],
    pub server_time_s: u64,
}

pub struct RefreshResponseV2 {
    pub generation: u64,
    pub lease: Vec<u8>,
    pub lease_claims: LeaseClaimsV2,
    pub lease_kid: String,
    pub lease_sig: [u8; 64],
    pub server_time_s: u64,
    pub profile: AccountProfile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountProfile {
    pub discord_id: Option<String>,
    pub discord_username: Option<String>,
    pub discord_display_name: Option<String>,
    pub discord_avatar_url: Option<String>,
    pub license_expires_at_s: Option<u64>,
    pub account_created_at_s: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaseClaimsV2 {
    pub session_id: Uuid,
    pub device_id: Uuid,
    pub generation: u64,
    pub auth_release_id: Uuid,
    pub auth_build_id: String,
    pub auth_binding_hash: [u8; 32],
    pub plain_hash: Option<[u8; 32]>,
    pub min_client_version: Version,
    pub issued_at_s: u64,
    pub not_before_s: u64,
    pub expires_at_s: u64,
    pub sequence: u64,
    pub purpose: AuthPurpose,
    pub client_release_id: Uuid,
    pub client_build_id: String,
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

fn validate_auth_identity(identity: &AuthIdentity<'_>) -> Result<(), String> {
    require_uuid(identity.script_id)?;
    require_uuid(identity.auth_release_id)?;
    require_uuid(identity.client_release_id)?;
    require_semver(identity.client_version)?;
    require_token(identity.auth_build_id, "auth build id")?;
    require_token(identity.client_build_id, "client build id")?;
    Ok(())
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

pub fn parse_bootstrapper_start_response(raw: &[u8]) -> Result<BootstrapperStartResponse, String> {
    let fields = fields(raw, 17)?;
    require_literal(&fields[0], 4u64, "bootstrapper start version")?;
    let device_id = parse_uuid(string(&fields[1], "device id")?)?;
    if string(&fields[2], "assurance")? != "claimed" {
        return Err("device assurance is invalid".to_string());
    }
    let generation = decimal(string(&fields[3], "generation")?)?;
    if generation == 0 || string(&fields[4], "purpose")? != "bootstrapper" {
        return Err("bootstrapper session identity is invalid".to_string());
    }
    if string(&fields[5], "session wrap algorithm")? != "p256-hkdf-sha256-aes256gcm-session-v1" {
        return Err("session wrap algorithm is invalid".to_string());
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
    let wrapped_session_ciphertext = decode_array(
        string(&fields[9], "wrapped session ciphertext")?,
        "wrapped session ciphertext",
    )?;
    let wrap_tag = decode_array(string(&fields[10], "wrap tag")?, "wrap tag")?;
    let lease = decode(string(&fields[11], "lease")?, "lease")?;
    let lease_claims = parse_lease_v2(&lease)?;
    if lease_claims.purpose != AuthPurpose::Bootstrapper {
        return Err("bootstrapper lease purpose is invalid".to_string());
    }
    let lease_kid = string(&fields[12], "lease kid")?;
    let _: [u8; 32] = decode_array(lease_kid, "lease kid")?;
    let lease_sig = decode_array(string(&fields[13], "lease signature")?, "lease signature")?;
    let server_time_s = decimal(string(&fields[14], "server time")?)?;
    if decimal(string(&fields[15], "refresh interval")?)? != 30 {
        return Err("refresh interval is invalid".to_string());
    }
    let profile = parse_account_profile(&fields[16])?;
    Ok(BootstrapperStartResponse {
        device_id,
        generation,
        server_sec1,
        wrap_salt,
        wrap_iv,
        wrapped_session_ciphertext,
        wrap_tag,
        lease,
        lease_claims,
        lease_kid: lease_kid.to_string(),
        lease_sig,
        server_time_s,
        profile,
    })
}

pub fn parse_runtime_start_response_v3(raw: &[u8]) -> Result<RuntimeStartResponseV3, String> {
    let fields = fields(raw, 17)?;
    require_literal(&fields[0], 3u64, "start version")?;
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
    let lease_claims = parse_lease_v2(&lease)?;
    if lease_claims.purpose != AuthPurpose::Runtime {
        return Err("runtime lease purpose is invalid".to_string());
    }
    let lease_kid = string(&fields[12], "lease kid")?;
    let _: [u8; 32] = decode_array(lease_kid, "lease kid")?;
    let lease_sig = decode_array(string(&fields[13], "lease signature")?, "lease signature")?;
    let server_time_s = decimal(string(&fields[14], "server time")?)?;
    if decimal(string(&fields[15], "refresh interval")?)? != 30 {
        return Err("refresh interval is invalid".to_string());
    }
    let profile = parse_account_profile(&fields[16])?;
    Ok(RuntimeStartResponseV3 {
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
        profile,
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

pub fn parse_refresh_response_v2(raw: &[u8]) -> Result<RefreshResponseV2, String> {
    let fields = fields(raw, 9)?;
    require_literal(&fields[0], 2u64, "refresh version")?;
    if string(&fields[1], "refresh status")? != "ok" {
        return Err("refresh status is invalid".to_string());
    }
    let generation = decimal(string(&fields[2], "generation")?)?;
    if generation == 0 {
        return Err("device generation is invalid".to_string());
    }
    let lease = decode(string(&fields[3], "lease")?, "lease")?;
    let lease_claims = parse_lease_v2(&lease)?;
    let lease_kid = string(&fields[4], "lease kid")?;
    let _: [u8; 32] = decode_array(lease_kid, "lease kid")?;
    let lease_sig = decode_array(string(&fields[5], "lease signature")?, "lease signature")?;
    let server_time_s = decimal(string(&fields[6], "server time")?)?;
    if decimal(string(&fields[7], "refresh interval")?)? != 30 {
        return Err("refresh interval is invalid".to_string());
    }
    let profile = parse_account_profile(&fields[8])?;
    Ok(RefreshResponseV2 {
        generation,
        lease,
        lease_claims,
        lease_kid: lease_kid.to_string(),
        lease_sig,
        server_time_s,
        profile,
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

pub fn parse_lease_v2(raw: &[u8]) -> Result<LeaseClaimsV2, String> {
    let fields = fields(raw, 17)?;
    require_literal(&fields[0], 2u64, "lease version")?;
    if string(&fields[1], "lease host")? != "ext.luaegis.net" {
        return Err("lease host is invalid".to_string());
    }
    let session_id = parse_uuid(string(&fields[2], "lease session id")?)?;
    let device_id = parse_uuid(string(&fields[3], "lease device id")?)?;
    let generation = decimal(string(&fields[4], "lease generation")?)?;
    let auth_release_id = parse_uuid(string(&fields[5], "auth release id")?)?;
    let auth_build_id = string(&fields[6], "auth build id")?;
    require_token(auth_build_id, "auth build id")?;
    let auth_binding_hash = decode_array(
        string(&fields[7], "auth binding hash")?,
        "auth binding hash",
    )?;
    let purpose = match string(&fields[14], "lease purpose")? {
        "runtime" => AuthPurpose::Runtime,
        "bootstrapper" => AuthPurpose::Bootstrapper,
        _ => return Err("lease purpose is invalid".to_string()),
    };
    let plain_hash_text = string(&fields[8], "plain hash")?;
    let plain_hash = match purpose {
        AuthPurpose::Bootstrapper if plain_hash_text.is_empty() => None,
        AuthPurpose::Runtime if !plain_hash_text.is_empty() => {
            Some(decode_array(plain_hash_text, "plain hash")?)
        }
        _ => return Err("lease plain hash is invalid for its purpose".to_string()),
    };
    let min_client_version = require_semver(string(&fields[9], "minimum client version")?)?;
    let issued_at_s = decimal(string(&fields[10], "lease issue time")?)?;
    let not_before_s = decimal(string(&fields[11], "lease not-before time")?)?;
    let expires_at_s = decimal(string(&fields[12], "lease expiry time")?)?;
    let sequence = decimal(string(&fields[13], "lease sequence")?)?;
    let client_release_id = parse_uuid(string(&fields[15], "client release id")?)?;
    let client_build_id = string(&fields[16], "client build id")?;
    require_token(client_build_id, "client build id")?;
    if generation == 0 || sequence == 0 {
        return Err("lease generation or sequence is invalid".to_string());
    }
    let lifetime_s = expires_at_s
        .checked_sub(issued_at_s)
        .ok_or_else(|| "lease time window is invalid".to_string())?;
    if issued_at_s > not_before_s || not_before_s >= expires_at_s || lifetime_s > 90 {
        return Err("lease time window is invalid".to_string());
    }
    Ok(LeaseClaimsV2 {
        session_id,
        device_id,
        generation,
        auth_release_id,
        auth_build_id: auth_build_id.to_string(),
        auth_binding_hash,
        plain_hash,
        min_client_version,
        issued_at_s,
        not_before_s,
        expires_at_s,
        sequence,
        purpose,
        client_release_id,
        client_build_id: client_build_id.to_string(),
    })
}

#[path = "protocol_body_helpers.rs"]
mod helpers;
#[path = "protocol_body_profile.rs"]
mod profile;
#[path = "protocol_body_requests.rs"]
mod requests;
#[path = "protocol_body_validation.rs"]
mod validation;
use helpers::*;
use profile::*;
pub use requests::*;
pub use validation::*;

#[cfg(test)]
#[path = "protocol_body_tests.rs"]
mod protocol_body_tests;
