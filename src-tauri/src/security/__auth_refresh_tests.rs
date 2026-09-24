use super::*;
use crate::protocol::Direction;
use crate::protocol_body::{lease_transcript, lease_v2_transcript, parse_lease, parse_lease_v2};
use a7mc_client::ak1;
use ed25519_dalek::pkcs8::EncodePublicKey;
use ed25519_dalek::{Signer, SigningKey};
use p256::ecdsa::signature::hazmat::PrehashSigner;
use serde_json::json;

const __SECRET: [u8; 32] = [7; 32];

fn lease_bytes(sequence: u64, v2: bool) -> Vec<u8> {
    let issued = 1_000 + (sequence - 1) * 30;
    let mut fields = json!([
        if v2 { 2 } else { 1 },
        "ext.luaegis.net",
        "22222222-2222-4222-8222-222222222222",
        "33333333-3333-4333-8333-333333333333",
        "1",
        "44444444-4444-4444-8444-444444444444",
        "a7mc-refresh-test",
        URL_SAFE_NO_PAD.encode([1; 32]),
        URL_SAFE_NO_PAD.encode([2; 32]),
        "1.0.0",
        issued.to_string(),
        issued.to_string(),
        (issued + 90).to_string(),
        sequence.to_string()
    ]);
    if v2 {
        fields.as_array_mut().unwrap().extend([
            json!("runtime"),
            json!("55555555-5555-4555-8555-555555555555"),
            json!("a7mc-client-test"),
        ]);
    }
    serde_json::to_vec(&fields).unwrap()
}

fn install_session(flow: &AuthFlow, v2: bool) -> u64 {
    let key = SigningKey::from_bytes(&[11; 32]);
    let spki = key.verifying_key().to_public_key_der().unwrap();
    let lease = if v2 {
        SessionLease::V2(parse_lease_v2(&lease_bytes(1, true)).unwrap())
    } else {
        SessionLease::Legacy(parse_lease(&lease_bytes(1, false)).unwrap())
    };
    let verified = match &lease {
        SessionLease::Legacy(lease) => verified_lease(lease, 1_000),
        SessionLease::V2(lease) => verified_lease_v2(lease, 1_000),
    };
    let release = ClientRelease {
        script_id: Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap(),
        client_version: "1.0.0".to_string(),
        auth_release_id: verified.release_id,
        auth_build_id: verified.build_id.clone(),
        auth_binding_hash: [1; 32],
        client_release_id: Uuid::parse_str("55555555-5555-4555-8555-555555555555").unwrap(),
        client_build_id: "a7mc-client-test".to_string(),
        ciphertext: Arc::new(Vec::new()),
        pins: Arc::new(ServerPins::from_spki(&[spki.as_bytes().to_vec()]).unwrap()),
        auth_body_version: if v2 {
            AuthBodyVersion::V3
        } else {
            AuthBodyVersion::V1
        },
    };
    let wasm = wat::parse_str(include_str!("../../a7mc-core/core.wat")).unwrap();
    let core = CoreRuntime::load(&wasm, &[7; 32]).unwrap();
    let epoch = flow.auth.begin_auth();
    let epoch = flow
        .auth
        .activate_initial(verified, epoch, monotonic_ms())
        .unwrap();
    *flow.session.lock() = Some(ActiveSession {
        release,
        session_secret: Zeroizing::new(__SECRET),
        lease,
        prior_lease_hash: [8; 32],
        core,
    });
    epoch
}

fn fixture(v2: bool) -> (AuthFlow, u64) {
    let flow = AuthFlow::new(AuthControl::default());
    flow.clock.accept_signed_time(1_000).unwrap();
    let epoch = install_session(&flow, v2);
    (flow, epoch)
}

fn sign(hash: &[u8; 32]) -> Result<[u8; 64], String> {
    let key = p256::ecdsa::SigningKey::from_slice(&[13; 32]).unwrap();
    let signature: p256::ecdsa::Signature = key.sign_prehash(hash).unwrap();
    Ok(signature
        .normalize_s()
        .unwrap_or(signature)
        .to_bytes()
        .into())
}

