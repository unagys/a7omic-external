use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce, Tag};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::device::{DeviceIdentity, DeviceKeys};

const __wrap_kdf_domain: &[u8] = b"A7MC-WRAP-KDF-V1";
const __wrap_aad_domain: &[u8] = b"A7MC-WRAP-AAD-V1";
const __core_bind_kdf_domain: &[u8] = b"A7MC-CORE-BIND-KDF-V1";
const __core_bind_salt_domain: &[u8] = b"lua-aegis/a7mc/core-bind/v1";
const __wrap_magic: &[u8; 4] = b"A7W1";
const __wrap_plaintext_bytes: usize = 84;

pub struct WrapContext<'a> {
    pub session_id: Uuid,
    pub device_id: Uuid,
    pub generation: u64,
    pub release_id: Uuid,
    pub build_id: &'a str,
    pub cipher_hash: [u8; 32],
    pub plain_hash: [u8; 32],
    pub request_hash: [u8; 32],
}

pub struct WrappedEnvelope<'a> {
    pub server_sec1: &'a [u8],
    pub salt: [u8; 32],
    pub iv: [u8; 12],
    pub ciphertext: &'a [u8],
    pub tag: [u8; 16],
}

pub struct CoreBindContext<'a> {
    pub session_id: Uuid,
    pub device_id: Uuid,
    pub release_id: Uuid,
    pub build_id: &'a str,
    pub generation: u64,
    pub cipher_hash: [u8; 32],
    pub plain_hash: [u8; 32],
}

pub struct UnwrappedKeys {
    pub session_secret: [u8; 32],
    pub release_dek: [u8; 32],
    pub generation: u64,
    pub lease_sequence: u64,
}

impl Drop for UnwrappedKeys {
    fn drop(&mut self) {

        self.session_secret.zeroize();
        self.release_dek.zeroize();
        self.generation.zeroize();
        self.lease_sequence.zeroize();

    }
}

pub fn unwrap_device_keys(
    device: &DeviceKeys,
    context: &WrapContext<'_>,
    envelope: &WrappedEnvelope<'_>,
) -> Result<UnwrappedKeys, String> {

    let shared_x = Zeroizing::new(device.derive_shared_x(envelope.server_sec1)?);
    decrypt_wrap(&shared_x, context, envelope)

}

fn decrypt_wrap(
    shared_x: &[u8; 32],
    context: &WrapContext<'_>,
    envelope: &WrappedEnvelope<'_>,
) -> Result<UnwrappedKeys, String> {

    if envelope.ciphertext.len() != __wrap_plaintext_bytes {
        return Err("wrapped key payload length is invalid".to_string());
    }
    let info = wrap_info(context)?;
    let hkdf = Hkdf::<Sha256>::new(Some(&envelope.salt), shared_x);
    let mut key = Zeroizing::new([0u8; 32]);
    hkdf.expand(&info, key.as_mut()).map_err(|_| "wrapped key derivation failed".to_string())?;
    let cipher =
        Aes256Gcm::new_from_slice(key.as_ref()).map_err(|_| "wrapped key cipher initialization failed".to_string())?;
    let aad = wrap_aad(context)?;
    let mut plaintext = Zeroizing::new(envelope.ciphertext.to_vec());
    let iv = Nonce::from(envelope.iv);
    let tag = Tag::from(envelope.tag);
    cipher
        .decrypt_in_place_detached(&iv, &aad, plaintext.as_mut(), &tag)
        .map_err(|_| "wrapped key authentication failed".to_string())?;
    parse_wrap(&plaintext, context.generation)

}

pub fn decrypt_core(
    release_dek: &[u8; 32],
    nonce: &[u8; 12],
    tag: &[u8; 16],
    ciphertext: &[u8],
    expected_cipher_hash: &[u8; 32],
    expected_plain_hash: &[u8; 32],
) -> Result<Zeroizing<Vec<u8>>, String> {

    if !constant_time_equal(&Sha256::digest(ciphertext), expected_cipher_hash) {
        return Err("core ciphertext hash does not match the signed manifest".to_string());
    }
    let cipher = Aes256Gcm::new_from_slice(release_dek).map_err(|_| "core cipher initialization failed".to_string())?;
    let mut plaintext = Zeroizing::new(ciphertext.to_vec());
    let nonce = Nonce::from(*nonce);
    let tag = Tag::from(*tag);
    cipher
        .decrypt_in_place_detached(&nonce, b"", plaintext.as_mut(), &tag)
        .map_err(|_| "core authentication failed".to_string())?;
    if !constant_time_equal(&Sha256::digest(plaintext.as_slice()), expected_plain_hash) {
        return Err("core plaintext hash does not match the signed manifest".to_string());
    }
    Ok(plaintext)

}

