use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn init_frame() -> Frame {
        Frame {
            operation: Operation::Init,
            direction: Direction::ClientToServer,
            timestamp_s: 1_787_418_000,
            nonce: core::array::from_fn(|index| index as u8),
            sequence: 0,
            session_id: None,
            request_hash: None,
            body: br#"[1,"a7mc-desktop","1"]"#.to_vec(),
            mac: [0u8; 32],
            kid: None,
            server_sig: None,
            client_sig: None,
        }
    }

    #[test]
    fn canonical_frame_round_trips() {
        let mut frame = init_frame();
        frame.set_mac(b"0123456789ABCDEF0123456789ABCDEF").unwrap();
        let raw = frame.serialize().unwrap();

        assert_eq!(Frame::parse(&raw).unwrap(), frame);
    }

    #[test]
    fn transcript_uses_big_endian_typed_fields() {
        let transcript = init_frame().transcript().unwrap();
        let domain_length = u32::from_be_bytes(transcript[..4].try_into().unwrap());
        let protocol_offset = 4 + __transcript_domain.len();

        assert_eq!(domain_length as usize, __transcript_domain.len());
        assert_eq!(&transcript[4..protocol_offset], __transcript_domain);
        assert_eq!(
            &transcript[protocol_offset..protocol_offset + 6],
            &[0, 0, 0, 2, 0, 1]
        );
    }

    #[test]
    fn rejects_noncanonical_and_padded_inputs() {
        let mut frame = init_frame();
        frame.set_mac(b"0123456789ABCDEF0123456789ABCDEF").unwrap();
        let raw = frame.serialize().unwrap();
        let spaced = [b" ".as_slice(), raw.as_slice()].concat();
        let mut padded: Value = serde_json::from_slice(&raw).unwrap();
        let body = padded.as_array_mut().unwrap()[8]
            .as_str()
            .unwrap()
            .to_string();
        padded.as_array_mut().unwrap()[8] = Value::from(format!("{body}="));
        let padded = serde_json::to_vec(&padded).unwrap();

        assert!(Frame::parse(&spaced).is_err());
        assert!(Frame::parse(&padded).is_err());
    }

    #[test]
    fn rejects_client_server_role_confusion() {
        let mut frame = init_frame();
        frame.kid = Some("not-allowed".to_string());

        assert!(frame.serialize().is_err());

        let mut zero_time = init_frame();
        zero_time.timestamp_s = 0;
        assert!(zero_time.serialize().is_err());
    }

    #[test]
    fn response_verification_binds_operation_sequence_and_session() {
        let request = init_frame();
        let response = Frame {
            operation: Operation::Start,
            direction: Direction::ServerToClient,
            timestamp_s: request.timestamp_s,
            nonce: [1; 32],
            sequence: 1,
            session_id: Some(Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap()),
            request_hash: Some(request.request_hash().unwrap()),
            body: br#"[1,"wrong-operation"]"#.to_vec(),
            mac: [0; 32],
            kid: Some(URL_SAFE_NO_PAD.encode([2; 32])),
            server_sig: Some([3; 64]),
            client_sig: None,
        };
        let pins = ServerPins {
            keys: HashMap::new(),
        };

        assert!(
            verify_response(
                &response,
                &request,
                b"0123456789ABCDEF0123456789ABCDEF",
                &pins
            )
            .is_err()
        );
    }

    #[test]
    fn request_hash_changes_when_the_body_changes() {
        let first = init_frame();
        let mut second = first.clone();
        second.body = br#"[1,"a7mc-desktop","2"]"#.to_vec();

        assert_ne!(
            first.request_hash().unwrap(),
            second.request_hash().unwrap()
        );
    }

    #[test]
    fn system_nonce_generation_is_not_deterministic() {
        let first = random_nonce().unwrap();
        let second = random_nonce().unwrap();

        assert_ne!(first, [0; 32]);
        assert_ne!(first, second);
    }

    #[test]
    fn request_builders_authenticate_before_serialization() {
        use p256::ecdsa::SigningKey;
        use p256::ecdsa::signature::hazmat::PrehashSigner;

        let init = Frame::init_request(
            1_787_418_000,
            br#"[1,"a7mc-desktop","1"]"#.to_vec(),
            b"0123456789ABCDEF0123456789ABCDEF",
        )
        .unwrap();
        assert!(init.serialize().is_ok());
        assert!(init.client_sig.is_none());

        let key = SigningKey::from_slice(&[1u8; 32]).unwrap();
        let session = Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap();
        let start = Frame::device_request(
            Operation::Start,
            1_787_418_001,
            1,
            session,
            br#"[1,"challenge"]"#.to_vec(),
            &[0x40; 32],
            |hash| {
                let signature: P256Signature = key
                    .sign_prehash(hash)
                    .map_err(|_| "fixture signature failed".to_string())?;
                Ok(signature
                    .normalize_s()
                    .unwrap_or(signature)
                    .to_bytes()
                    .into())
            },
        )
        .unwrap();

        assert!(start.serialize().is_ok());
        assert!(start.client_sig.is_some());
        assert_ne!(start.mac, [0; 32]);
    }
}
