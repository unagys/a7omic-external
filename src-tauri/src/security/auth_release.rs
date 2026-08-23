use super::*;

pub(super) fn load_release(app: &AppHandle) -> Result<ClientRelease, String> {
    let script_id = option_env!("A7MC_SCRIPT_ID")
        .ok_or_else(|| "A7MC script id is not compiled into this client".to_string())?;
    let script_id =
        Uuid::parse_str(script_id).map_err(|_| "compiled A7MC script id is invalid".to_string())?;
    if script_id.to_string() == __FIXTURE_SCRIPT {
        return Err("public A7MC fixture identity is forbidden in a client release".to_string());
    }
    let build_id = option_env!("A7MC_BUILD_ID")
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "A7MC build id is not compiled into this client".to_string())?;
    let expected_hash = option_env!("A7MC_CORE_CIPHER_SHA256_B64")
        .ok_or_else(|| "A7MC core hash is not compiled into this client".to_string())?;
    let expected_hash = decode_array::<32>(expected_hash, "compiled core hash")?;
    let path = core_path(app, build_id)?;
    let ciphertext = std::fs::read(path).map_err(|_| "bundled A7MC core is missing".to_string())?;
    let cipher_hash: [u8; 32] = Sha256::digest(&ciphertext).into();
    if cipher_hash != expected_hash {
        return Err("bundled A7MC core hash is invalid".to_string());
    }
    let pins = load_pins()?;
    Ok(ClientRelease {
        script_id,
        client_version: env!("CARGO_PKG_VERSION").to_string(),
        build_id: build_id.to_string(),
        cipher_hash,
        ciphertext: Arc::new(ciphertext),
        pins: Arc::new(pins),
    })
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
    if spkis
        .iter()
        .any(|spki| URL_SAFE_NO_PAD.encode(Sha256::digest(spki)) == __FIXTURE_KID)
    {
        return Err("public A7MC fixture signing key is forbidden in a client release".to_string());
    }
    ServerPins::from_spki(&spkis)
}

pub(super) fn decode(value: &str, field: &str) -> Result<Vec<u8>, String> {
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| format!("{field} is invalid"))?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(format!("{field} is not canonical"));
    }
    Ok(decoded)
}

pub(super) fn decode_array<const N: usize>(value: &str, field: &str) -> Result<[u8; N], String> {
    decode(value, field)?
        .try_into()
        .map_err(|_| format!("{field} length is invalid"))
}

pub(super) fn response_error(status: u16, body: &[u8]) -> Result<FlowError, String> {
    let error = parse_error(body)?;
    Ok(match classify_error(status, &error)? {
        ErrorAction::RetryWhileLeaseValid => FlowError::Retry(error.machine_code),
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

pub(super) fn emit_auth(app: &AppHandle, auth: &AuthControl) {
    let _ = app.emit("app://auth-state", auth.snapshot());
}
