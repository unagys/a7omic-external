use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce, Tag};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use semver::Version;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use wasmi::{Engine as WasmEngine, Linker, Module, Store};
use zeroize::{Zeroize, Zeroizing};

struct ManifestFields<'a> {
    script_id: &'a str,
    build_id: &'a str,
    client_version: &'a Version,
    min_client_version: &'a Version,
    ciphertext_size: usize,
    nonce: &'a [u8; 12],
    tag: &'a [u8],
    cipher_hash: &'a [u8; 32],
    plain_hash: &'a [u8; 32],
}

fn main() -> Result<(), String> {
    let arguments = env::args().collect::<Vec<_>>();
    if arguments.get(1).map(String::as_str) == Some("verify") {
        if arguments.len() != 4 {
            return Err("usage: a7mc_pack verify <core.bin> <release_manifest.json>".to_string());
        }
        let key = load_key()?;
        let ciphertext = fs::read(&arguments[2])
            .map_err(|_| "encrypted release core could not be read".to_string())?;
        let manifest = fs::read(&arguments[3])
            .map_err(|_| "release manifest could not be read".to_string())?;
        return verify_release(&key, &ciphertext, &manifest);
    }
    if arguments.len() != 7 {
        return Err(
            "usage: a7mc_pack <core.wat> <output-directory> <build-id> <script-id> <client-version> <min-client-version>"
                .to_string(),
        );
    }
    let source_path = PathBuf::from(&arguments[1]);
    let output_directory = PathBuf::from(&arguments[2]);
    let build_id = validate_build_id(&arguments[3])?;
    let script_id = validate_script_id(&arguments[4])?;
    let client_version = Version::parse(&arguments[5])
        .map_err(|_| "client version must be canonical semver".to_string())?;
    let min_client_version = Version::parse(&arguments[6])
        .map_err(|_| "minimum client version must be canonical semver".to_string())?;
    if client_version.to_string() != arguments[5]
        || min_client_version.to_string() != arguments[6]
        || min_client_version > client_version
    {
        return Err("release versions are not canonical or compatible".to_string());
    }

    let key = load_key()?;
    let source = fs::read(&source_path).map_err(|_| "core source could not be read".to_string())?;
    let wasm = Zeroizing::new(
        wat::parse_bytes(&source)
            .map_err(|_| "core source is not valid WebAssembly text".to_string())?
            .into_owned(),
    );
    let plain_hash: [u8; 32] = Sha256::digest(wasm.as_slice()).into();
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).map_err(|_| "release nonce generation failed".to_string())?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|_| "release cipher initialization failed".to_string())?;
    let mut ciphertext = wasm.to_vec();
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(&nonce), b"", &mut ciphertext)
        .map_err(|_| "release core encryption failed".to_string())?;
    let cipher_hash: [u8; 32] = Sha256::digest(&ciphertext).into();
    verify_package(&key, &nonce, tag.as_slice(), &ciphertext, &wasm)?;

    fs::create_dir_all(&output_directory)
        .map_err(|_| "release output directory could not be created".to_string())?;
    fs::write(output_directory.join("core.bin"), &ciphertext)
        .map_err(|_| "encrypted release core could not be written".to_string())?;
    let manifest = encode_manifest(ManifestFields {
        script_id,
        build_id,
        client_version: &client_version,
        min_client_version: &min_client_version,
        ciphertext_size: ciphertext.len(),
        nonce: &nonce,
        tag: tag.as_slice(),
        cipher_hash: &cipher_hash,
        plain_hash: &plain_hash,
    })?;
    fs::write(output_directory.join("release_manifest.json"), manifest)
        .map_err(|_| "release manifest could not be written".to_string())?;
    Ok(())
}