fn request(wire: &[u8]) -> Frame {
    let raw = ak1::decrypt(wire, &URL_SAFE_NO_PAD.encode(__SECRET)).unwrap();
    let request = Frame::parse(&raw).unwrap();
    request.verify_mac(&__SECRET).unwrap();
    request
}

fn signed_reply(request: &Frame, status: u16, body: Vec<u8>) -> WireResponse {
    let key = SigningKey::from_bytes(&[11; 32]);
    let spki = key.verifying_key().to_public_key_der().unwrap();
    let mut response = Frame {
        operation: Operation::Refresh,
        direction: Direction::ServerToClient,
        timestamp_s: 1_000 + (request.sequence - 1) * 30,
        nonce: [9; 32],
        sequence: request.sequence,
        session_id: request.session_id,
        request_hash: Some(request.request_hash().unwrap()),
        body,
        mac: [0; 32],
        kid: Some(URL_SAFE_NO_PAD.encode(Sha256::digest(spki.as_bytes()))),
        server_sig: Some([0; 64]),
        client_sig: None,
    };
    response.set_mac(&__SECRET).unwrap();
    response.server_sig = Some(key.sign(&response.transcript().unwrap()).to_bytes());
    WireResponse {
        status,
        wire: ak1::encrypt(
            &response.serialize().unwrap(),
            &URL_SAFE_NO_PAD.encode(__SECRET),
        )
        .unwrap(),
    }
}

fn refresh_reply(wire: &[u8], v2: bool) -> WireResponse {
    let request = request(wire);
    let raw = lease_bytes(request.sequence, v2);
    let transcript = if v2 {
        lease_v2_transcript(&parse_lease_v2(&raw).unwrap()).unwrap()
    } else {
        lease_transcript(&parse_lease(&raw).unwrap()).unwrap()
    };
    let key = SigningKey::from_bytes(&[11; 32]);
    let spki = key.verifying_key().to_public_key_der().unwrap();
    let mut body = json!([
        if v2 { 2 } else { 1 },
        "ok",
        "1",
        URL_SAFE_NO_PAD.encode(&raw),
        URL_SAFE_NO_PAD.encode(Sha256::digest(spki.as_bytes())),
        URL_SAFE_NO_PAD.encode(key.sign(&transcript).to_bytes()),
        (1_000 + (request.sequence - 1) * 30).to_string(),
        "30"
    ]);
    if v2 {
        body.as_array_mut().unwrap().push(json!([1, "", "", "", "", "2000", ""]));
    }
    signed_reply(&request, 200, serde_json::to_vec(&body).unwrap())
}

fn error_reply(wire: &[u8], status: u16, code: &str, retryable: bool) -> WireResponse {
    signed_reply(
        &request(wire),
        status,
        serde_json::to_vec(&json!([1, code, retryable, "0", "1030"])).unwrap(),
    )
}

#[test]
fn dropped_committed_response_replays_exact_wire_and_advances_once() {
    for v2 in [false, true] {
        let (flow, epoch) = fixture(v2);
        let mut pending = None;
        let mut first_wire = Vec::new();
        let mut receipt = None;
        let result = flow.refresh_with(0, epoch, &mut pending, sign, |_, wire| {
            first_wire = wire.to_vec();
            receipt = Some(refresh_reply(wire, v2));
            Err("committed response was dropped".to_string())
        });
        assert!(matches!(result, Err(FlowError::Retry(_))));
        let anchor = pending.as_ref().unwrap().deadline_anchor_ms;
        let first_hash = request(&first_wire).request_hash().unwrap();
        let next_epoch = flow
            .refresh_with(
                0,
                epoch,
                &mut pending,
                |_| panic!("retry must not sign again"),
                |_, wire| {
                    assert_eq!(wire, first_wire);
                    assert_eq!(request(wire).request_hash().unwrap(), first_hash);
                    Ok(receipt.take().unwrap())
                },
            )
            .unwrap();
        assert!(pending.is_none());
        assert_ne!(next_epoch, epoch);
        assert!(flow.auth.is_active());
        assert_eq!(flow.session.lock().as_ref().unwrap().lease.sequence(), 2);
        if v2 {
            assert_eq!(
                flow.auth.profile_for_epoch(next_epoch).unwrap().unwrap().license_expires_at_s,
                Some(2_000)
            );
        }
        assert!(monotonic_ms() >= anchor);

        flow.refresh_with(0, next_epoch, &mut pending, sign, |_, wire| {
            assert_ne!(wire, first_wire);
            assert_eq!(request(wire).sequence, 3);
            Ok(refresh_reply(wire, v2))
        })
        .unwrap();
        assert!(pending.is_none());
        assert_eq!(flow.session.lock().as_ref().unwrap().lease.sequence(), 3);
    }
}

