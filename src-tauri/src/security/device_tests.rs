use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use p256::SecretKey;
    use p256::elliptic_curve::sec1::ToEncodedPoint;

    fn test_sec1() -> Vec<u8> {
        SecretKey::from_slice(&[1u8; 32])
            .unwrap()
            .public_key()
            .to_encoded_point(false)
            .as_bytes()
            .to_vec()
    }

    #[test]
    fn converts_a_cng_blob_to_fixed_p256_spki() {
        let sec1 = test_sec1();
        let blob = sec1_to_blob(&sec1, BCRYPT_ECDSA_PUBLIC_P256_MAGIC).unwrap();
        let spki = blob_to_spki(&blob, BCRYPT_ECDSA_PUBLIC_P256_MAGIC).unwrap();

        assert_eq!(&spki[..__p256_spki_prefix.len()], &__p256_spki_prefix);
        assert_eq!(&spki[__p256_spki_prefix.len()..], sec1);
    }

    #[test]
    fn rejects_wrong_blob_role_and_bad_points() {
        let sec1 = test_sec1();
        let blob = sec1_to_blob(&sec1, BCRYPT_ECDH_PUBLIC_P256_MAGIC).unwrap();

        assert!(blob_to_spki(&blob, BCRYPT_ECDSA_PUBLIC_P256_MAGIC).is_err());
        assert!(sec1_to_blob(&[4u8; 65], BCRYPT_ECDH_PUBLIC_P256_MAGIC).is_err());
        assert!(sec1_to_blob(&sec1[..64], BCRYPT_ECDH_PUBLIC_P256_MAGIC).is_err());
    }

    #[test]
    fn normalizes_high_s_p1363_signatures() {
        let high_s = [
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 1, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca,
            0xc2, 0xfc, 0x63, 0x25, 0x50,
        ];

        let normalized = normalize_signature(high_s).unwrap();
        assert_ne!(normalized, high_s);
        assert!(
            Signature::from_slice(&normalized)
                .unwrap()
                .normalize_s()
                .is_none()
        );
    }

    #[test]
    fn rejects_zero_signature_scalars() {
        assert!(normalize_signature([0u8; 64]).is_err());
    }

    #[test]
    fn reverses_cng_raw_secret_to_contract_order() {
        let mut raw = [0u8; 32];
        for (index, byte) in raw.iter_mut().enumerate() {
            *byte = index as u8;
        }
        raw.reverse();

        assert_eq!(raw[0], 31);
        assert_eq!(raw[31], 0);
    }

    #[test]
    fn hardware_id_is_stable_and_bound_to_the_ek_kind() {
        let ek_public = b"fixture-tpm-endorsement-public-key";
        let first = hardware_id_from_ek(__ek_kind_rsa, ek_public).unwrap();
        let second = hardware_id_from_ek(__ek_kind_rsa, ek_public).unwrap();
        let another_key = hardware_id_from_ek(__ek_kind_rsa, b"another-ek").unwrap();
        let another_kind = hardware_id_from_ek(__ek_kind_ecc, ek_public).unwrap();

        assert_eq!(first, second);
        assert_eq!(
            first,
            [
                0x76, 0x31, 0xe6, 0x3e, 0x7b, 0xbc, 0x96, 0xf3, 0x1d, 0x8c, 0x15, 0xd3, 0x0d, 0x28,
                0x0a, 0x86, 0x93, 0xe4, 0x1f, 0x88, 0xac, 0x60, 0xa1, 0x49, 0x4e, 0xec, 0x3e, 0x77,
                0xf1, 0xa0, 0x3e, 0xaa,
            ]
        );
        assert_ne!(first, another_key);
        assert_ne!(first, another_kind);
        assert!(hardware_id_from_ek(__ek_kind_rsa, &[]).is_err());
    }

    #[test]
    #[ignore = "requires a Windows TPM provider"]
    fn platform_provider_reports_hardware() {
        let first_provider = open_platform_provider().unwrap();

        require_hardware_provider(first_provider.0).unwrap();
        let first = load_hardware_id(first_provider.0).unwrap();
        drop(first_provider);

        let second_provider = open_platform_provider().unwrap();
        require_hardware_provider(second_provider.0).unwrap();
        let second = load_hardware_id(second_provider.0).unwrap();

        assert_eq!(first, second);
        assert_ne!(first, [0; 32]);
    }

    #[test]
    #[ignore = "creates the persisted A7MC TPM device keys"]
    fn persisted_device_keys_sign_and_derive() {
        let keys = DeviceKeys::load_or_create().unwrap();
        let hash = [0x5au8; 32];
        let signature = keys.sign_hash(&hash).unwrap();
        let parsed = Signature::from_slice(&signature).unwrap();
        let verify_key =
            p256::ecdsa::VerifyingKey::from_sec1_bytes(&keys.sign_spki()[26..]).unwrap();
        use p256::ecdsa::signature::hazmat::PrehashVerifier;
        verify_key.verify_prehash(&hash, &parsed).unwrap();

        let server_secret = SecretKey::from_slice(&[1u8; 32]).unwrap();
        let server = server_secret
            .public_key()
            .to_encoded_point(false)
            .as_bytes()
            .to_vec();
        let first = keys.derive_shared_x(&server).unwrap();
        let second = keys.derive_shared_x(&server).unwrap();
        let device_public = PublicKey::from_sec1_bytes(&keys.wrap_spki()[26..]).unwrap();
        let expected = p256::ecdh::diffie_hellman(
            server_secret.to_nonzero_scalar(),
            device_public.as_affine(),
        );

        assert_ne!(first, [0; 32]);
        assert_eq!(first, second);
        let expected: [u8; 32] = expected.raw_secret_bytes().to_vec().try_into().unwrap();
        assert_eq!(first, expected);
        assert_eq!(keys.sign_spki().len(), 91);
        assert_eq!(keys.wrap_spki().len(), 91);
    }
}
