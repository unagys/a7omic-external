use a7mc_client::ak1;
use a7mc_client::protocol::{Frame, Operation, ServerPins};
use a7mc_client::protocol_body::{
    AccountProfile, parse_bootstrapper_start_response, parse_refresh_response_v2, parse_runtime_start_response_v3,
    verify_signed_lease_v2,
};
use serde_json::{Value, json};
use uuid::Uuid;

const __fixture: &str = include_str!("fixtures/a7mc_profile_responses.json");

fn fixture() -> Value {

    let value: Value = serde_json::from_str(__fixture).unwrap();
    assert_eq!(value["fixture_only"], true);
    assert_eq!(value["protocol"], "a7mc-desktop/3");
    value

}

fn bytes(value: &Value) -> Vec<u8> {

    let value = value.as_str().unwrap();
    (0..value.len())
        .step_by(2)
        .map(|offset| u8::from_str_radix(&value[offset..offset + 2], 16).unwrap())
        .collect()

}

fn pins(fixture: &Value) -> ServerPins {

    ServerPins::from_spki(&[bytes(&fixture["signing"]["public_spki_der_hex"])]).unwrap()

}

fn vector<'a>(fixture: &'a Value, name: &str) -> &'a Value {

    fixture["vectors"].as_array().unwrap().iter().find(|vector| vector["name"] == name).unwrap()

}

fn frame(vector: &Value, pins: &ServerPins) -> (Frame, Vec<u8>) {

    let wire = vector["wire"].as_str().unwrap().as_bytes();
    let plaintext = ak1::decrypt(wire, vector["outer_key"].as_str().unwrap()).unwrap();
    let frame = Frame::parse(&plaintext).unwrap();
    let ikm = bytes(&vector["ikm_hex"]);

    assert_eq!(
        serde_json::from_slice::<Value>(&plaintext).unwrap(),
        vector["frame"]
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&frame.body).unwrap(),
        vector["body"]
    );
    assert_eq!(
        frame.session_id,
        Some(Uuid::parse_str(vector["session_id"].as_str().unwrap()).unwrap())
    );
    assert_eq!(
        frame.sequence.to_string(),
        vector["sequence"].as_str().unwrap()
    );
    assert_eq!(
        frame.timestamp_s.to_string(),
        vector["now_s"].as_str().unwrap()
    );
    assert_eq!(
        frame.request_hash.unwrap().as_slice(),
        bytes(&vector["request_hash_hex"])
    );
    assert_eq!(
        frame.operation,
        if vector["op"] == "start" {
            Operation::Start
        } else {
            Operation::Refresh
        }
    );
    frame.verify_mac(&ikm).unwrap();
    pins.verify(&frame).unwrap();
    (frame, ikm)

}

fn check_profile(profile: &AccountProfile) {

    assert_eq!(profile.discord_id.as_deref(), Some("123456789012345678"));
    assert_eq!(profile.discord_username.as_deref(), Some("fixture.user"));
    assert!(profile.discord_display_name.is_none());
    assert_eq!(profile.license_expires_at_s, Some(1_790_076_444));
    assert_eq!(profile.account_created_at_s, Some(1_767_323_045));

}

#[test]
fn signed_start_and_refresh_profiles_match_node_vectors() {

    let fixture = fixture();
    let pins = pins(&fixture);

    for name in ["runtime_start", "runtime_refresh", "bootstrapper_start", "bootstrapper_refresh"] {

        let (frame, _) = frame(vector(&fixture, name), &pins);
        match name {

            "runtime_start" => {

                let response = parse_runtime_start_response_v3(&frame.body).unwrap();
                verify_signed_lease_v2(&pins, &response.lease_claims, &response.lease_kid, &response.lease_sig)
                    .unwrap();
                check_profile(&response.profile);

            }
            "bootstrapper_start" => {

                let response = parse_bootstrapper_start_response(&frame.body).unwrap();
                verify_signed_lease_v2(&pins, &response.lease_claims, &response.lease_kid, &response.lease_sig)
                    .unwrap();
                check_profile(&response.profile);

            }
            _ => {

                let response = parse_refresh_response_v2(&frame.body).unwrap();
                verify_signed_lease_v2(&pins, &response.lease_claims, &response.lease_kid, &response.lease_sig)
                    .unwrap();
                check_profile(&response.profile);

            }

        }

    }

}

#[test]
fn changed_signed_profile_fails_outer_signature_after_mac_recalculation() {

    let fixture = fixture();
    let pins = pins(&fixture);
    let vector = vector(&fixture, "runtime_start");
    let (original, ikm) = frame(vector, &pins);

    for (index, value) in [(2, json!("attacker")), (5, json!(""))] {

        let mut changed = original.clone();
        let mut body: Value = serde_json::from_slice(&changed.body).unwrap();
        body[16][index] = value;
        changed.body = serde_json::to_vec(&body).unwrap();
        changed.set_mac(&ikm).unwrap();
        changed.verify_mac(&ikm).unwrap();
        assert!(pins.verify(&changed).is_err());

    }

}
