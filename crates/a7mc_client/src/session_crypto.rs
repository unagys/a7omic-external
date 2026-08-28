use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce, Tag};
use hkdf::Hkdf;
use sha2::Sha256;
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::device::{DeviceIdentity, TpmDeviceIdentity};

const __KDF_DOMAIN: &[u8] = b"A7MC-SESSION-WRAP-KDF-V1";
const __AAD_DOMAIN: &[u8] = b"A7MC-SESSION-WRAP-AAD-V1";
const __MAGIC: &[u8; 4] = b"A7S1";
const __PLAINTEXT_BYTES: usize = 52;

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
    if wrapped.ciphertext.len() != __PLAINTEXT_BYTES {
        return Err("wrapped session payload length is invalid".to_string());
    }
    validate_context(context)?;
    let info = kdf_info(context)?;
    let hkdf = Hkdf::<Sha256>::new(Some(&wrapped.salt), shared_x);
    let mut key = Zeroizing::new([0u8; 32]);
    hkdf.expand(&info, key.as_mut())
        .map_err(|_| "session wrap key derivation failed".to_string())?;
    let aad = aad(context)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|_| "session wrap key is invalid".to_string())?;
    let mut plaintext = Zeroizing::new(wrapped.ciphertext.to_vec());
    let nonce = Nonce::from(wrapped.iv);
    let tag = Tag::from(wrapped.tag);
    cipher
        .decrypt_in_place_detached(&nonce, &aad, &mut plaintext, &tag)
        .map_err(|_| "session unwrap authentication failed".to_string())?;
    parse_plaintext(&plaintext, context)
}

fn parse_plaintext(
    plaintext: &[u8],
    context: &SessionWrapContext<'_>,
) -> Result<SessionKeys, String> {
    if plaintext.len() != __PLAINTEXT_BYTES || &plaintext[..4] != __MAGIC {
        return Err("session wrap plaintext is invalid".to_string());
    }
    let session_secret: [u8; 32] = plaintext[4..36]
        .try_into()
        .map_err(|_| "session secret length is invalid".to_string())?;
    let generation = u64::from_be_bytes(
        plaintext[36..44]
            .try_into()
            .map_err(|_| "session generation length is invalid".to_string())?,
    );
    let lease_sequence = u64::from_be_bytes(
        plaintext[44..52]
            .try_into()
            .map_err(|_| "session sequence length is invalid".to_string())?,
    );
    if session_secret.iter().all(|byte| *byte == 0)
        || generation != context.generation
        || lease_sequence != 1
    {
        return Err("session wrap binding is invalid".to_string());
    }
    Ok(SessionKeys {
        session_secret,
        generation,
        lease_sequence,
    })
}

fn validate_context(context: &SessionWrapContext<'_>) -> Result<(), String> {
    if context.generation == 0
        || context.auth_build_id.is_empty()
        || !context.auth_build_id.is_ascii()
    {
        return Err("session wrap context is invalid".to_string());
    }
    Ok(())
}

fn kdf_info(context: &SessionWrapContext<'_>) -> Result<Vec<u8>, String> {
    let mut output = Vec::with_capacity(192);
    push_lp(&mut output, __KDF_DOMAIN)?;
    push_lp(&mut output, context.session_id.as_bytes())?;
    push_lp(&mut output, context.device_id.as_bytes())?;
    push_lp(&mut output, &context.generation.to_be_bytes())?;
    push_lp(&mut output, context.auth_release_id.as_bytes())?;
    push_lp(&mut output, &context.start_request_hash)?;
    Ok(output)
}

fn aad(context: &SessionWrapContext<'_>) -> Result<Vec<u8>, String> {
    let mut output = Vec::with_capacity(192 + context.auth_build_id.len());
    push_lp(&mut output, __AAD_DOMAIN)?;
    push_lp(&mut output, context.session_id.as_bytes())?;
    push_lp(&mut output, context.device_id.as_bytes())?;
    push_lp(&mut output, b"bootstrapper")?;
    push_lp(&mut output, context.auth_build_id.as_bytes())?;
    push_lp(&mut output, &context.auth_binding_hash)?;
    push_lp(&mut output, &context.start_request_hash)?;
    Ok(output)
}

fn push_lp(output: &mut Vec<u8>, value: &[u8]) -> Result<(), String> {
    let length = u32::try_from(value.len())
        .map_err(|_| "session wrap transcript field is too large".to_string())?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plaintext_binds_generation_and_initial_sequence() {
        let context = SessionWrapContext {
            session_id: Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap(),
            device_id: Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
            generation: 7,
            auth_release_id: Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
            auth_build_id: "a7mc-bootstrapper-test",
            auth_binding_hash: [4; 32],
            start_request_hash: [5; 32],
        };
        let mut plaintext = Vec::from(__MAGIC);
        plaintext.extend_from_slice(&[6; 32]);
        plaintext.extend_from_slice(&7u64.to_be_bytes());
        plaintext.extend_from_slice(&1u64.to_be_bytes());

        let keys = parse_plaintext(&plaintext, &context).unwrap();

        assert_eq!(keys.session_secret, [6; 32]);
        assert_eq!(keys.generation, 7);
        assert_eq!(keys.lease_sequence, 1);
        plaintext[43] = 8;
        assert!(parse_plaintext(&plaintext, &context).is_err());
    }

    #[test]
    fn transcript_uses_raw_ids_and_big_endian_numbers() {
        let context = SessionWrapContext {
            session_id: Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap(),
            device_id: Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
            generation: 7,
            auth_release_id: Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
            auth_build_id: "a7mc-bootstrapper-test",
            auth_binding_hash: [4; 32],
            start_request_hash: [5; 32],
        };
        let info = kdf_info(&context).unwrap();

        assert!(info.windows(8).any(|window| window == 7u64.to_be_bytes()));
        assert!(
            info.windows(16)
                .any(|window| window == context.session_id.as_bytes())
        );
    }
}
