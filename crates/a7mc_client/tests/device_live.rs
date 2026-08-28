use a7mc_client::device::{DeviceIdentity, DeviceKeys};
use p256::PublicKey;
use p256::ecdsa::signature::hazmat::PrehashVerifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::pkcs8::DecodePublicKey;

#[test]
#[ignore = "requires a provisioned Windows TPM"]
fn live_tpm_identity_signs_and_derives_through_the_public_api() {
    let device = DeviceKeys::load_or_create().expect("TPM identity");
    assert_ne!(device.hardware_id(), &[0; 32]);

    let digest = [0x5a; 32];
    let signature = Signature::from_slice(&device.sign_hash(&digest).expect("TPM signature"))
        .expect("P1363 signature");
    let verifying = VerifyingKey::from_public_key_der(device.sign_spki()).expect("signing SPKI");
    verifying
        .verify_prehash(&digest, &signature)
        .expect("TPM signature verification");

    let wrap = PublicKey::from_public_key_der(device.wrap_spki()).expect("wrap SPKI");
    let shared = device
        .derive_shared_x(wrap.to_encoded_point(false).as_bytes())
        .expect("TPM ECDH");
    assert_ne!(shared, [0; 32]);
}
