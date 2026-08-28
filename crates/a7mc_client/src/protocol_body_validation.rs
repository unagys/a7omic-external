use super::helpers::*;
use super::*;

pub fn validate_init_binding(
    response: &InitResponse,
    release: &ReleaseIdentity<'_>,
    sign_spki: &[u8],
    wrap_spki: &[u8],
) -> Result<(), String> {
    validate_release(release)?;
    if response.build_id != release.build_id
        || response.cipher_hash != release.cipher_hash
        || response.min_client_version > require_semver(release.client_version)?
    {
        return Err("init response release identity does not match this client".to_string());
    }
    let sign_thumbprint: [u8; 32] = Sha256::digest(sign_spki).into();
    let wrap_thumbprint: [u8; 32] = Sha256::digest(wrap_spki).into();
    match response.device_state.as_str() {
        "new" if response.sign_thumbprint.is_none() && response.wrap_thumbprint.is_none() => Ok(()),
        "known"
            if response.sign_thumbprint == Some(sign_thumbprint)
                && response.wrap_thumbprint == Some(wrap_thumbprint) =>
        {
            Ok(())
        }
        "known" => Err("bound device public keys do not match this device".to_string()),
        _ => Err("init device state is inconsistent".to_string()),
    }
}

pub fn validate_init_binding_v3(
    response: &InitResponse,
    identity: &AuthIdentity<'_>,
    sign_spki: &[u8],
    wrap_spki: &[u8],
) -> Result<(), String> {
    validate_auth_identity(identity)?;
    if response.release_id != identity.auth_release_id
        || response.build_id != identity.auth_build_id
        || response.cipher_hash != identity.auth_binding_hash
        || response.min_client_version > require_semver(identity.client_version)?
    {
        return Err("init response auth identity does not match this client".to_string());
    }
    let sign_thumbprint: [u8; 32] = Sha256::digest(sign_spki).into();
    let wrap_thumbprint: [u8; 32] = Sha256::digest(wrap_spki).into();
    match response.device_state.as_str() {
        "new" if response.sign_thumbprint.is_none() && response.wrap_thumbprint.is_none() => Ok(()),
        "known"
            if response.sign_thumbprint == Some(sign_thumbprint)
                && response.wrap_thumbprint == Some(wrap_thumbprint) =>
        {
            Ok(())
        }
        "known" => Err("bound device public keys do not match this device".to_string()),
        _ => Err("init device state is inconsistent".to_string()),
    }
}

pub fn validate_bootstrapper_start_binding(
    response: &BootstrapperStartResponse,
    init: &InitResponse,
    identity: &AuthIdentity<'_>,
) -> Result<(), String> {
    validate_auth_identity(identity)?;
    let lease = &response.lease_claims;
    if identity.purpose != AuthPurpose::Bootstrapper
        || init.release_id != identity.auth_release_id
        || init.build_id != identity.auth_build_id
        || init.cipher_hash != identity.auth_binding_hash
        || lease.session_id != init.session_id
        || lease.device_id != response.device_id
        || lease.generation != response.generation
        || lease.auth_release_id != identity.auth_release_id
        || lease.auth_build_id != identity.auth_build_id
        || lease.auth_binding_hash != identity.auth_binding_hash
        || lease.plain_hash.is_some()
        || lease.purpose != AuthPurpose::Bootstrapper
        || lease.client_release_id != identity.client_release_id
        || lease.client_build_id != identity.client_build_id
        || lease.sequence != 1
    {
        return Err("bootstrapper start identities are not mutually bound".to_string());
    }
    if lease.min_client_version > require_semver(identity.client_version)? {
        return Err("client version is below the signed release minimum".to_string());
    }
    validate_lease_v2_time(lease, response.server_time_s)?;
    if response.server_time_s < init.server_time_s
        || response.server_time_s >= init.pre_session_expires_at_s
    {
        return Err("start response is outside the pre-session window".to_string());
    }
    Ok(())
}