#[test]
fn repeated_transport_failures_keep_the_original_deadline_anchor() {
    let (flow, epoch) = fixture(true);
    let mut pending = None;
    assert!(
        flow.refresh_with(0, epoch, &mut pending, sign, |_, _| Err(
            "response dropped".to_string()
        ))
        .is_err()
    );
    let anchor = pending.as_ref().unwrap().deadline_anchor_ms;
    assert!(
        flow.refresh_with(
            0,
            epoch,
            &mut pending,
            |_| panic!("retry must not sign again"),
            |_, _| Err("still offline".to_string())
        )
        .is_err()
    );
    assert_eq!(pending.as_ref().unwrap().deadline_anchor_ms, anchor);

    assert_eq!(flow.session.lock().as_ref().unwrap().lease.sequence(), 1);
}

#[test]
fn signed_unavailable_response_keeps_the_same_pending_request() {
    let (flow, epoch) = fixture(false);
    let mut pending = None;
    let result = flow.refresh_with(0, epoch, &mut pending, sign, |_, wire| {
        Ok(error_reply(wire, 503, "AUTH_UNAVAILABLE", true))
    });
    assert!(matches!(result, Err(FlowError::Retry(ref code)) if code == "AUTH_UNAVAILABLE"));
    assert!(flow.refresh_failed(0, epoch, result.unwrap_err()));
    let first_wire = pending.as_ref().unwrap().sealed.wire.clone();
    flow.refresh_with(
        0,
        epoch,
        &mut pending,
        |_| panic!("retry must not sign again"),
        |_, wire| {
            assert_eq!(wire, first_wire);
            Ok(refresh_reply(wire, false))
        },
    )
    .unwrap();
    assert!(!flow.auth.snapshot().retryable);
}

#[test]
fn signed_terminal_denials_discard_pending_and_invalidate_permits() {
    for (status, code) in [
        (403, "ENTITLEMENT_BANNED"),
        (403, "DEVICE_REVOKED"),
        (403, "RELEASE_REVOKED"),
        (401, "SESSION_EXPIRED"),
    ] {
        let (flow, epoch) = fixture(true);
        let mut pending = None;
        let permit = flow.auth.permit().unwrap();
        let result = flow.refresh_with(0, epoch, &mut pending, sign, |_, wire| {
            Ok(error_reply(wire, status, code, false))
        });
        assert!(matches!(result, Err(FlowError::Terminal(ref actual)) if actual == code));
        assert!(pending.is_none());
        // exercise the state transition without touching remembered user credentials.
        assert!(flow.auth.refresh_failed(epoch, code, false));
        assert!(!permit.is_valid());
        assert_eq!(flow.auth.snapshot().status, AuthStatus::Denied);
    }
}

