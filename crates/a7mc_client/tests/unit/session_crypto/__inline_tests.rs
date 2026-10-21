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
    let mut plaintext = Vec::from(__magic);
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