fn encode_manifest(fields: ManifestFields<'_>) -> Result<Vec<u8>, String> {
    let manifest = json!({
        "schema": "a7mc-release/1",
        "script_id": fields.script_id,
        "build_id": fields.build_id,
        "algorithm": "aes-256-gcm",
        "client_version": fields.client_version.to_string(),
        "min_client_version": fields.min_client_version.to_string(),
        "ciphertext_size": fields.ciphertext_size,
        "cipher_hash": URL_SAFE_NO_PAD.encode(fields.cipher_hash),
        "plain_hash": URL_SAFE_NO_PAD.encode(fields.plain_hash),
        "core_nonce": URL_SAFE_NO_PAD.encode(fields.nonce),
        "core_tag": URL_SAFE_NO_PAD.encode(fields.tag),
    });
    serde_json::to_vec_pretty(&manifest).map_err(|_| "manifest encoding failed".to_string())
}

fn verify_release(key: &[u8; 32], ciphertext: &[u8], manifest_bytes: &[u8]) -> Result<(), String> {
    let manifest: Value = serde_json::from_slice(manifest_bytes)
        .map_err(|_| "release manifest is not valid JSON".to_string())?;
    let object = manifest
        .as_object()
        .ok_or_else(|| "release manifest must be an object".to_string())?;
    let expected_fields = [
        "schema",
        "script_id",
        "build_id",
        "algorithm",
        "client_version",
        "min_client_version",
        "ciphertext_size",
        "cipher_hash",
        "plain_hash",
        "core_nonce",
        "core_tag",
    ];
    if object.len() != expected_fields.len()
        || expected_fields
            .iter()
            .any(|field| !object.contains_key(*field))
    {
        return Err("release manifest fields are invalid".to_string());
    }
    if object.get("schema").and_then(Value::as_str) != Some("a7mc-release/1")
        || object.get("algorithm").and_then(Value::as_str) != Some("aes-256-gcm")
    {
        return Err("release manifest version or algorithm is invalid".to_string());
    }
    let script_id = manifest_string(object, "script_id")?;
    validate_script_id(script_id)?;
    let build_id = manifest_string(object, "build_id")?;
    validate_build_id(build_id)?;
    let client_text = manifest_string(object, "client_version")?;
    let minimum_text = manifest_string(object, "min_client_version")?;
    let client =
        Version::parse(client_text).map_err(|_| "release client version is invalid".to_string())?;
    let minimum = Version::parse(minimum_text)
        .map_err(|_| "release minimum client version is invalid".to_string())?;
    if client.to_string() != client_text || minimum.to_string() != minimum_text || minimum > client
    {
        return Err("release versions are not canonical or compatible".to_string());
    }
    if object.get("ciphertext_size").and_then(Value::as_u64) != u64::try_from(ciphertext.len()).ok()
    {
        return Err("release manifest ciphertext size is invalid".to_string());
    }
    let nonce = decode_manifest_bytes(object, "core_nonce", 12)?;
    let tag = decode_manifest_bytes(object, "core_tag", 16)?;
    let expected_cipher_hash = decode_manifest_bytes(object, "cipher_hash", 32)?;
    let expected_plain_hash = decode_manifest_bytes(object, "plain_hash", 32)?;
    let actual_cipher_hash: [u8; 32] = Sha256::digest(ciphertext).into();
    if actual_cipher_hash.as_slice() != expected_cipher_hash.as_slice() {
        return Err("encrypted release core hash does not match the manifest".to_string());
    }
    let canonical = encode_manifest(ManifestFields {
        script_id,
        build_id,
        client_version: &client,
        min_client_version: &minimum,
        ciphertext_size: ciphertext.len(),
        nonce: nonce
            .as_slice()
            .try_into()
            .map_err(|_| "release nonce is invalid".to_string())?,
        tag: &tag,
        cipher_hash: &actual_cipher_hash,
        plain_hash: expected_plain_hash
            .as_slice()
            .try_into()
            .map_err(|_| "release plaintext hash is invalid".to_string())?,
    })?;
    if canonical != manifest_bytes {
        return Err("release manifest is not canonical".to_string());
    }
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| "release verification cipher initialization failed".to_string())?;
    let mut plaintext = Zeroizing::new(ciphertext.to_vec());
    cipher
        .decrypt_in_place_detached(
            Nonce::from_slice(&nonce),
            b"",
            plaintext.as_mut(),
            Tag::from_slice(&tag),
        )
        .map_err(|_| "encrypted release core authentication failed".to_string())?;
    let actual_plain_hash: [u8; 32] = Sha256::digest(plaintext.as_slice()).into();
    if actual_plain_hash.as_slice() != expected_plain_hash.as_slice() {
        return Err("release plaintext hash does not match the manifest".to_string());
    }
    verify_wasm(&plaintext)
}