pub fn validate_runtime_start_binding_v3(
    response: &RuntimeStartResponseV3,
    init: &InitResponse,
    identity: &AuthIdentity<'_>,
) -> Result<(), String> {
    validate_auth_identity(identity)?;
    let manifest = &response.manifest;
    let lease = &response.lease_claims;
    if identity.purpose != AuthPurpose::Runtime
        || init.release_id != identity.auth_release_id
        || init.build_id != identity.auth_build_id
        || init.cipher_hash != identity.auth_binding_hash
        || manifest.release_id != identity.auth_release_id
        || manifest.build_id != identity.auth_build_id
        || manifest.cipher_hash != identity.auth_binding_hash
        || lease.session_id != init.session_id
        || lease.device_id != response.device_id
        || lease.generation != response.generation
        || lease.auth_release_id != identity.auth_release_id
        || lease.auth_build_id != identity.auth_build_id
        || lease.auth_binding_hash != identity.auth_binding_hash
        || lease.plain_hash != Some(manifest.plain_hash)
        || lease.purpose != AuthPurpose::Runtime
        || lease.client_release_id != identity.client_release_id
        || lease.client_build_id != identity.client_build_id
        || lease.sequence != 1
    {
        return Err("runtime start identities are not mutually bound".to_string());
    }
    if manifest.min_client_version != init.min_client_version
        || manifest.min_client_version > require_semver(identity.client_version)?
        || lease.min_client_version != manifest.min_client_version
    {
        return Err("runtime minimum client version binding is invalid".to_string());
    }
    validate_lease_v2_time(lease, response.server_time_s)?;
    if response.server_time_s < init.server_time_s
        || response.server_time_s >= init.pre_session_expires_at_s
    {
        return Err("start response is outside the pre-session window".to_string());
    }
    Ok(())
}

pub fn validate_runtime_refresh_binding_v2(
    response: &RefreshResponseV2,
    previous: &LeaseClaimsV2,
    client_version: &str,
) -> Result<(), String> {
    let lease = &response.lease_claims;
    if previous.purpose != AuthPurpose::Runtime
        || lease.purpose != AuthPurpose::Runtime
        || response.generation != previous.generation
        || lease.session_id != previous.session_id
        || lease.device_id != previous.device_id
        || lease.generation != previous.generation
        || lease.auth_release_id != previous.auth_release_id
        || lease.auth_build_id != previous.auth_build_id
        || lease.auth_binding_hash != previous.auth_binding_hash
        || lease.plain_hash != previous.plain_hash
        || lease.client_release_id != previous.client_release_id
        || lease.client_build_id != previous.client_build_id
        || lease.sequence != previous.sequence.checked_add(1).unwrap_or_default()
    {
        return Err("runtime refresh identity or sequence changed".to_string());
    }
    if lease.min_client_version > require_semver(client_version)? {
        return Err("client version is below the refreshed lease minimum".to_string());
    }
    if response.server_time_s < previous.issued_at_s {
        return Err("refresh response server time rolled back".to_string());
    }
    validate_lease_v2_time(lease, response.server_time_s)
}

fn validate_lease_v2_time(lease: &LeaseClaimsV2, server_time_s: u64) -> Result<(), String> {
    if lease.issued_at_s > lease.not_before_s
        || lease.not_before_s > server_time_s
        || server_time_s >= lease.expires_at_s
    {
        return Err("lease is outside its signed time window".to_string());
    }
    Ok(())
}

pub fn validate_start_binding(
    response: &StartResponse,
    init: &InitResponse,
    release: &ReleaseIdentity<'_>,
) -> Result<(), String> {
    let client_version = require_semver(release.client_version)?;
    let manifest = &response.manifest;
    let lease = &response.lease_claims;
    if init.build_id != release.build_id
        || init.cipher_hash != release.cipher_hash
        || manifest.release_id != init.release_id
        || manifest.build_id != init.build_id
        || manifest.cipher_hash != init.cipher_hash
        || manifest.min_client_version != init.min_client_version
        || lease.session_id != init.session_id
        || lease.device_id != response.device_id
        || lease.generation != response.generation
        || lease.release_id != manifest.release_id
        || lease.build_id != manifest.build_id
        || lease.cipher_hash != manifest.cipher_hash
        || lease.plain_hash != manifest.plain_hash
        || lease.min_client_version != manifest.min_client_version
        || lease.sequence != 1
    {
        return Err("start response identities are not mutually bound".to_string());
    }
    if manifest.min_client_version > client_version {
        return Err("client version is below the signed release minimum".to_string());
    }
    validate_lease_time(lease, response.server_time_s)?;
    if response.server_time_s < init.server_time_s
        || response.server_time_s > init.pre_session_expires_at_s
    {
        return Err("start response is outside the pre-session window".to_string());
    }
    Ok(())
}

