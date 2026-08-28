use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD;

    #[test]
    fn request_spkis_use_canonical_standard_base64() {
        let sign_spki = [0xfb; 91];
        let wrap_spki = [0xff; 91];
        let body = init_request(&release(), &sign_spki, &wrap_spki).unwrap();
        let fields: Value = serde_json::from_slice(&body).unwrap();
        let fields = fields.as_array().unwrap();

        assert_eq!(fields[8], STANDARD.encode(sign_spki));
        assert_eq!(fields[10], STANDARD.encode(wrap_spki));
        assert!(fields[8].as_str().unwrap().contains('+'));
        assert!(fields[10].as_str().unwrap().contains('/'));
    }

    use ed25519_dalek::pkcs8::EncodePublicKey;
    use ed25519_dalek::{Signer, SigningKey};

    fn release() -> ReleaseIdentity<'static> {
        ReleaseIdentity {
            script_id: Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap(),
            client_version: "1.0.0",
            build_id: "a7mc-windows-test",
            cipher_hash: [7; 32],
        }
    }

    fn auth_identity(purpose: AuthPurpose) -> AuthIdentity<'static> {
        AuthIdentity {
            script_id: Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap(),
            client_version: "1.0.0",
            auth_release_id: Uuid::parse_str("44444444-4444-4444-8444-444444444444").unwrap(),
            auth_build_id: "a7mc-bootstrapper-auth-test",
            auth_binding_hash: [7; 32],
            client_release_id: Uuid::parse_str("55555555-5555-4555-8555-555555555555").unwrap(),
            client_build_id: "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-1",
            purpose,
        }
    }

    fn init_response() -> InitResponse {
        InitResponse {
            session_id: Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
            challenge: [1; 32],
            pre_session_secret: [2; 32],
            pre_session_expires_at_s: 1_030,
            server_time_s: 1_000,
            device_state: "new".to_string(),
            sign_thumbprint: None,
            wrap_thumbprint: None,
            release_id: Uuid::parse_str("44444444-4444-4444-8444-444444444444").unwrap(),
            build_id: "a7mc-windows-test".to_string(),
            cipher_hash: [7; 32],
            min_client_version: Version::parse("1.0.0").unwrap(),
        }
    }

    fn lease_claims(sequence: u64, issued_at_s: u64) -> LeaseClaims {
        LeaseClaims {
            session_id: Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
            device_id: Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
            generation: 7,
            release_id: Uuid::parse_str("44444444-4444-4444-8444-444444444444").unwrap(),
            build_id: "a7mc-windows-test".to_string(),
            cipher_hash: [7; 32],
            plain_hash: [8; 32],
            min_client_version: Version::parse("1.0.0").unwrap(),
            issued_at_s,
            not_before_s: issued_at_s,
            expires_at_s: issued_at_s + 90,
            sequence,
        }
    }

    #[test]
    fn request_bodies_match_deployed_v1_contract() {
        let body = init_request(&release(), &[1; 91], &[2; 91]).unwrap();
        let fields: Value = serde_json::from_slice(&body).unwrap();
        let fields = fields.as_array().unwrap();

        assert_eq!(fields.len(), 12);
        assert_eq!(fields[0], 1);
        assert_eq!(fields[7], "ecdsa-p256-sha256");
        assert_eq!(fields[8], STANDARD.encode([1; 91]));
        assert_eq!(fields[10], STANDARD.encode([2; 91]));
        assert_eq!(serde_json::to_vec(fields).unwrap(), body);

        let start = start_request(&[4; 32], &[1; 91], &[2; 91], &release()).unwrap();
        let start_fields: Value = serde_json::from_slice(&start).unwrap();
        let start_fields = start_fields.as_array().unwrap();

        assert_eq!(start_fields.len(), 7);
        assert_eq!(start_fields[0], 1);
        assert_eq!(start_fields[2], STANDARD.encode([1; 91]));
        assert_eq!(start_fields[3], STANDARD.encode([2; 91]));
    }

    #[test]
    fn v2_request_bodies_bind_the_stable_hardware_id() {
        let hardware_id = [3; 32];
        let body = init_request_v2(&release(), &hardware_id, &[1; 91], &[2; 91]).unwrap();
        let fields: Value = serde_json::from_slice(&body).unwrap();
        let fields = fields.as_array().unwrap();

        assert_eq!(fields.len(), 14);
        assert_eq!(fields[0], 2);
        assert_eq!(fields[7], "tpm-ek-sha256-v1");
        assert_eq!(fields[8], URL_SAFE_NO_PAD.encode(hardware_id));
        assert_eq!(fields[10], STANDARD.encode([1; 91]));
        assert_eq!(fields[12], STANDARD.encode([2; 91]));
        assert_eq!(serde_json::to_vec(fields).unwrap(), body);

        let start =
            start_request_v2(&[4; 32], &hardware_id, &[1; 91], &[2; 91], &release()).unwrap();
        let start_fields: Value = serde_json::from_slice(&start).unwrap();
        let start_fields = start_fields.as_array().unwrap();

        assert_eq!(start_fields.len(), 9);
        assert_eq!(start_fields[0], 2);
        assert_eq!(start_fields[2], "tpm-ek-sha256-v1");
        assert_eq!(start_fields[3], URL_SAFE_NO_PAD.encode(hardware_id));
        assert_eq!(start_fields[4], STANDARD.encode([1; 91]));
        assert_eq!(start_fields[5], STANDARD.encode([2; 91]));
    }

    #[test]
    fn v3_request_bodies_bind_bootstrapper_purpose() {
        let hardware_id = [3; 32];
        let body = init_request_v3(
            &auth_identity(AuthPurpose::Bootstrapper),
            &hardware_id,
            &[1; 91],
            &[2; 91],
        )
        .unwrap();
        let fields: Value = serde_json::from_slice(&body).unwrap();
        let fields = fields.as_array().unwrap();

        assert_eq!(fields.len(), 17);
        assert_eq!(fields[0], 3);
        assert_eq!(fields[14], "bootstrapper");
        assert_eq!(fields[15], "55555555-5555-4555-8555-555555555555");
        assert_eq!(serde_json::to_vec(fields).unwrap(), body);

        let start = start_request_v3(
            &[4; 32],
            &hardware_id,
            &[1; 91],
            &[2; 91],
            &auth_identity(AuthPurpose::Runtime),
        )
        .unwrap();
        let start_fields: Value = serde_json::from_slice(&start).unwrap();
        let start_fields = start_fields.as_array().unwrap();

        assert_eq!(start_fields.len(), 12);
        assert_eq!(start_fields[0], 3);
        assert_eq!(start_fields[9], "runtime");
        assert_eq!(start_fields[10], "55555555-5555-4555-8555-555555555555");
        assert_eq!(serde_json::to_vec(start_fields).unwrap(), start);
    }

    #[test]
    fn refresh_body_rejects_noncanonical_metadata() {
        let device = Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap();

        assert!(refresh_request(device, 1, &[0; 32], "1.0.0", "build-1").is_ok());
        assert!(refresh_request(device, 0, &[0; 32], "1.0.0", "build-1").is_err());
        assert!(refresh_request(device, 1, &[0; 32], "01.0.0", "build-1").is_err());
        assert!(refresh_request(device, 1, &[0; 32], "1.0.0", "bad build").is_err());
    }

    #[test]
    fn init_device_state_cannot_lie_about_bound_keys() {
        let challenge = URL_SAFE_NO_PAD.encode([1; 32]);
        let secret = URL_SAFE_NO_PAD.encode([2; 32]);
        let hash = URL_SAFE_NO_PAD.encode([3; 32]);
        let release = "44444444-4444-4444-8444-444444444444";
        let session = "22222222-2222-4222-8222-222222222222";
        let new = format!(
            "[1,\"{session}\",\"{challenge}\",\"{secret}\",\"1030\",\"1000\",\"new\",\"\",\"\",\"claimed\",\"{release}\",\"build-1\",\"{hash}\",\"1.0.0\"]"
        );
        let inconsistent = new.replacen(
            "\"new\",\"\",\"\"",
            &format!("\"known\",\"{hash}\",\"\""),
            1,
        );

        assert!(parse_init_response(new.as_bytes()).is_ok());
        assert!(parse_init_response(inconsistent.as_bytes()).is_err());
    }

    #[test]
    fn init_binding_rejects_another_device_or_release() {
        let sign_spki = [1; 91];
        let wrap_spki = [2; 91];
        let mut response = init_response();

        assert!(validate_init_binding(&response, &release(), &sign_spki, &wrap_spki).is_ok());
        response.device_state = "known".to_string();
        response.sign_thumbprint = Some(Sha256::digest(sign_spki).into());
        response.wrap_thumbprint = Some(Sha256::digest(wrap_spki).into());
        assert!(validate_init_binding(&response, &release(), &sign_spki, &wrap_spki).is_ok());
        response.wrap_thumbprint = Some([9; 32]);
        assert!(validate_init_binding(&response, &release(), &sign_spki, &wrap_spki).is_err());
        response.wrap_thumbprint = Some(Sha256::digest(wrap_spki).into());
        response.build_id = "another-build".to_string();
        assert!(validate_init_binding(&response, &release(), &sign_spki, &wrap_spki).is_err());
    }

    #[test]
    fn start_and_refresh_bind_every_signed_identity() {
        let init = init_response();
        let mut start = StartResponse {
            device_id: Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
            generation: 7,
            manifest: Manifest {
                release_id: Uuid::parse_str("44444444-4444-4444-8444-444444444444").unwrap(),
                build_id: "a7mc-windows-test".to_string(),
                core_nonce: [3; 12],
                core_tag: [4; 16],
                cipher_hash: [7; 32],
                plain_hash: [8; 32],
                min_client_version: Version::parse("1.0.0").unwrap(),
            },
            server_sec1: [4; 65],
            wrap_salt: [5; 32],
            wrap_iv: [6; 12],
            wrapped_ciphertext: [7; 84],
            wrap_tag: [8; 16],
            lease: Vec::new(),
            lease_claims: lease_claims(1, 1_000),
            lease_kid: URL_SAFE_NO_PAD.encode([9; 32]),
            lease_sig: [10; 64],
            server_time_s: 1_010,
        };

        assert!(validate_start_binding(&start, &init, &release()).is_ok());
        start.lease_claims.plain_hash[0] ^= 1;
        assert!(validate_start_binding(&start, &init, &release()).is_err());

        let previous = lease_claims(1, 1_000);
        let mut refresh = RefreshResponse {
            generation: 7,
            lease: Vec::new(),
            lease_claims: lease_claims(2, 1_030),
            lease_kid: URL_SAFE_NO_PAD.encode([9; 32]),
            lease_sig: [10; 64],
            server_time_s: 1_030,
        };
        assert!(validate_refresh_binding(&refresh, &previous, "1.0.0").is_ok());
        refresh.lease_claims.sequence = 3;
        assert!(validate_refresh_binding(&refresh, &previous, "1.0.0").is_err());
    }

    #[test]
    fn lease_parser_binds_identity_hashes_and_time_window() {
        let hash = URL_SAFE_NO_PAD.encode([7; 32]);
        let lease = format!(
            "[1,\"ext.luaegis.net\",\"22222222-2222-4222-8222-222222222222\",\"33333333-3333-4333-8333-333333333333\",\"7\",\"44444444-4444-4444-8444-444444444444\",\"build-1\",\"{hash}\",\"{hash}\",\"1.0.0\",\"1000\",\"1000\",\"1090\",\"1\"]"
        );
        let parsed = parse_lease(lease.as_bytes()).unwrap();

        assert_eq!(parsed.generation, 7);
        assert_eq!(parsed.sequence, 1);
        assert_eq!(parsed.expires_at_s, 1090);
        assert!(
            parse_lease(
                lease
                    .replacen("ext.luaegis.net", "api.luaegis.net", 1)
                    .as_bytes()
            )
            .is_err()
        );
        assert!(parse_lease(lease.replacen("\"1090\"", "\"1091\"", 1).as_bytes()).is_err());
        assert!(parse_lease(lease.replacen("\"7\"", "\"07\"", 1).as_bytes()).is_err());
    }

    #[test]
    fn prior_lease_hash_uses_exact_length_prefixed_tuple() {
        let hash = URL_SAFE_NO_PAD.encode([7; 32]);
        let kid = URL_SAFE_NO_PAD.encode([9; 32]);
        let lease = format!(
            "[1,\"ext.luaegis.net\",\"22222222-2222-4222-8222-222222222222\",\"33333333-3333-4333-8333-333333333333\",\"7\",\"44444444-4444-4444-8444-444444444444\",\"build-1\",\"{hash}\",\"{hash}\",\"1.0.0\",\"1000\",\"1000\",\"1090\",\"1\"]"
        );
        let signature = [10; 64];
        let actual = signed_lease_hash(lease.as_bytes(), &kid, &signature).unwrap();
        let mut expected = Vec::new();
        push_lp(&mut expected, lease.as_bytes()).unwrap();
        push_lp(&mut expected, kid.as_bytes()).unwrap();
        push_lp(&mut expected, &signature).unwrap();

        let expected_digest: [u8; 32] = Sha256::digest(expected).into();
        assert_eq!(actual, expected_digest);
        assert!(signed_lease_hash(b"not-json", &kid, &signature).is_err());
        assert!(signed_lease_hash(lease.as_bytes(), &format!("{kid}="), &signature).is_err());
    }

    #[test]
    fn lease_signature_uses_the_typed_domain_transcript() {
        let lease = lease_claims(1, 1_000);
        let transcript = lease_transcript(&lease).unwrap();
        let signing_key = SigningKey::from_bytes(&[11; 32]);
        let spki = signing_key
            .verifying_key()
            .to_public_key_der()
            .unwrap()
            .as_bytes()
            .to_vec();
        let pins = ServerPins::from_spki(&[spki]).unwrap();
        let kid = URL_SAFE_NO_PAD.encode(Sha256::digest(
            signing_key
                .verifying_key()
                .to_public_key_der()
                .unwrap()
                .as_bytes(),
        ));
        let signature = signing_key.sign(&transcript).to_bytes();

        assert!(verify_signed_lease(&pins, &lease, &kid, &signature).is_ok());
        let mut changed = lease.clone();
        changed.sequence = 2;
        assert!(verify_signed_lease(&pins, &changed, &kid, &signature).is_err());
        assert_eq!(
            &transcript[..4],
            &(__LEASE_DOMAIN.len() as u32).to_be_bytes()
        );
    }

    #[test]
    fn matches_the_mac_lease_v1_golden_vector() {
        let lease_raw = br#"[1,"ext.luaegis.net","22222222-2222-4222-8222-222222222222","33333333-3333-4333-8333-333333333333","7","44444444-4444-4444-8444-444444444444","fixture-build-1","MTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTE","MjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjI","1.0.0","1787418000","1787418000","1787418090","1"]"#;
        let lease = parse_lease(lease_raw).unwrap();
        let transcript = lease_transcript(&lease).unwrap();
        let spki = test_hex(
            "302a300506032b657003210003a107bff3ce10be1d70dd18e74bc09967e4d6309ba50d5f1ddc8664125531b8",
        );
        let pins = ServerPins::from_spki(&[spki]).unwrap();
        let signature: [u8; 64] = test_hex(
            "20713b622dbd3d727185488a6160e0122363ca2a46ae4f88fb7329f53f1a59edfca9c94bf568de588465fae4cbfbd8f8a04c42d9a73069d503140d2458099306",
        )
        .try_into()
        .unwrap();
        let kid = "oFCDfYUHBYLM9zlLCYiEfMMSy4glm4lImfbyOc8XkaU";

        let lease_digest: [u8; 32] = Sha256::digest(lease_raw).into();
        let transcript_digest: [u8; 32] = Sha256::digest(&transcript).into();
        assert_eq!(
            test_hex("275ba5ffb4eaa4ba8a8e7e83e2ab8af2e88bd6ba899ca10e4abf320b2df94d84"),
            lease_digest
        );
        assert_eq!(
            test_hex("1b7366b26dae49054ebe38afcc04e5395900c7bbff83334505095b9582a00fdf"),
            transcript_digest
        );
        assert!(verify_signed_lease(&pins, &lease, kid, &signature).is_ok());
    }

    fn test_hex(value: &str) -> Vec<u8> {
        value
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let high = (pair[0] as char).to_digit(16).unwrap() as u8;
                let low = (pair[1] as char).to_digit(16).unwrap() as u8;
                (high << 4) | low
            })
            .collect()
    }

    #[test]
    fn error_body_is_strict_and_has_no_reason_text() {
        let parsed = parse_error(br#"[1,"AUTH_DENIED",false,"0","1787418000"]"#).unwrap();

        assert_eq!(parsed.machine_code, "AUTH_DENIED");
        assert!(!parsed.retryable);
        assert!(parse_error(br#"[1,"AUTH DENIED",false,"0","1787418000"]"#).is_err());
        assert!(parse_error(br#"[1,"AUTH_DENIED",false,"00","1787418000"]"#).is_err());
    }

    #[test]
    fn error_classifier_rejects_status_and_retry_confusion() {
        let denied = parse_error(br#"[1,"AUTH_DENIED",false,"0","1787418000"]"#).unwrap();
        let limited = parse_error(br#"[1,"RATE_LIMITED",true,"500","1787418000"]"#).unwrap();
        let fake_retry = parse_error(br#"[1,"AUTH_DENIED",true,"500","1787418000"]"#).unwrap();
        let delayed_terminal =
            parse_error(br#"[1,"AUTH_DENIED",false,"500","1787418000"]"#).unwrap();

        assert_eq!(classify_error(401, &denied).unwrap(), ErrorAction::Terminal);
        assert_eq!(
            classify_error(429, &limited).unwrap(),
            ErrorAction::RetryWhileLeaseValid
        );
        assert!(classify_error(403, &denied).is_err());
        assert!(classify_error(401, &fake_retry).is_err());
        assert!(classify_error(401, &delayed_terminal).is_err());
    }
}