fn manifest_string<'a>(object: &'a Map<String, Value>, field: &str) -> Result<&'a str, String> {
    object
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("release manifest field {field} is invalid"))
}

fn decode_manifest_bytes(
    object: &Map<String, Value>,
    field: &str,
    expected_length: usize,
) -> Result<Vec<u8>, String> {
    let encoded = manifest_string(object, field)?;
    if encoded.is_empty()
        || encoded.contains('=')
        || !encoded
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(format!(
            "release manifest field {field} is not canonical base64url"
        ));
    }
    let decoded = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| format!("release manifest field {field} is not valid base64url"))?;
    if decoded.len() != expected_length || URL_SAFE_NO_PAD.encode(&decoded) != encoded {
        return Err(format!(
            "release manifest field {field} has an invalid length or encoding"
        ));
    }
    Ok(decoded)
}

fn verify_package(
    key: &[u8; 32],
    nonce: &[u8; 12],
    tag: &[u8],
    ciphertext: &[u8],
    expected: &[u8],
) -> Result<(), String> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| "release verification cipher initialization failed".to_string())?;
    let mut decrypted = Zeroizing::new(ciphertext.to_vec());
    cipher
        .decrypt_in_place_detached(
            Nonce::from_slice(nonce),
            b"",
            decrypted.as_mut(),
            Tag::from_slice(tag),
        )
        .map_err(|_| "encrypted release core failed its own authentication check".to_string())?;
    if decrypted.as_slice() != expected {
        return Err("encrypted release core did not round-trip exactly".to_string());
    }
    verify_wasm(&decrypted)
}