pub fn validate_refresh_binding(
    response: &RefreshResponse,
    previous: &LeaseClaims,
    client_version: &str,
) -> Result<(), String> {
    let client_version = require_semver(client_version)?;
    let lease = &response.lease_claims;
    if response.generation != previous.generation
        || lease.session_id != previous.session_id
        || lease.device_id != previous.device_id
        || lease.generation != previous.generation
        || lease.release_id != previous.release_id
        || lease.build_id != previous.build_id
        || lease.cipher_hash != previous.cipher_hash
        || lease.plain_hash != previous.plain_hash
        || lease.sequence != previous.sequence.checked_add(1).unwrap_or_default()
    {
        return Err("refresh response identity or sequence changed".to_string());
    }
    if lease.min_client_version > client_version {
        return Err("client version is below the refreshed lease minimum".to_string());
    }
    if response.server_time_s < previous.issued_at_s {
        return Err("refresh response server time rolled back".to_string());
    }
    validate_lease_time(lease, response.server_time_s)
}

pub fn signed_lease_hash(
    lease: &[u8],
    lease_kid: &str,
    lease_sig: &[u8; 64],
) -> Result<[u8; 32], String> {
    parse_lease(lease)?;
    let _: [u8; 32] = decode_array(lease_kid, "lease kid")?;
    let mut tuple = Vec::with_capacity(lease.len() + lease_kid.len() + lease_sig.len() + 12);
    push_lp(&mut tuple, lease)?;
    push_lp(&mut tuple, lease_kid.as_bytes())?;
    push_lp(&mut tuple, lease_sig)?;
    Ok(Sha256::digest(tuple).into())
}

pub fn lease_transcript(lease: &LeaseClaims) -> Result<Vec<u8>, String> {
    require_uuid(lease.session_id)?;
    require_uuid(lease.device_id)?;
    require_uuid(lease.release_id)?;
    require_token(&lease.build_id, "lease build id")?;
    let min_client_version = lease.min_client_version.to_string();
    let mut output = Vec::with_capacity(256 + lease.build_id.len() + min_client_version.len());
    push_lp(&mut output, __LEASE_DOMAIN)?;
    push_lp(&mut output, &1u16.to_be_bytes())?;
    push_lp(&mut output, b"ext.luaegis.net")?;
    push_lp(&mut output, lease.session_id.as_bytes())?;
    push_lp(&mut output, lease.device_id.as_bytes())?;
    push_lp(&mut output, &lease.generation.to_be_bytes())?;
    push_lp(&mut output, lease.release_id.as_bytes())?;
    push_lp(&mut output, lease.build_id.as_bytes())?;
    push_lp(&mut output, &lease.cipher_hash)?;
    push_lp(&mut output, &lease.plain_hash)?;
    push_lp(&mut output, min_client_version.as_bytes())?;
    push_lp(&mut output, &lease.issued_at_s.to_be_bytes())?;
    push_lp(&mut output, &lease.not_before_s.to_be_bytes())?;
    push_lp(&mut output, &lease.expires_at_s.to_be_bytes())?;
    push_lp(&mut output, &lease.sequence.to_be_bytes())?;
    Ok(output)
}

pub fn verify_signed_lease(
    pins: &ServerPins,
    lease: &LeaseClaims,
    kid: &str,
    signature: &[u8; 64],
) -> Result<(), String> {
    pins.verify_message(kid, &lease_transcript(lease)?, signature)
}

