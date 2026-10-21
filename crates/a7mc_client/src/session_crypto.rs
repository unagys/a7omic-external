use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce, Tag};
use hkdf::Hkdf;
use sha2::Sha256;
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::device::{DeviceIdentity, TpmDeviceIdentity};

const __kdf_domain: &[u8] = b"A7MC-SESSION-WRAP-KDF-V1";
const __aad_domain: &[u8] = b"A7MC-SESSION-WRAP-AAD-V1";
const __magic: &[u8; 4] = b"A7S1";
const __plaintext_bytes: usize = 52;

pub struct SessionWrapContext<'a> {
    pub session_id: Uuid,
    pub device_id: Uuid,
    pub generation: u64,
    pub auth_release_id: Uuid,
    pub auth_build_id: &'a str,
    pub auth_binding_hash: [u8; 32],
    pub start_request_hash: [u8; 32],
}

pub struct WrappedSession<'a> {
    pub server_sec1: &'a [u8],
    pub salt: [u8; 32],
    pub iv: [u8; 12],
    pub ciphertext: &'a [u8],
    pub tag: [u8; 16],
}

pub struct SessionKeys {
    pub session_secret: [u8; 32],
    pub generation: u64,
    pub lease_sequence: u64,
}

impl Drop for SessionKeys {
    fn drop(&mut self) {

        self.session_secret.zeroize();
        self.generation.zeroize();
        self.lease_sequence.zeroize();

    }
}

pub fn unwrap_bootstrapper_session(
    device: &TpmDeviceIdentity,
    context: &SessionWrapContext<'_>,
    wrapped: &WrappedSession<'_>,
) -> Result<SessionKeys, String> {

    let shared_x = Zeroizing::new(device.derive_shared_x(wrapped.server_sec1)?);
    decrypt_session(&shared_x, context, wrapped)

}

fn decrypt_session(
    shared_x: &[u8; 32],
    context: &SessionWrapContext<'_>,
    wrapped: &WrappedSession<'_>,
) -> Result<SessionKeys, String> {

    if wrapped.ciphertext.len() != __plaintext_bytes {
        return Err("wrapped session payload length is invalid".to_string());
    }
    validate_context(context)?;
    let info = kdf_info(context)?;
    let hkdf = Hkdf::<Sha256>::new(Some(&wrapped.salt), shared_x);
    let mut key = Zeroizing::new([0u8; 32]);
    hkdf.expand(&info, key.as_mut()).map_err(|_| "session wrap key derivation failed".to_string())?;
    let aad = aad(context)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_| "session wrap key is invalid".to_string())?;
    let mut plaintext = Zeroizing::new(wrapped.ciphertext.to_vec());
    let nonce = Nonce::from(wrapped.iv);
    let tag = Tag::from(wrapped.tag);
    cipher
        .decrypt_in_place_detached(&nonce, &aad, &mut plaintext, &tag)
        .map_err(|_| "session unwrap authentication failed".to_string())?;
    parse_plaintext(&plaintext, context)

}

fn parse_plaintext(plaintext: &[u8], context: &SessionWrapContext<'_>) -> Result<SessionKeys, String> {

    if plaintext.len() != __plaintext_bytes || &plaintext[..4] != __magic {
        return Err("session wrap plaintext is invalid".to_string());
    }
    let session_secret: [u8; 32] =
        plaintext[4..36].try_into().map_err(|_| "session secret length is invalid".to_string())?;
    let generation = u64::from_be_bytes(
        plaintext[36..44].try_into().map_err(|_| "session generation length is invalid".to_string())?,
    );
    let lease_sequence =
        u64::from_be_bytes(plaintext[44..52].try_into().map_err(|_| "session sequence length is invalid".to_string())?);
    if session_secret.iter().all(|byte| *byte == 0) || generation != context.generation || lease_sequence != 1 {
        return Err("session wrap binding is invalid".to_string());
    }
    Ok(SessionKeys { session_secret, generation, lease_sequence })

}

fn validate_context(context: &SessionWrapContext<'_>) -> Result<(), String> {

    if context.generation == 0 || context.auth_build_id.is_empty() || !context.auth_build_id.is_ascii() {
        return Err("session wrap context is invalid".to_string());
    }
    Ok(())

}

fn kdf_info(context: &SessionWrapContext<'_>) -> Result<Vec<u8>, String> {

    let mut output = Vec::with_capacity(192);
    push_lp(&mut output, __kdf_domain)?;
    push_lp(&mut output, context.session_id.as_bytes())?;
    push_lp(&mut output, context.device_id.as_bytes())?;
    push_lp(&mut output, &context.generation.to_be_bytes())?;
    push_lp(&mut output, context.auth_release_id.as_bytes())?;
    push_lp(&mut output, &context.start_request_hash)?;
    Ok(output)

}

fn aad(context: &SessionWrapContext<'_>) -> Result<Vec<u8>, String> {

    let mut output = Vec::with_capacity(192 + context.auth_build_id.len());
    push_lp(&mut output, __aad_domain)?;
    push_lp(&mut output, context.session_id.as_bytes())?;
    push_lp(&mut output, context.device_id.as_bytes())?;
    push_lp(&mut output, b"bootstrapper")?;
    push_lp(&mut output, context.auth_build_id.as_bytes())?;
    push_lp(&mut output, &context.auth_binding_hash)?;
    push_lp(&mut output, &context.start_request_hash)?;
    Ok(output)

}

fn push_lp(output: &mut Vec<u8>, value: &[u8]) -> Result<(), String> {

    let length = u32::try_from(value.len()).map_err(|_| "session wrap transcript field is too large".to_string())?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())

}

#[cfg(test)]
#[path = "../tests/unit/session_crypto/__inline_tests.rs"]
mod tests;
