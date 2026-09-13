use super::*;

pub struct ServerPins {
    pub(super) keys: HashMap<String, VerifyingKey>,
}

impl ServerPins {
    pub fn from_spki(spkis: &[Vec<u8>]) -> Result<Self, String> {
        if spkis.is_empty() || spkis.len() > 2 {
            return Err("exactly one or two server pins are required".to_string());
        }
        let mut keys = HashMap::with_capacity(spkis.len());
        for spki in spkis {
            let key = VerifyingKey::from_public_key_der(spki)
                .map_err(|_| "server pin SPKI is invalid".to_string())?;
            let kid = URL_SAFE_NO_PAD.encode(Sha256::digest(spki));
            if keys.insert(kid, key).is_some() {
                return Err("server pins contain a duplicate key".to_string());
            }
        }
        Ok(Self { keys })
    }

    pub fn verify(&self, frame: &Frame) -> Result<(), String> {
        if frame.direction != Direction::ServerToClient {
            return Err("server signature requires a response frame".to_string());
        }
        let kid = frame
            .kid
            .as_ref()
            .ok_or_else(|| "server kid is missing".to_string())?;
        let signature = frame
            .server_sig
            .as_ref()
            .ok_or_else(|| "server signature is missing".to_string())?;
        self.verify_message(kid, &frame.transcript()?, signature)
    }

    pub fn verify_message(
        &self,
        kid: &str,
        message: &[u8],
        signature: &[u8; 64],
    ) -> Result<(), String> {
        let key = self
            .keys
            .get(kid)
            .ok_or_else(|| "server kid is not pinned".to_string())?;
        let signature = Ed25519Signature::from_slice(signature)
            .map_err(|_| "server signature encoding is invalid".to_string())?;
        key.verify_strict(message, &signature)
            .map_err(|_| "server signature verification failed".to_string())
    }
}

pub fn verify_response(
    frame: &Frame,
    request: &Frame,
    ikm: &[u8],
    pins: &ServerPins,
) -> Result<(), String> {
    let session_matches = match request.operation {
        Operation::Init => request.session_id.is_none() && frame.session_id.is_some(),
        Operation::Start
        | Operation::Refresh
        | Operation::UpdateResolve
        | Operation::UpdateTicket
        | Operation::UpdateDownload
        | Operation::UpdateTelemetry => frame.session_id == request.session_id,
    };
    if request.direction != Direction::ClientToServer
        || frame.direction != Direction::ServerToClient
        || frame.operation != request.operation
        || frame.sequence != request.sequence
        || !session_matches
    {
        return Err("response operation identity does not match the request".to_string());
    }
    let request_hash = request.request_hash()?;
    if frame.request_hash != Some(request_hash) {
        return Err("response does not match the request".to_string());
    }
    frame.verify_mac(ikm)?;
    pins.verify(frame)
}

pub fn random_nonce() -> Result<[u8; 32], String> {
    let mut nonce = [0u8; 32];
    let status = unsafe { BCryptGenRandom(None, &mut nonce, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.0 < 0 {
        return Err(format!(
            "system random generation failed: 0x{:08x}",
            status.0 as u32
        ));
    }
    Ok(nonce)
}

pub(super) fn derive_hmac_key(
    ikm: &[u8],
    operation: Operation,
    direction: Direction,
) -> Result<[u8; 32], String> {
    let salt = Sha256::digest(__hkdf_salt_domain);
    let hkdf = Hkdf::<Sha256>::new(Some(&salt), ikm);
    let info = format!("{}/{}", operation.text(), direction.text());
    let mut output = [0u8; 32];
    hkdf.expand(info.as_bytes(), &mut output)
        .map_err(|_| "protocol HMAC key derivation failed".to_string())?;
    Ok(output)
}

pub(super) fn calculate_mac(
    ikm: &[u8],
    operation: Operation,
    direction: Direction,
    transcript: &[u8],
) -> Result<[u8; 32], String> {
    let key = derive_hmac_key(ikm, operation, direction)?;
    let mut mac =
        HmacSha256::new_from_slice(&key).map_err(|_| "protocol HMAC key is invalid".to_string())?;
    mac.update(transcript);
    Ok(mac.finalize().into_bytes().into())
}

pub(super) fn push_lp(output: &mut Vec<u8>, value: &[u8]) -> Result<(), String> {
    let length =
        u32::try_from(value.len()).map_err(|_| "protocol field is too large".to_string())?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}

pub(super) fn as_ascii_string<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    let value = value
        .as_str()
        .ok_or_else(|| format!("protocol {field} type is invalid"))?;
    if !value.is_ascii() {
        return Err(format!("protocol {field} must be ASCII"));
    }
    Ok(value)
}

pub(super) fn parse_decimal(value: &str) -> Result<u64, String> {
    if value.is_empty()
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("protocol decimal is not minimal".to_string());
    }
    value
        .parse()
        .map_err(|_| "protocol decimal is out of range".to_string())
}

pub(super) fn parse_optional_uuid(value: &str) -> Result<Option<Uuid>, String> {
    if value.is_empty() {
        return Ok(None);
    }
    let parsed = Uuid::parse_str(value).map_err(|_| "protocol UUID is invalid".to_string())?;
    if parsed.to_string() != value {
        return Err("protocol UUID is not canonical".to_string());
    }
    if parsed.get_variant() != Variant::RFC4122 || parsed.get_version() != Some(Version::Random) {
        return Err("protocol UUID must be RFC 4122 version 4".to_string());
    }
    Ok(Some(parsed))
}

pub(super) fn decode_canonical(value: &str) -> Result<Vec<u8>, String> {
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| "protocol base64url is invalid".to_string())?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err("protocol base64url is not canonical".to_string());
    }
    Ok(decoded)
}

pub(super) fn decode_array<const N: usize>(value: &str, field: &str) -> Result<[u8; N], String> {
    decode_canonical(value)?
        .try_into()
        .map_err(|_| format!("protocol {field} length is invalid"))
}

pub(super) fn decode_optional_array<const N: usize>(
    value: &str,
    field: &str,
) -> Result<Option<[u8; N]>, String> {
    if value.is_empty() {
        Ok(None)
    } else {
        decode_array(value, field).map(Some)
    }
}

pub(super) fn optional_ascii(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}

pub(super) fn require_canonical_array(raw: &[u8]) -> Result<(), String> {
    let value: Value =
        serde_json::from_slice(raw).map_err(|_| "protocol body JSON is invalid".to_string())?;
    if !value.is_array()
        || serde_json::to_vec(&value).map_err(|_| "protocol body is invalid".to_string())? != raw
    {
        return Err("protocol body is not a canonical array".to_string());
    }
    Ok(())
}