pub fn derive_core_bind_key(
    session_secret: &[u8; 32],
    context: &CoreBindContext<'_>,
) -> Result<Zeroizing<[u8; 32]>, String> {

    if !context.build_id.is_ascii() || context.build_id.is_empty() {
        return Err("core binding build id is invalid".to_string());
    }
    let mut info = Vec::with_capacity(180 + context.build_id.len());
    push_lp(&mut info, __core_bind_kdf_domain)?;
    push_lp(&mut info, context.session_id.as_bytes())?;
    push_lp(&mut info, context.device_id.as_bytes())?;
    push_lp(&mut info, context.release_id.as_bytes())?;
    push_lp(&mut info, context.build_id.as_bytes())?;
    push_lp(&mut info, &context.generation.to_be_bytes())?;
    push_lp(&mut info, &context.cipher_hash)?;
    push_lp(&mut info, &context.plain_hash)?;
    let salt = Sha256::digest(__core_bind_salt_domain);
    let hkdf = Hkdf::<Sha256>::new(Some(&salt), session_secret);
    let mut key = Zeroizing::new([0u8; 32]);
    hkdf.expand(&info, key.as_mut()).map_err(|_| "core binding key derivation failed".to_string())?;
    Ok(key)

}

fn parse_wrap(raw: &[u8], expected_generation: u64) -> Result<UnwrappedKeys, String> {

    if raw.len() != __wrap_plaintext_bytes || &raw[..4] != __wrap_magic {
        return Err("wrapped key plaintext is invalid".to_string());
    }
    let generation = u64::from_be_bytes(raw[68..76].try_into().unwrap());
    let lease_sequence = u64::from_be_bytes(raw[76..84].try_into().unwrap());
    if generation != expected_generation || lease_sequence != 1 {
        return Err("wrapped key generation or sequence is invalid".to_string());
    }
    Ok(UnwrappedKeys {
        session_secret: raw[4..36].try_into().unwrap(),
        release_dek: raw[36..68].try_into().unwrap(),
        generation,
        lease_sequence,
    })

}

fn wrap_info(context: &WrapContext<'_>) -> Result<Vec<u8>, String> {

    let mut output = Vec::with_capacity(160);
    push_lp(&mut output, __wrap_kdf_domain)?;
    push_lp(&mut output, context.session_id.as_bytes())?;
    push_lp(&mut output, context.device_id.as_bytes())?;
    push_lp(&mut output, &context.generation.to_be_bytes())?;
    push_lp(&mut output, context.release_id.as_bytes())?;
    push_lp(&mut output, &context.request_hash)?;
    Ok(output)

}

fn wrap_aad(context: &WrapContext<'_>) -> Result<Vec<u8>, String> {

    if !context.build_id.is_ascii() || context.build_id.is_empty() {
        return Err("wrapped key build id is invalid".to_string());
    }
    let mut output = Vec::with_capacity(200 + context.build_id.len());
    push_lp(&mut output, __wrap_aad_domain)?;
    push_lp(&mut output, context.session_id.as_bytes())?;
    push_lp(&mut output, context.device_id.as_bytes())?;
    push_lp(&mut output, context.build_id.as_bytes())?;
    push_lp(&mut output, &context.cipher_hash)?;
    push_lp(&mut output, &context.plain_hash)?;
    push_lp(&mut output, &context.request_hash)?;
    Ok(output)

}

fn push_lp(output: &mut Vec<u8>, value: &[u8]) -> Result<(), String> {

    let length = u32::try_from(value.len()).map_err(|_| "wrap field is too large".to_string())?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())

}

fn constant_time_equal(left: &[u8], right: &[u8]) -> bool {

    if left.len() != right.len() {
        return false;
    }
    left.iter().zip(right).fold(0u8, |difference, (left, right)| difference | (left ^ right)) == 0

}

#[cfg(test)]
#[path = "../tests/unit/core_crypto/__inline_tests.rs"]
mod tests;
