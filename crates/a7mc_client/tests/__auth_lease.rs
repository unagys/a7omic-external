use a7mc_client::protocol::ServerPins;
use a7mc_client::protocol_body::{
    AuthPurpose, lease_v2_transcript, parse_lease_v2, signed_lease_v2_hash, verify_signed_lease_v2,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use sha2::{Digest, Sha256};

const __fixture: &str = include_str!("fixtures/a7mc_lease_v2.json");

fn fixture() -> Value {
    let fixture: Value = serde_json::from_str(__fixture).unwrap();
    assert_eq!(fixture["fixture_only"], true);
    assert_eq!(fixture["protocol"], "a7mc-desktop/3");
    assert_eq!(fixture["domain"], "A7MC-LEASE-V2");
    fixture
}

fn bytes(value: &Value) -> Vec<u8> {
    let text = value.as_str().unwrap();
    assert!(text.is_ascii() && text.len() % 2 == 0);
    (0..text.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&text[offset..offset + 2], 16).unwrap())
        .collect()
}

fn pins(fixture: &Value) -> ServerPins {
    ServerPins::from_spki(&[bytes(&fixture["signing"]["public_spki_der_hex"])]).unwrap()
}

fn check_vector(name: &str) {
    let fixture = fixture();
    let vector = fixture["vectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|vector| vector["name"] == name)
        .unwrap();
    let raw = vector["lease"]["utf8"].as_str().unwrap().as_bytes();
    let claims = parse_lease_v2(raw).unwrap();
    let expected = &vector["claims"];
    let kid = fixture["signing"]["kid"].as_str().unwrap();
    let signature: [u8; 64] = bytes(&vector["signature_raw64_hex"]).try_into().unwrap();

    assert_eq!(raw, bytes(&vector["lease"]["hex"]));
    assert_eq!(URL_SAFE_NO_PAD.encode(raw), vector["lease"]["base64url"]);
    assert_eq!(
        Sha256::digest(raw).as_slice(),
        bytes(&vector["lease"]["sha256_hex"])
    );
    assert_eq!(claims.session_id.to_string(), expected["session_id"]);
    assert_eq!(claims.device_id.to_string(), expected["device_id"]);
    assert_eq!(claims.generation.to_string(), expected["generation"]);
    assert_eq!(claims.generation, 9_007_199_254_740_993);
    assert_eq!(
        claims.auth_release_id.to_string(),
        expected["auth_release_id"]
    );
    assert_eq!(claims.auth_build_id, expected["auth_build_id"]);
    assert_eq!(
        claims.auth_binding_hash.as_slice(),
        bytes(&expected["auth_binding_hash_hex"])
    );
    assert_eq!(
        claims
            .plain_hash
            .as_ref()
            .map(|hash| hash.to_vec())
            .unwrap_or_default(),
        bytes(&expected["plain_hash_hex"])
    );
    assert_eq!(
        claims.min_client_version.to_string(),
        expected["min_client_version"]
    );
    assert_eq!(claims.issued_at_s.to_string(), expected["issued_at_s"]);
    assert_eq!(claims.not_before_s.to_string(), expected["not_before_s"]);
    assert_eq!(claims.expires_at_s.to_string(), expected["expires_at_s"]);
    assert_eq!(claims.sequence.to_string(), expected["sequence"]);
    assert_eq!(claims.sequence, u64::MAX);
    assert_eq!(claims.purpose.as_str(), name);
    assert_eq!(
        claims.client_release_id.to_string(),
        expected["client_release_id"]
    );
    assert_eq!(claims.client_build_id, expected["client_build_id"]);

    let transcript = lease_v2_transcript(&claims).unwrap();
    assert_eq!(transcript, bytes(&vector["transcript"]["hex"]));
    assert_eq!(
        Sha256::digest(&transcript).as_slice(),
        bytes(&vector["transcript"]["sha256_hex"])
    );
    verify_signed_lease_v2(&pins(&fixture), &claims, kid, &signature).unwrap();
    assert_eq!(
        signed_lease_v2_hash(raw, kid, &signature)
            .unwrap()
            .as_slice(),
        bytes(&vector["signed_lease_hash_hex"])
    );
}

#[test]
fn runtime_matches_the_backend_golden_vector() {
    check_vector("runtime");
}

#[test]
fn bootstrapper_matches_the_backend_golden_vector() {
    check_vector("bootstrapper");
}

#[test]
fn changed_purpose_cannot_reuse_the_backend_signature() {
    let fixture = fixture();
    let pins = pins(&fixture);
    let kid = fixture["signing"]["kid"].as_str().unwrap();
    for vector in fixture["vectors"].as_array().unwrap() {
        let raw = vector["lease"]["utf8"].as_str().unwrap().as_bytes();
        let signature = bytes(&vector["signature_raw64_hex"]).try_into().unwrap();
        let mut claims = parse_lease_v2(raw).unwrap();
        claims.purpose = match claims.purpose {
            AuthPurpose::Runtime => AuthPurpose::Bootstrapper,
            AuthPurpose::Bootstrapper => AuthPurpose::Runtime,
        };
        assert!(verify_signed_lease_v2(&pins, &claims, kid, &signature).is_err());

        let mut fields: Value = serde_json::from_slice(raw).unwrap();
        fields[14] = Value::from(claims.purpose.as_str());
        assert!(parse_lease_v2(&serde_json::to_vec(&fields).unwrap()).is_err());
    }
}

#[test]
fn changed_client_release_cannot_reuse_the_backend_signature() {
    let fixture = fixture();
    let pins = pins(&fixture);
    let kid = fixture["signing"]["kid"].as_str().unwrap();
    for vector in fixture["vectors"].as_array().unwrap() {
        let mut fields: Value =
            serde_json::from_str(vector["lease"]["utf8"].as_str().unwrap()).unwrap();
        fields[15] = Value::from("77777777-7777-4777-8777-777777777777");
        let raw = serde_json::to_vec(&fields).unwrap();
        let claims = parse_lease_v2(&raw).unwrap();
        let signature = bytes(&vector["signature_raw64_hex"]).try_into().unwrap();
        assert!(verify_signed_lease_v2(&pins, &claims, kid, &signature).is_err());
        assert_ne!(
            signed_lease_v2_hash(&raw, kid, &signature)
                .unwrap()
                .as_slice(),
            bytes(&vector["signed_lease_hash_hex"])
        );
    }
}
