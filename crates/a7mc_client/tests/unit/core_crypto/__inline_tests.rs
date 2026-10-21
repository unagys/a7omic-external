use super::*;

fn context() -> WrapContext<'static> {

    WrapContext {
        session_id: Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
        device_id: Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
        generation: 7,
        release_id: Uuid::parse_str("44444444-4444-4444-8444-444444444444").unwrap(),
        build_id: "a7mc-windows-test",
        cipher_hash: [1; 32],
        plain_hash: [2; 32],
        request_hash: [3; 32],
    }

}

#[test]
fn wrap_info_uses_raw_uuid_and_big_endian_generation() {

    let context = context();
    let info = wrap_info(&context).unwrap();
    let generation = context.generation.to_be_bytes();

    assert!(
        info.windows(16)
            .any(|window| window == context.session_id.as_bytes())
    );
    assert!(info.windows(8).any(|window| window == generation));
    assert!(
        !info
            .windows(36)
            .any(|window| window == context.session_id.to_string().as_bytes())
    );

}

#[test]
fn parses_only_exact_bound_wrap_plaintext() {

    let mut raw = [0u8; __wrap_plaintext_bytes];
    raw[..4].copy_from_slice(__wrap_magic);
    raw[4..36].copy_from_slice(&[4; 32]);
    raw[36..68].copy_from_slice(&[5; 32]);
    raw[68..76].copy_from_slice(&7u64.to_be_bytes());
    raw[76..84].copy_from_slice(&1u64.to_be_bytes());

    let parsed = parse_wrap(&raw, 7).unwrap();
    assert_eq!(parsed.session_secret, [4; 32]);
    assert_eq!(parsed.release_dek, [5; 32]);
    assert!(parse_wrap(&raw, 8).is_err());
    raw[0] ^= 1;
    assert!(parse_wrap(&raw, 7).is_err());

}

#[test]
fn core_decrypt_checks_both_hashes_and_gcm_tag() {

    let key = [9u8; 32];
    let nonce = [8u8; 12];
    let plaintext = b"encrypted a7mc core fixture";
    let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
    let mut encrypted = plaintext.to_vec();
    let nonce_value = Nonce::from(nonce);
    let tag = cipher.encrypt_in_place_detached(&nonce_value, b"", &mut encrypted).unwrap();
    let tag: [u8; 16] = tag.into();
    let cipher_hash: [u8; 32] = Sha256::digest(&encrypted).into();
    let plain_hash: [u8; 32] = Sha256::digest(plaintext).into();

    let decrypted = decrypt_core(&key, &nonce, &tag, &encrypted, &cipher_hash, &plain_hash).unwrap();
    assert_eq!(decrypted.as_slice(), plaintext);

    let mut wrong_tag = tag;
    wrong_tag[0] ^= 1;
    assert!(
        decrypt_core(
            &key,
            &nonce,
            &wrong_tag,
            &encrypted,
            &cipher_hash,
            &plain_hash,
        )
        .is_err()
    );
    assert!(decrypt_core(&key, &nonce, &tag, &encrypted, &[0; 32], &plain_hash,).is_err());

}

#[test]
fn core_binding_key_is_domain_and_identity_separated() {

    let wrap = context();
    let mut context = CoreBindContext {
        session_id: wrap.session_id,
        device_id: wrap.device_id,
        release_id: wrap.release_id,
        build_id: wrap.build_id,
        generation: wrap.generation,
        cipher_hash: wrap.cipher_hash,
        plain_hash: wrap.plain_hash,
    };
    let first = derive_core_bind_key(&[7; 32], &context).unwrap();
    let another_secret = derive_core_bind_key(&[8; 32], &context).unwrap();
    context.generation += 1;
    let another_generation = derive_core_bind_key(&[7; 32], &context).unwrap();

    assert_ne!(first.as_ref(), &[7; 32]);
    assert_ne!(first.as_ref(), another_secret.as_ref());
    assert_ne!(first.as_ref(), another_generation.as_ref());

}