fn verify_wasm(wasm: &[u8]) -> Result<(), String> {
    let engine = WasmEngine::default();
    let module = Module::new(&engine, wasm)
        .map_err(|_| "encrypted release core is not executable WebAssembly".to_string())?;
    if module.imports().next().is_some() {
        return Err("encrypted release core has imports".to_string());
    }
    let mut exports = module
        .exports()
        .map(|export| export.name().to_string())
        .collect::<Vec<_>>();
    exports.sort_unstable();
    if exports != ["a7mc_authorize", "a7mc_bind", "a7mc_clear"] {
        return Err("encrypted release core export surface is invalid".to_string());
    }
    let mut store = Store::new(&engine, ());
    let instance = Linker::<()>::new(&engine)
        .instantiate_and_start(&mut store, &module)
        .map_err(|_| "encrypted release core has imports or startup behavior".to_string())?;
    let authorize = instance
        .get_typed_func::<(i32, i64, i64, i64), i64>(&store, "a7mc_authorize")
        .map_err(|_| "encrypted release core ABI is invalid".to_string())?;
    let bind = instance
        .get_typed_func::<(i64, i64, i64, i64), i64>(&store, "a7mc_bind")
        .map_err(|_| "encrypted release core ABI is invalid".to_string())?;
    let clear = instance
        .get_typed_func::<(), ()>(&store, "a7mc_clear")
        .map_err(|_| "encrypted release core ABI is invalid".to_string())?;
    if authorize
        .call(&mut store, (1, 1, 1, 1))
        .map_err(|_| "encrypted release core pre-bind check trapped".to_string())?
        != 0
    {
        return Err("encrypted release core authorized before session binding".to_string());
    }
    let bind_words = [1u64, 2, 3, 4];
    if bind
        .call(&mut store, (1, 2, 3, 4))
        .map_err(|_| "encrypted release core session binding trapped".to_string())? as u64
        != bind_receipt(&bind_words)
    {
        return Err("encrypted release core rejected session binding".to_string());
    }
    for capability in [1, 2] {
        let result = authorize
            .call(&mut store, (capability, 1, 1, 1))
            .map_err(|_| "encrypted release core authorization trapped".to_string())?;
        if result as u64 != authorize_receipt(&bind_words, capability as u64, 1, 1, 1) {
            return Err("encrypted release core denied a required capability".to_string());
        }
    }
    for capability in [0, 3, i32::MAX] {
        let result = authorize
            .call(&mut store, (capability, 1, 1, 1))
            .map_err(|_| "encrypted release core denial check trapped".to_string())?;
        if result != 0 {
            return Err("encrypted release core accepted an unknown capability".to_string());
        }
    }
    clear
        .call(&mut store, ())
        .map_err(|_| "encrypted release core clear trapped".to_string())?;
    if authorize
        .call(&mut store, (1, 1, 1, 1))
        .map_err(|_| "encrypted release core post-clear check trapped".to_string())?
        != 0
    {
        return Err("encrypted release core authorized after session clear".to_string());
    }
    let mut second_store = Store::new(&engine, ());
    let second_instance = Linker::<()>::new(&engine)
        .instantiate_and_start(&mut second_store, &module)
        .map_err(|_| "encrypted release core second startup failed".to_string())?;
    let second_bind = second_instance
        .get_typed_func::<(i64, i64, i64, i64), i64>(&second_store, "a7mc_bind")
        .map_err(|_| "encrypted release core ABI is invalid".to_string())?;
    let second_authorize = second_instance
        .get_typed_func::<(i32, i64, i64, i64), i64>(&second_store, "a7mc_authorize")
        .map_err(|_| "encrypted release core ABI is invalid".to_string())?;
    let second_clear = second_instance
        .get_typed_func::<(), ()>(&second_store, "a7mc_clear")
        .map_err(|_| "encrypted release core ABI is invalid".to_string())?;
    let second_words = [5u64, 6, 7, 8];
    let second_bind_result = second_bind
        .call(&mut second_store, (5, 6, 7, 8))
        .map_err(|_| "encrypted release core second binding trapped".to_string())?
        as u64;
    if second_bind_result != bind_receipt(&second_words) {
        return Err("encrypted release core second binding receipt is invalid".to_string());
    }
    let second_result = second_authorize
        .call(&mut second_store, (1, 1, 1, 1))
        .map_err(|_| "encrypted release core second authorization trapped".to_string())?
        as u64;
    if second_result != authorize_receipt(&second_words, 1, 1, 1, 1)
        || second_result == authorize_receipt(&bind_words, 1, 1, 1, 1)
    {
        return Err("encrypted release core is not bound to the supplied key".to_string());
    }
    second_clear
        .call(&mut second_store, ())
        .map_err(|_| "encrypted release core second clear trapped".to_string())?;
    Ok(())
}

fn bind_receipt(key_words: &[u64; 4]) -> u64 {
    (key_words[0]
        ^ key_words[1].rotate_left(13)
        ^ key_words[2].rotate_left(31)
        ^ key_words[3].rotate_right(17))
        | 1
}

fn authorize_receipt(
    key_words: &[u64; 4],
    capability: u64,
    generation: u64,
    sequence: u64,
    epoch: u64,
) -> u64 {
    (generation.rotate_left(17)
        ^ sequence.rotate_right(29)
        ^ epoch
        ^ key_words[0]
        ^ key_words[1].rotate_left(11)
        ^ key_words[2].rotate_right(23)
        ^ key_words[3]
        ^ capability.wrapping_mul(4_354_685_564_936_845_355)
        ^ 4_708_316_460_051_849_797)
        | 1
}

fn load_key() -> Result<Zeroizing<[u8; 32]>, String> {
    read_key(io::stdin().lock())
}

fn read_key(mut reader: impl Read) -> Result<Zeroizing<[u8; 32]>, String> {
    let mut key = Zeroizing::new([0u8; 32]);
    reader.read_exact(key.as_mut()).map_err(|_| {
        "A7MC release DEK must be supplied as exactly 32 raw stdin bytes".to_string()
    })?;
    let mut extra = [0u8; 1];
    if reader
        .read(&mut extra)
        .map_err(|_| "A7MC release DEK stdin could not be read".to_string())?
        != 0
    {
        extra.zeroize();
        return Err("A7MC release DEK stdin contains extra bytes".to_string());
    }
    Ok(key)
}

