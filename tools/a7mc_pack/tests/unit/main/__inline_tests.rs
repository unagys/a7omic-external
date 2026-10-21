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
    let source = include_bytes!("../../../../../apps/desktop/a7mc-core/core.wat");
    let wasm = wat::parse_bytes(source).unwrap().into_owned();
    let plain_hash: [u8; 32] = Sha256::digest(&wasm).into();
    let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
    let mut ciphertext = wasm.clone();
    let tag = cipher.encrypt_in_place_detached(Nonce::from_slice(&nonce), b"", &mut ciphertext).unwrap();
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