pub fn lease_v2_transcript(lease: &LeaseClaimsV2) -> Result<Vec<u8>, String> {
    require_uuid(lease.session_id)?;
    require_uuid(lease.device_id)?;
    require_uuid(lease.auth_release_id)?;
    require_uuid(lease.client_release_id)?;
    require_token(&lease.auth_build_id, "auth build id")?;
    require_token(&lease.client_build_id, "client build id")?;
    let min_client_version = lease.min_client_version.to_string();
    let mut output = Vec::with_capacity(
        320 + lease.auth_build_id.len() + lease.client_build_id.len() + min_client_version.len(),
    );
    push_lp(&mut output, __LEASE_V2_DOMAIN)?;
    push_lp(&mut output, &2u16.to_be_bytes())?;
    push_lp(&mut output, b"ext.luaegis.net")?;
    push_lp(&mut output, lease.session_id.as_bytes())?;
    push_lp(&mut output, lease.device_id.as_bytes())?;
    push_lp(&mut output, &lease.generation.to_be_bytes())?;
    push_lp(&mut output, lease.auth_release_id.as_bytes())?;
    push_lp(&mut output, lease.auth_build_id.as_bytes())?;
    push_lp(&mut output, &lease.auth_binding_hash)?;
    push_lp(
        &mut output,
        lease
            .plain_hash
            .as_ref()
            .map(<[u8; 32]>::as_slice)
            .unwrap_or_default(),
    )?;
    push_lp(&mut output, min_client_version.as_bytes())?;
    push_lp(&mut output, &lease.issued_at_s.to_be_bytes())?;
    push_lp(&mut output, &lease.not_before_s.to_be_bytes())?;
    push_lp(&mut output, &lease.expires_at_s.to_be_bytes())?;
    push_lp(&mut output, &lease.sequence.to_be_bytes())?;
    push_lp(&mut output, lease.purpose.as_str().as_bytes())?;
    push_lp(&mut output, lease.client_release_id.as_bytes())?;
    push_lp(&mut output, lease.client_build_id.as_bytes())?;
    Ok(output)
}

pub fn verify_signed_lease_v2(
    pins: &ServerPins,
    lease: &LeaseClaimsV2,
    kid: &str,
    signature: &[u8; 64],
) -> Result<(), String> {
    pins.verify_message(kid, &lease_v2_transcript(lease)?, signature)
}

pub fn signed_lease_v2_hash(
    lease: &[u8],
    lease_kid: &str,
    lease_sig: &[u8; 64],
) -> Result<[u8; 32], String> {
    parse_lease_v2(lease)?;
    let _: [u8; 32] = decode_array(lease_kid, "lease kid")?;
    let mut tuple = Vec::with_capacity(lease.len() + lease_kid.len() + lease_sig.len() + 12);
    push_lp(&mut tuple, lease)?;
    push_lp(&mut tuple, lease_kid.as_bytes())?;
    push_lp(&mut tuple, lease_sig)?;
    Ok(Sha256::digest(tuple).into())
}

pub fn parse_error(raw: &[u8]) -> Result<ErrorBody, String> {
    let fields = fields(raw, 5)?;
    require_literal(&fields[0], 1u64, "error version")?;
    let machine_code = string(&fields[1], "error code")?;
    require_token(machine_code, "error code")?;
    let retryable = fields[2]
        .as_bool()
        .ok_or_else(|| "error retryable flag is invalid".to_string())?;
    Ok(ErrorBody {
        machine_code: machine_code.to_string(),
        retryable,
        retry_after_ms: decimal(string(&fields[3], "retry delay")?)?,
        server_time_s: decimal(string(&fields[4], "server time")?)?,
    })
}

pub fn classify_error(status: u16, error: &ErrorBody) -> Result<ErrorAction, String> {
    let action = match (status, error.machine_code.as_str()) {
        (400, "BAD_REQUEST")
        | (401, "AUTH_DENIED")
        | (403, "ENTITLEMENT_BANNED")
        | (403, "ENTITLEMENT_FROZEN")
        | (403, "ENTITLEMENT_EXPIRED")
        | (403, "DEVICE_REVOKED")
        | (403, "DEVICE_MISMATCH")
        | (403, "SCRIPT_DISABLED")
        | (403, "RELEASE_REVOKED")
        | (409, "DEVICE_ALREADY_BOUND")
        | (409, "REPLAYED_REQUEST") => ErrorAction::Terminal,
        (401, "SESSION_EXPIRED") | (409, "SEQUENCE_CONFLICT") => ErrorAction::FreshInit,
        (426, "CLIENT_OUTDATED") => ErrorAction::UpdateRequired,
        (429, "RATE_LIMITED") | (503, "AUTH_UNAVAILABLE") => ErrorAction::RetryWhileLeaseValid,
        _ => return Err("auth error status or code is invalid".to_string()),
    };
    let retryable = action == ErrorAction::RetryWhileLeaseValid;
    if error.retryable != retryable {
        return Err("auth error retryability is invalid".to_string());
    }
    if !retryable && error.retry_after_ms != 0 {
        return Err("terminal auth error contains a retry delay".to_string());
    }
    if status == 429 && error.retry_after_ms == 0 {
        return Err("rate-limit retry delay is invalid".to_string());
    }
    Ok(action)
}
