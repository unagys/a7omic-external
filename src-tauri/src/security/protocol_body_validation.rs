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
    push_lp(&mut output, __lease_domain)?;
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
