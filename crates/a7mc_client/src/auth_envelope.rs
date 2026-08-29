use crate::wire_crypto;
use crate::protocol::{Frame, ServerPins, verify_response};

pub struct SealedRequest {
    pub frame: Frame,
    pub wire: Vec<u8>,
}

pub fn seal_request(
    frame: Frame,
    outer_key: &str,
    hmac_ikm: &[u8],
) -> Result<SealedRequest, String> {
    frame.verify_mac(hmac_ikm)?;
    let plaintext = frame.serialize()?;
    let wire = wire_crypto::encrypt(&plaintext, outer_key)?;
    Ok(SealedRequest { frame, wire })
}

pub fn open_response(
    wire: &[u8],
    outer_key: &str,
    hmac_ikm: &[u8],
    request: &Frame,
    pins: &ServerPins,
) -> Result<Frame, String> {
    let plaintext = wire_crypto::decrypt(wire, outer_key)?;
    let response = Frame::parse(&plaintext)?;
    verify_response(&response, request, hmac_ikm, pins)?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use ed25519_dalek::pkcs8::EncodePublicKey;
    use ed25519_dalek::{Signer, SigningKey};
    use sha2::{Digest, Sha256};
    use uuid::Uuid;

    use crate::protocol::{Direction, Operation};

    const __KEY: &str = "0123456789ABCDEF0123456789ABCDEF";

    fn signed_response(request: &Frame, signing_key: &SigningKey, spki: &[u8]) -> Frame {
        let mut response = Frame {
            operation: Operation::Init,
            direction: Direction::ServerToClient,
            timestamp_s: 1_787_418_001,
            nonce: [9; 32],
            sequence: 0,
            session_id: Some(Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap()),
            request_hash: Some(request.request_hash().unwrap()),
            body: br#"[1,"ok"]"#.to_vec(),
            mac: [0; 32],
            kid: Some(URL_SAFE_NO_PAD.encode(Sha256::digest(spki))),
            server_sig: Some([0; 64]),
            client_sig: None,
        };
        response.set_mac(__KEY.as_bytes()).unwrap();
        response.server_sig = Some(signing_key.sign(&response.transcript().unwrap()).to_bytes());
        response
    }

    #[test]
    fn opens_only_ak1_hmac_and_pin_verified_responses() {
        let request = Frame::init_request(
            1_787_418_000,
            br#"[1,"a7mc-desktop","1"]"#.to_vec(),
            __KEY.as_bytes(),
        )
        .unwrap();
        let sealed_request = seal_request(request.clone(), __KEY, __KEY.as_bytes()).unwrap();
        assert_eq!(
            wire_crypto::decrypt(&sealed_request.wire, __KEY)
                .unwrap()
                .as_slice(),
            request.serialize().unwrap()
        );

        let signing_key = SigningKey::from_bytes(&[7; 32]);
        let spki = signing_key
            .verifying_key()
            .to_public_key_der()
            .unwrap()
            .as_bytes()
            .to_vec();
        let pins = ServerPins::from_spki(std::slice::from_ref(&spki)).unwrap();
        let response = signed_response(&request, &signing_key, &spki);
        let wire = wire_crypto::encrypt(&response.serialize().unwrap(), __KEY).unwrap();

        assert_eq!(
            open_response(&wire, __KEY, __KEY.as_bytes(), &request, &pins)
                .unwrap()
                .body
                .as_slice(),
            br#"[1,"ok"]"#
        );

        let mut tampered = response;
        tampered.body = br#"[1,"tampered"]"#.to_vec();
        let tampered_wire = wire_crypto::encrypt(&tampered.serialize().unwrap(), __KEY).unwrap();
        assert!(open_response(&tampered_wire, __KEY, __KEY.as_bytes(), &request, &pins).is_err());
        assert!(open_response(&wire, __KEY, &[0x40; 32], &request, &pins).is_err());

        let mut bad_request = request;
        bad_request.mac = [0; 32];
        assert!(seal_request(bad_request, __KEY, __KEY.as_bytes()).is_err());
    }
}