fn validate_build_id(value: &str) -> Result<&str, String> {
    let valid = !value.is_empty()
        && value.len() <= 96
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    valid
        .then_some(value)
        .ok_or_else(|| "build id is invalid".to_string())
}

fn validate_script_id(value: &str) -> Result<&str, String> {
    let bytes = value.as_bytes();
    let valid = bytes.len() == 36
        && [8, 13, 18, 23]
            .into_iter()
            .all(|index| bytes[index] == b'-')
        && bytes.iter().enumerate().all(|(index, byte)| {
            matches!(index, 8 | 13 | 18 | 23)
                || byte.is_ascii_digit()
                || matches!(byte, b'a'..=b'f')
        })
        && matches!(bytes[14], b'1'..=b'5')
        && matches!(bytes[19], b'8' | b'9' | b'a' | b'b');
    valid
        .then_some(value)
        .ok_or_else(|| "script id is invalid".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes_gcm::aead::AeadInPlace;

    #[test]
    fn accepts_only_an_exact_raw_key() {
        let expected = [7u8; 32];

        assert_eq!(read_key(expected.as_slice()).unwrap().as_ref(), &expected);
        assert!(read_key(&expected[..31]).is_err());
        assert!(read_key([expected.as_slice(), &[8]].concat().as_slice()).is_err());
    }

    #[test]
    fn receipt_vectors_match_the_locked_public_contract() {
        let first = [1, 2, 3, 4];
        let second = [5, 6, 7, 8];

        assert_eq!(bind_receipt(&first), 0x0002_0001_8000_4001);
        assert_eq!(authorize_receipt(&first, 1, 1, 1, 1), 0x7d39_b9a5_1515_0a6b);
        assert_eq!(authorize_receipt(&first, 2, 1, 1, 1), 0x398a_ac32_16a8_0217);
        assert_eq!(bind_receipt(&second), 0x0004_0003_8000_c005);
        assert_eq!(
            authorize_receipt(&second, 1, 1, 1, 1),
            0x7d39_b1a5_1515_2a63
        );
        assert_eq!(
            authorize_receipt(&second, 2, 1, 1, 1),
            0x398a_a432_16a8_221f
        );
    }

    #[test]
    fn verifies_the_exact_release_key_manifest_and_core() {
        let key = [9u8; 32];
        let nonce = [3u8; 12];
        let source = include_bytes!("../../../src-tauri/a7mc-core/core.wat");
        let wasm = wat::parse_bytes(source).unwrap().into_owned();
        let plain_hash: [u8; 32] = Sha256::digest(&wasm).into();
        let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
        let mut ciphertext = wasm.clone();
        let tag = cipher
            .encrypt_in_place_detached(Nonce::from_slice(&nonce), b"", &mut ciphertext)
            .unwrap();
        let cipher_hash: [u8; 32] = Sha256::digest(&ciphertext).into();
        let client_version = Version::parse("1.0.0").unwrap();
        let min_client_version = Version::parse("1.0.0").unwrap();
        let manifest = encode_manifest(ManifestFields {
            script_id: "0940dc87-6c8d-45a8-870e-effa718ca93a",
            build_id: "verify-test-1",
            client_version: &client_version,
            min_client_version: &min_client_version,
            ciphertext_size: ciphertext.len(),
            nonce: &nonce,
            tag: &tag,
            cipher_hash: &cipher_hash,
            plain_hash: &plain_hash,
        })
        .unwrap();

        assert!(verify_release(&key, &ciphertext, &manifest).is_ok());
        assert!(verify_release(&[8u8; 32], &ciphertext, &manifest).is_err());

        let mut noncanonical = manifest.clone();
        noncanonical.push(b'\n');
        assert_eq!(
            verify_release(&key, &ciphertext, &noncanonical).unwrap_err(),
            "release manifest is not canonical"
        );

        ciphertext[0] ^= 1;
        assert!(verify_release(&key, &ciphertext, &manifest).is_err());
    }
}
