use super::*;

pub(super) fn load_release(app: &AppHandle) -> Result<ClientRelease, String> {

    let script_id =
        option_env!("A7MC_SCRIPT_ID").ok_or_else(|| "A7MC script id is not compiled into this client".to_string())?;
    let script_id = Uuid::parse_str(script_id).map_err(|_| "compiled A7MC script id is invalid".to_string())?;
    if script_id.to_string() == fixture_script {
        return Err("public A7MC fixture identity is forbidden in a client release".to_string());
    }
    let auth_release_id = option_env!("A7MC_AUTH_RELEASE_ID")
        .ok_or_else(|| "A7MC auth release id is not compiled into this client".to_string())?;
    let auth_release_id =
        Uuid::parse_str(auth_release_id).map_err(|_| "compiled A7MC auth release id is invalid".to_string())?;
    let auth_build_id = option_env!("A7MC_AUTH_BUILD_ID")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "A7MC auth build id is not compiled into this client".to_string())?;
    let expected_hash = option_env!("A7MC_AUTH_BINDING_HASH_B64")
        .ok_or_else(|| "A7MC auth binding hash is not compiled into this client".to_string())?;
    let expected_hash = decode_array::<32>(expected_hash, "compiled auth binding hash")?;
    let client_release_id_text = option_env!("A7MC_CLIENT_RELEASE_ID")
        .ok_or_else(|| "A7MC client release id is not compiled into this client".to_string())?;
    let client_release_id = Uuid::parse_str(client_release_id_text)
        .map_err(|_| "compiled A7MC client release id is invalid".to_string())?;
    let client_build_id = option_env!("A7MC_CLIENT_BUILD_ID")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "A7MC client build id is not compiled into this client".to_string())?;
    if option_env!("A7MC_AUTH_PURPOSE") != Some("runtime")
        || option_env!("A7MC_APP_RELEASE_ID") != Some(client_release_id_text)
    {
        return Err("compiled A7MC client identity is inconsistent".to_string());
    }
    let path = core_path(app, auth_build_id)?;
    let ciphertext = std::fs::read(path).map_err(|_| "bundled A7MC core is missing".to_string())?;
    let cipher_hash: [u8; 32] = Sha256::digest(&ciphertext).into();
    if cipher_hash != expected_hash {
        return Err("bundled A7MC core hash is invalid".to_string());
    }
    let pins = load_pins()?;
    let auth_body_version = parse_auth_body_version(option_env!("A7MC_AUTH_BODY_VERSION"))?;
    Ok(ClientRelease {
        script_id,
        client_version: env!("CARGO_PKG_VERSION").to_string(),
        auth_release_id,
        auth_build_id: auth_build_id.to_string(),
        auth_binding_hash: cipher_hash,
        client_release_id,
        client_build_id: client_build_id.to_string(),
        ciphertext: Arc::new(ciphertext),
        pins: Arc::new(pins),
        auth_body_version,
    })

}

pub(super) fn parse_auth_body_version(value: Option<&str>) -> Result<AuthBodyVersion, String> {

    match value.unwrap_or("1") {

        "1" => Ok(AuthBodyVersion::V1),
        "2" => Ok(AuthBodyVersion::V2),
        "3" => Ok(AuthBodyVersion::V3),
        _ => Err("compiled A7MC auth body version is invalid".to_string()),

    }

}

pub(super) fn core_path(app: &AppHandle, build_id: &str) -> Result<PathBuf, String> {

    Ok(app
        .path()
        .resource_dir()
        .map_err(|_| "client resource directory is unavailable".to_string())?
        .join("assets")
        .join("a7mc")
        .join("releases")
        .join(build_id)
        .join("core.bin"))

}

pub(super) fn load_pins() -> Result<ServerPins, String> {

    let current = option_env!("A7MC_SERVER_SPKI_CURRENT_B64")
        .ok_or_else(|| "current A7MC server pin is not compiled into this client".to_string())?;
    let next = option_env!("A7MC_SERVER_SPKI_NEXT_B64")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "next A7MC server pin is not compiled into this client".to_string())?;
    let spkis = vec![
        decode(current, "current server pin")?,
        decode(next, "next server pin")?,
    ];
    if spkis.iter().any(|spki| URL_SAFE_NO_PAD.encode(Sha256::digest(spki)) == fixture_kid) {
        return Err("public A7MC fixture signing key is forbidden in a client release".to_string());
    }
    ServerPins::from_spki(&spkis)

}

pub(super) fn decode(value: &str, field: &str) -> Result<Vec<u8>, String> {

    let decoded = URL_SAFE_NO_PAD.decode(value).map_err(|_| format!("{field} is invalid"))?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(format!("{field} is not canonical"));
    }
    Ok(decoded)

}

pub(super) fn decode_array<const N: usize>(value: &str, field: &str) -> Result<[u8; N], String> {

    decode(value, field)?.try_into().map_err(|_| format!("{field} length is invalid"))

}

pub(super) fn response_error(status: u16, body: &[u8]) -> Result<FlowError, String> {

    let error = parse_error(body)?;
    Ok(match classify_error(status, &error)? {

        ErrorAction::RetryWhileLeaseValid => FlowError::Retry(error.machine_code, Some(error.retry_after_ms).filter(|delay| *delay > 0)),
        ErrorAction::Terminal | ErrorAction::FreshInit | ErrorAction::UpdateRequired => {
            FlowError::Terminal(error.machine_code)
        }

    })

}

pub(super) fn verified_lease(lease: &LeaseClaims, server_time_s: u64) -> VerifiedLease {

    VerifiedLease {
        session_id: lease.session_id,
        device_id: lease.device_id,
        release_id: lease.release_id,
        build_id: lease.build_id.clone(),
        generation: lease.generation,
        sequence: lease.sequence,
        issued_at_s: lease.issued_at_s,
        server_time_s,
        not_before_s: lease.not_before_s,
        expires_at_s: lease.expires_at_s,
    }

}

pub(super) fn verified_lease_v2(lease: &LeaseClaimsV2, server_time_s: u64) -> VerifiedLease {

    VerifiedLease {
        session_id: lease.session_id,
        device_id: lease.device_id,
        release_id: lease.auth_release_id,
        build_id: lease.auth_build_id.clone(),
        generation: lease.generation,
        sequence: lease.sequence,
        issued_at_s: lease.issued_at_s,
        server_time_s,
        not_before_s: lease.not_before_s,
        expires_at_s: lease.expires_at_s,
    }

}

pub(super) fn emit_auth(app: &AppHandle, auth: &AuthControl) {

    let _ = app.emit("app://auth-state", auth.snapshot());

}
