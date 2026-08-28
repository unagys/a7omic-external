use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::pkcs8::DecodePublicKey;
use ed25519_dalek::{Signature as Ed25519Signature, VerifyingKey};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use p256::ecdsa::Signature as P256Signature;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use uuid::{Variant, Version};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use zeroize::Zeroize;

const __HOST: &str = "ext.luaegis.net";
const __METHOD: &str = "POST";
const __TRANSCRIPT_DOMAIN: &[u8] = b"A7MC-AUTH-TRANSCRIPT-V1";
const __HKDF_SALT_DOMAIN: &[u8] = b"lua-aegis/a7mc-desktop/1";
const __MAX_RAW_FRAME: usize = 384 * 1024;
const __MAX_AUTH_BODY: usize = 16 * 1024;
const __MAX_UPDATE_BODY: usize = 256 * 1024;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Init,
    Start,
    Refresh,
    UpdateResolve,
    UpdateTicket,
    UpdateDownload,
    UpdateTelemetry,
}

impl Operation {
    fn text(self) -> &'static str {
        match self {
            Self::Init => "init",
            Self::Start => "start",
            Self::Refresh => "refresh",
            Self::UpdateResolve => "update_resolve",
            Self::UpdateTicket => "update_ticket",
            Self::UpdateDownload => "update_download",
            Self::UpdateTelemetry => "update_telemetry",
        }
    }

    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "init" => Ok(Self::Init),
            "start" => Ok(Self::Start),
            "refresh" => Ok(Self::Refresh),
            "update_resolve" => Ok(Self::UpdateResolve),
            "update_ticket" => Ok(Self::UpdateTicket),
            "update_download" => Ok(Self::UpdateDownload),
            "update_telemetry" => Ok(Self::UpdateTelemetry),
            _ => Err("protocol operation is invalid".to_string()),
        }
    }

    pub fn path(self, session_id: Option<Uuid>) -> Result<String, String> {
        match (self, session_id) {
            (Self::Init, _) => Ok("/api/v9/auth/init".to_string()),
            (Self::Start, Some(session_id)) => Ok(format!("/api/v9/auth/start/{session_id}")),
            (Self::Refresh, Some(_)) => Ok("/api/v9/heartbeat".to_string()),
            (Self::UpdateResolve, Some(_)) => Ok("/api/v9/update/resolve".to_string()),
            (Self::UpdateTicket, Some(_)) => Ok("/api/v9/update/ticket".to_string()),
            (Self::UpdateDownload, Some(_)) => Ok("/api/v9/update/download".to_string()),
            (Self::UpdateTelemetry, Some(_)) => Ok("/api/v9/update/telemetry".to_string()),
            _ => Err("protocol path identity is invalid".to_string()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    ClientToServer,
    ServerToClient,
}

impl Direction {
    fn text(self) -> &'static str {
        match self {
            Self::ClientToServer => "c2s",
            Self::ServerToClient => "s2c",
        }
    }

    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "c2s" => Ok(Self::ClientToServer),
            "s2c" => Ok(Self::ServerToClient),
            _ => Err("protocol direction is invalid".to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub operation: Operation,
    pub direction: Direction,
    pub timestamp_s: u64,
    pub nonce: [u8; 32],
    pub sequence: u64,
    pub session_id: Option<Uuid>,
    pub request_hash: Option<[u8; 32]>,
    pub body: Vec<u8>,
    pub mac: [u8; 32],
    pub kid: Option<String>,
    pub server_sig: Option<[u8; 64]>,
    pub client_sig: Option<[u8; 64]>,
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.body.zeroize();
    }
}

impl Frame {
    pub fn init_request(timestamp_s: u64, body: Vec<u8>, ikm: &[u8]) -> Result<Self, String> {
        let mut frame = Self::request_base(Operation::Init, timestamp_s, 0, None, body)?;
        frame.set_mac(ikm)?;
        frame.validate_roles()?;
        Ok(frame)
    }

    pub fn device_request(
        operation: Operation,
        timestamp_s: u64,
        sequence: u64,
        session_id: Uuid,
        body: Vec<u8>,
        ikm: &[u8],
        signer: impl FnOnce(&[u8; 32]) -> Result<[u8; 64], String>,
    ) -> Result<Self, String> {
        if operation == Operation::Init {
            return Err("device request operation is invalid".to_string());
        }
        let mut frame =
            Self::request_base(operation, timestamp_s, sequence, Some(session_id), body)?;
        frame.set_mac(ikm)?;
        let hash: [u8; 32] = Sha256::digest(frame.transcript()?).into();
        let signature = signer(&hash)?;
        let parsed = P256Signature::from_slice(&signature)
            .map_err(|_| "device signature scalar is invalid".to_string())?;
        if parsed.normalize_s().is_some() {
            return Err("device signature is not low-S".to_string());
        }
        frame.client_sig = Some(signature);
        frame.validate_roles()?;
        Ok(frame)
    }

    fn request_base(
        operation: Operation,
        timestamp_s: u64,
        sequence: u64,
        session_id: Option<Uuid>,
        body: Vec<u8>,
    ) -> Result<Self, String> {
        if timestamp_s == 0 {
            return Err("protocol timestamp is invalid".to_string());
        }
        let frame = Self {
            operation,
            direction: Direction::ClientToServer,
            timestamp_s,
            nonce: random_nonce()?,
            sequence,
            session_id,
            request_hash: None,
            body,
            mac: [0; 32],
            kid: None,
            server_sig: None,
            client_sig: None,
        };
        if frame.body.len() > body_limit(frame.operation) {
            return Err("protocol body is too large".to_string());
        }
        require_canonical_array(&frame.body)?;
        Ok(frame)
    }

    pub fn parse(raw: &[u8]) -> Result<Self, String> {
        if raw.len() > __MAX_RAW_FRAME {
            return Err("protocol frame is too large".to_string());
        }
        let value: Value = serde_json::from_slice(raw)
            .map_err(|_| "protocol frame JSON is invalid".to_string())?;
        if serde_json::to_vec(&value).map_err(|_| "protocol frame is invalid".to_string())? != raw {
            return Err("protocol frame is not canonical".to_string());
        }
        let fields = value
            .as_array()
            .filter(|fields| fields.len() == 13)
            .ok_or_else(|| "protocol frame shape is invalid".to_string())?;
        if fields[0].as_u64() != Some(1) {
            return Err("protocol version is invalid".to_string());
        }
        let operation = Operation::parse(as_ascii_string(&fields[1], "operation")?)?;
        let direction = Direction::parse(as_ascii_string(&fields[2], "direction")?)?;
        let timestamp_s = parse_decimal(as_ascii_string(&fields[3], "timestamp")?)?;
        let nonce = decode_array::<32>(as_ascii_string(&fields[4], "nonce")?, "nonce")?;
        let sequence = parse_decimal(as_ascii_string(&fields[5], "sequence")?)?;
        let session_id = parse_optional_uuid(as_ascii_string(&fields[6], "session id")?)?;
        let request_hash = decode_optional_array::<32>(
            as_ascii_string(&fields[7], "request hash")?,
            "request hash",
        )?;
        let body = decode_canonical(as_ascii_string(&fields[8], "body")?)?;
        if body.len() > body_limit(operation) {
            return Err("protocol body is too large".to_string());
        }
        require_canonical_array(&body)?;
        let mac = decode_array::<32>(as_ascii_string(&fields[9], "mac")?, "mac")?;
        let kid = optional_ascii(as_ascii_string(&fields[10], "kid")?);
        let server_sig = decode_optional_array::<64>(
            as_ascii_string(&fields[11], "server signature")?,
            "server signature",
        )?;
        let client_sig = decode_optional_array::<64>(
            as_ascii_string(&fields[12], "client signature")?,
            "client signature",
        )?;
        let frame = Self {
            operation,
            direction,
            timestamp_s,
            nonce,
            sequence,
            session_id,
            request_hash,
            body,
            mac,
            kid,
            server_sig,
            client_sig,
        };
        frame.validate_roles()?;
        Ok(frame)
    }

    pub fn serialize(&self) -> Result<Vec<u8>, String> {
        self.validate_roles()?;
        if self.body.len() > body_limit(self.operation) {
            return Err("protocol body is too large".to_string());
        }
        require_canonical_array(&self.body)?;
        let fields = Value::Array(vec![
            Value::from(1),
            Value::from(self.operation.text()),
            Value::from(self.direction.text()),
            Value::from(self.timestamp_s.to_string()),
            Value::from(URL_SAFE_NO_PAD.encode(self.nonce)),
            Value::from(self.sequence.to_string()),
            Value::from(
                self.session_id
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
            ),
            Value::from(
                self.request_hash
                    .map(|value| URL_SAFE_NO_PAD.encode(value))
                    .unwrap_or_default(),
            ),
            Value::from(URL_SAFE_NO_PAD.encode(&self.body)),
            Value::from(URL_SAFE_NO_PAD.encode(self.mac)),
            Value::from(self.kid.clone().unwrap_or_default()),
            Value::from(
                self.server_sig
                    .map(|value| URL_SAFE_NO_PAD.encode(value))
                    .unwrap_or_default(),
            ),
            Value::from(
                self.client_sig
                    .map(|value| URL_SAFE_NO_PAD.encode(value))
                    .unwrap_or_default(),
            ),
        ]);
        let raw = serde_json::to_vec(&fields)
            .map_err(|_| "protocol frame serialization failed".to_string())?;
        if raw.len() > __MAX_RAW_FRAME {
            return Err("protocol frame is too large".to_string());
        }
        Ok(raw)
    }

    pub fn transcript(&self) -> Result<Vec<u8>, String> {
        let path = self.operation.path(self.session_id)?;
        let mut output = Vec::with_capacity(512 + self.body.len());
        push_lp(&mut output, __TRANSCRIPT_DOMAIN)?;
        push_lp(&mut output, &1u16.to_be_bytes())?;
        push_lp(&mut output, __HOST.as_bytes())?;
        push_lp(&mut output, __METHOD.as_bytes())?;
        push_lp(&mut output, path.as_bytes())?;
        push_lp(&mut output, self.operation.text().as_bytes())?;
        push_lp(&mut output, self.direction.text().as_bytes())?;
        push_lp(&mut output, &self.timestamp_s.to_be_bytes())?;
        push_lp(&mut output, &self.nonce)?;
        push_lp(&mut output, &self.sequence.to_be_bytes())?;
        push_lp(
            &mut output,
            self.session_id
                .as_ref()
                .map(|value| value.as_bytes().as_slice())
                .unwrap_or_default(),
        )?;
        push_lp(
            &mut output,
            self.request_hash
                .as_ref()
                .map(<[u8; 32]>::as_slice)
                .unwrap_or_default(),
        )?;
        push_lp(
            &mut output,
            self.kid.as_deref().unwrap_or_default().as_bytes(),
        )?;
        push_lp(&mut output, &Sha256::digest(&self.body))?;
        Ok(output)
    }

    pub fn request_hash(&self) -> Result<[u8; 32], String> {
        if self.direction != Direction::ClientToServer {
            return Err("request hash requires a client frame".to_string());
        }
        Ok(Sha256::digest(self.transcript()?).into())
    }

    pub fn set_mac(&mut self, ikm: &[u8]) -> Result<(), String> {
        let transcript = self.transcript()?;
        self.mac = calculate_mac(ikm, self.operation, self.direction, &transcript)?;
        Ok(())
    }

    pub fn verify_mac(&self, ikm: &[u8]) -> Result<(), String> {
        let key = derive_hmac_key(ikm, self.operation, self.direction)?;
        let mut mac = HmacSha256::new_from_slice(&key)
            .map_err(|_| "protocol HMAC key is invalid".to_string())?;
        mac.update(&self.transcript()?);
        mac.verify_slice(&self.mac)
            .map_err(|_| "protocol HMAC verification failed".to_string())
    }

    fn validate_roles(&self) -> Result<(), String> {
        if self.timestamp_s == 0 {
            return Err("protocol timestamp is invalid".to_string());
        }
        match self.direction {
            Direction::ClientToServer => {
                if self.request_hash.is_some() || self.kid.is_some() || self.server_sig.is_some() {
                    return Err("client frame contains server-only fields".to_string());
                }
                if self.operation == Operation::Init && self.client_sig.is_some() {
                    return Err("init request cannot contain a device signature".to_string());
                }
                if self.operation != Operation::Init && self.client_sig.is_none() {
                    return Err("device signature is missing".to_string());
                }
            }
            Direction::ServerToClient => {
                if self.request_hash.is_none()
                    || self.kid.is_none()
                    || self.server_sig.is_none()
                    || self.client_sig.is_some()
                {
                    return Err("server authentication fields are invalid".to_string());
                }
                decode_array::<32>(self.kid.as_deref().unwrap_or_default(), "kid")?;
            }
        }
        match (self.operation, self.direction) {
            (Operation::Init, Direction::ClientToServer)
                if self.sequence == 0 && self.session_id.is_none() =>
            {
                Ok(())
            }
            (Operation::Init, Direction::ServerToClient)
                if self.sequence == 0 && self.session_id.is_some() =>
            {
                Ok(())
            }
            (Operation::Start, _) if self.sequence == 1 && self.session_id.is_some() => Ok(()),
            (Operation::Refresh, _) if self.sequence >= 2 && self.session_id.is_some() => Ok(()),
            (
                Operation::UpdateResolve
                | Operation::UpdateTicket
                | Operation::UpdateDownload
                | Operation::UpdateTelemetry,
                _,
            ) if self.sequence >= 2 && self.session_id.is_some() => Ok(()),
            _ => Err("protocol sequence or session identity is invalid".to_string()),
        }
    }
}

fn body_limit(operation: Operation) -> usize {
    match operation {
        Operation::Init | Operation::Start | Operation::Refresh => __MAX_AUTH_BODY,
        Operation::UpdateResolve
        | Operation::UpdateTicket
        | Operation::UpdateDownload
        | Operation::UpdateTelemetry => __MAX_UPDATE_BODY,
    }
}

#[path = "protocol_verification.rs"]
mod verification;
use verification::*;
pub use verification::{ServerPins, random_nonce, verify_response};

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod protocol_tests;