#[test]
fn sign_out_during_transport_clears_pending_and_cannot_reactivate() {
    for dropped in [false, true] {
        let (flow, epoch) = fixture(true);
        let mut pending = None;
        let result = flow.refresh_with(0, epoch, &mut pending, sign, |_, wire| {
            let response = refresh_reply(wire, true);
            flow.next_generation();
            flow.auth.sign_out();
            flow.clear_session();
            if dropped {
                Err("response dropped".to_string())
            } else {
                Ok(response)
            }
        });
        assert!(result.is_err());
        assert!(pending.is_none());
        assert!(!flow.refresh_failed(0, epoch, result.unwrap_err()));
        assert_eq!(flow.auth.snapshot().status, AuthStatus::SignedOut);
        assert!(flow.session.lock().is_none());
    }
}

#[test]
fn old_worker_results_cannot_modify_a_new_generation() {
    let (flow, epoch) = fixture(true);
    let mut pending = None;
    let mut new_epoch = 0;
    let result = flow.refresh_with(0, epoch, &mut pending, sign, |_, wire| {
        let response = refresh_reply(wire, true);
        flow.next_generation();
        new_epoch = install_session(&flow, true);
        Ok(response)
    });
    assert!(result.is_err());
    assert!(pending.is_none());
    for error in [
        result.unwrap_err(),
        FlowError::Retry("AUTH_UNAVAILABLE".to_string()),
        FlowError::Terminal("RELEASE_REVOKED".to_string()),
        FlowError::Config,
    ] {
        assert!(!flow.refresh_failed(0, epoch, error));
        assert_eq!(flow.auth.permit().unwrap().epoch(), new_epoch);
        assert_eq!(flow.session.lock().as_ref().unwrap().lease.sequence(), 1);
    }
}

#[test]
fn stale_epoch_discards_pending_before_transport() {
    let (flow, epoch) = fixture(false);
    let mut pending = None;
    assert!(
        flow.refresh_with(0, epoch, &mut pending, sign, |_, _| Err(
            "response dropped".to_string()
        ))
        .is_err()
    );
    let new_epoch = install_session(&flow, false);
    let result = flow.refresh_with(
        0,
        epoch,
        &mut pending,
        |_| panic!("stale worker must not sign"),
        |_, _| panic!("stale worker must not send"),
    );
    assert!(result.is_err());
    assert!(pending.is_none());
    assert!(!flow.refresh_failed(0, epoch, result.unwrap_err()));
    assert_eq!(flow.auth.permit().unwrap().epoch(), new_epoch);
    assert!(flow.session.lock().is_some());
}

#[test]
fn tampered_signed_response_is_terminal_and_discards_pending() {
    let (flow, epoch) = fixture(false);
    let mut pending = None;
    let result = flow.refresh_with(0, epoch, &mut pending, sign, |_, wire| {
        let response = refresh_reply(wire, false);
        let outer_key = URL_SAFE_NO_PAD.encode(__SECRET);
        let mut frame = Frame::parse(&ak1::decrypt(&response.wire, &outer_key).unwrap()).unwrap();
        frame.server_sig = Some([1; 64]);
        Ok(WireResponse {
            status: 200,
            wire: ak1::encrypt(&frame.serialize().unwrap(), &outer_key).unwrap(),
        })
    });
    assert!(matches!(result, Err(FlowError::Terminal(_))));
    assert!(pending.is_none());
    assert_eq!(flow.session.lock().as_ref().unwrap().lease.sequence(), 1);
}

#[test]
fn denial_during_transport_preserves_the_denial_and_clears_the_core() {
    let (flow, epoch) = fixture(true);
    let mut pending = None;
    let result = flow.refresh_with(0, epoch, &mut pending, sign, |_, wire| {
        let response = refresh_reply(wire, true);
        flow.auth.deny("RELEASE_REVOKED");
        Ok(response)
    });
    assert!(result.is_err());
    assert!(pending.is_none());
    assert!(!flow.refresh_failed(0, epoch, result.unwrap_err()));
    assert_eq!(flow.auth.snapshot().status, AuthStatus::Denied);
    assert_eq!(
        flow.auth.snapshot().failure_code.as_deref(),
        Some("RELEASE_REVOKED")
    );
    assert!(flow.session.lock().is_none());
}
