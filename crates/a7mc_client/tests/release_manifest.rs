use a7mc_client::release::{
    DelegatedManifest, DeploymentPurpose, LeasePolicy, OnlineKeySet, ReleasePolicy, RootSet,
    StoredReleaseEvidence, VerifyError, update_lease_transcript, verify_bootstrapper_manifest,
    verify_manifest, verify_stored_app_release, verify_update_lease,
};
use a7mc_client::update::{UpdateError, download_request, ticket_request};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::pkcs8::EncodePublicKey;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const __NOW: u64 = 1_787_700_100;
const __DEPLOYMENT_ID: &str = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
const __RELEASE_ID: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const __SESSION_ID: &str = "11111111-1111-4111-8111-111111111111";
const __DEVICE_ID: &str = "22222222-2222-4222-8222-222222222222";
const __APP_ARTIFACT_ID: &str = "be970fac-2014-5ba4-9476-7ca4afb16c2a";
const __CORE_ARTIFACT_ID: &str = "64505dd3-047e-5485-9e86-1e73e938fb6b";
const __BOOTSTRAPPER_ARTIFACT_ID: &str = "d2e99584-0d6d-5580-879a-93179ac4cb3b";

struct Fixture {
    roots: RootSet,
    online: OnlineKeySet,
    certificate: Vec<u8>,
    certificate_root_kid: String,
    certificate_signature: [u8; 64],
    manifest: Vec<u8>,
    manifest_leaf_kid: String,
    manifest_signature: [u8; 64],
    lease: Vec<u8>,
    lease_kid: String,
    lease_signature: [u8; 64],
}

fn spki(signing: &SigningKey) -> Vec<u8> {
    signing
        .verifying_key()
        .to_public_key_der()
        .unwrap()
        .as_bytes()
        .to_vec()
}

fn kid(spki: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(spki))
}

fn sign_lease(signing: &SigningKey, raw: &[u8]) -> [u8; 64] {
    signing
        .sign(&update_lease_transcript(raw).unwrap())
        .to_bytes()
}

fn fixture() -> Fixture {
    let root_signing = SigningKey::from_bytes(&[7; 32]);
    let leaf_signing = SigningKey::from_bytes(&[8; 32]);
    let online_signing = SigningKey::from_bytes(&[9; 32]);
    let root_spki = spki(&root_signing);
    let leaf_spki = spki(&leaf_signing);
    let online_spki = spki(&online_signing);
    let root_kid = kid(&root_spki);
    let leaf_kid = kid(&leaf_spki);
    let online_kid = kid(&online_spki);
    let certificate = serde_json::to_vec(&json!([
        1,
        "a7mc-update-delegation/1",
        leaf_kid,
        URL_SAFE_NO_PAD.encode(&leaf_spki),
        "bimoraa/a7omic-external",
        ".github/workflows/a7mc_update_release.yml",
        "refs/heads/main",
        "stable",
        "update_manifest",
        "40",
        "80",
        "1787690000",
        "1787690000",
        "1795466000"
    ]))
    .unwrap();
    let certificate_signature = root_signing.sign(&certificate).to_bytes();
    let manifest = serde_json::to_vec(&json!([
        1,
        "a7mc-update-manifest/2",
        __RELEASE_ID,
        "stable",
        "windows",
        "x86_64",
        "1.2.3",
        "version-0123456789abcdef",
        "a7mc-app-0123456789abcdef0123456789abcdef01234567-9001",
        "a7mc-core-20260826.1",
        "0123456789abcdef0123456789abcdef01234567",
        "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        "a7mc-auth-20260826.1",
        "1.0.0",
        "free",
        "1787700000",
        [
            [
                __APP_ARTIFACT_ID,
                "app_exe",
                "20941312",
                "ERERERERERERERERERERERERERERERERERERERERERE",
                ""
            ],
            [
                __CORE_ARTIFACT_ID,
                "app_core",
                "399",
                "MzMzMzMzMzMzMzMzMzMzMzMzMzMzMzMzMzMzMzMzMzM",
                ""
            ]
        ]
    ]))
    .unwrap();
    let manifest_signature = leaf_signing.sign(&manifest).to_bytes();
    let manifest_sha = URL_SAFE_NO_PAD.encode(Sha256::digest(&manifest));
    let lease = serde_json::to_vec(&json!([
        1,
        "a7mc-update-lease/2",
        "33333333-3333-4333-8333-333333333333",
        __SESSION_ID,
        __DEVICE_ID,
        "7",
        __DEPLOYMENT_ID,
        "42",
        __RELEASE_ID,
        manifest_sha,
        "",
        "",
        "",
        "",
        "1787700000",
        "1787700000",
        "1787700120",
        "2"
    ]))
    .unwrap();
    let lease_signature = sign_lease(&online_signing, &lease);
    Fixture {
        roots: RootSet::from_spki(&[root_spki]).unwrap(),
        online: OnlineKeySet::from_spki(&[online_spki]).unwrap(),
        certificate,
        certificate_root_kid: root_kid,
        certificate_signature,
        manifest,
        manifest_leaf_kid: leaf_kid,
        manifest_signature,
        lease,
        lease_kid: online_kid,
        lease_signature,
    }
}

fn verify(fixture: &Fixture) -> Result<a7mc_client::release::VerifiedReleasePlan, VerifyError> {
    verify_at(fixture, __NOW)
}

fn verify_at(
    fixture: &Fixture,
    now_s: u64,
) -> Result<a7mc_client::release::VerifiedReleasePlan, VerifyError> {
    let lease_policy = LeasePolicy::new(
        Uuid::parse_str(__SESSION_ID).unwrap(),
        Uuid::parse_str(__DEVICE_ID).unwrap(),
        7,
        41,
        now_s,
    )
    .unwrap();
    let deployment = verify_update_lease(
        &fixture.lease,
        &fixture.lease_kid,
        &fixture.lease_signature,
        &fixture.online,
        &lease_policy,
    )?;
    let signed = DelegatedManifest::new(
        &fixture.manifest,
        &fixture.manifest_leaf_kid,
        &fixture.manifest_signature,
        &fixture.certificate,
        &fixture.certificate_root_kid,
        &fixture.certificate_signature,
    );
    let policy = ReleasePolicy::new("1.0.0", now_s)?;
    verify_manifest(&signed, &fixture.roots, &deployment, &policy)
}

fn stored(fixture: &Fixture) -> StoredReleaseEvidence<'_> {
    StoredReleaseEvidence::new(
        &fixture.lease,
        &fixture.lease_kid,
        &fixture.lease_signature,
        DelegatedManifest::new(
            &fixture.manifest,
            &fixture.manifest_leaf_kid,
            &fixture.manifest_signature,
            &fixture.certificate,
            &fixture.certificate_root_kid,
            &fixture.certificate_signature,
        ),
    )
}

fn bootstrap_fixture() -> Fixture {
    let mut fixture = fixture();
    let root_signing = SigningKey::from_bytes(&[7; 32]);
    let leaf_signing = SigningKey::from_bytes(&[8; 32]);
    let online_signing = SigningKey::from_bytes(&[9; 32]);
    let mut certificate: Value = serde_json::from_slice(&fixture.certificate).unwrap();
    certificate.as_array_mut().unwrap()[8] = Value::from("bootstrapper_manifest");
    fixture.certificate = serde_json::to_vec(&certificate).unwrap();
    fixture.certificate_signature = root_signing.sign(&fixture.certificate).to_bytes();
    fixture.manifest = serde_json::to_vec(&json!([
        1,
        "a7mc-bootstrapper-manifest/1",
        __RELEASE_ID,
        "stable",
        "windows",
        "x86_64",
        "1.2.3",
        "version-0123456789abcdef",
        "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-9001",
        "0123456789abcdef0123456789abcdef01234567",
        "1.0.0",
        "free",
        "1787700000",
        [
            __BOOTSTRAPPER_ARTIFACT_ID,
            "bootstrapper_exe",
            "4194304",
            "ERERERERERERERERERERERERERERERERERERERERERE",
            ""
        ]
    ]))
    .unwrap();
    fixture.manifest_signature = leaf_signing.sign(&fixture.manifest).to_bytes();
    let manifest_sha = URL_SAFE_NO_PAD.encode(Sha256::digest(&fixture.manifest));
    let mut lease: Value = serde_json::from_slice(&fixture.lease).unwrap();
    lease.as_array_mut().unwrap()[9] = Value::from(manifest_sha);
    lease.as_array_mut().unwrap()[17] = Value::from("4");
    fixture.lease = serde_json::to_vec(&lease).unwrap();
    fixture.lease_signature = sign_lease(&online_signing, &fixture.lease);
    fixture
}

fn verify_bootstrap(
    fixture: &Fixture,
) -> Result<a7mc_client::release::VerifiedBootstrapperPlan, VerifyError> {
    let lease_policy = LeasePolicy::new_for(
        DeploymentPurpose::Bootstrapper,
        Uuid::parse_str(__SESSION_ID).unwrap(),
        Uuid::parse_str(__DEVICE_ID).unwrap(),
        7,
        41,
        __NOW,
    )
    .unwrap();
    let deployment = verify_update_lease(
        &fixture.lease,
        &fixture.lease_kid,
        &fixture.lease_signature,
        &fixture.online,
        &lease_policy,
    )?;
    let signed = DelegatedManifest::new(
        &fixture.manifest,
        &fixture.manifest_leaf_kid,
        &fixture.manifest_signature,
        &fixture.certificate,
        &fixture.certificate_root_kid,
        &fixture.certificate_signature,
    );
    let policy = ReleasePolicy::new("1.0.0", __NOW)?;
    verify_bootstrapper_manifest(&signed, &fixture.roots, &deployment, &policy)
}

fn resign_manifest(fixture: &mut Fixture, manifest: Value) {
    fixture.manifest = serde_json::to_vec(&manifest).unwrap();
    let leaf_signing = SigningKey::from_bytes(&[8; 32]);
    fixture.manifest_signature = leaf_signing.sign(&fixture.manifest).to_bytes();
    let manifest_sha = URL_SAFE_NO_PAD.encode(Sha256::digest(&fixture.manifest));
    let mut lease: Value = serde_json::from_slice(&fixture.lease).unwrap();
    lease.as_array_mut().unwrap()[9] = Value::from(manifest_sha);
    fixture.lease = serde_json::to_vec(&lease).unwrap();
    let online_signing = SigningKey::from_bytes(&[9; 32]);
    fixture.lease_signature = sign_lease(&online_signing, &fixture.lease);
}

#[test]
fn signed_manifest_becomes_an_installable_release_plan() {
    let fixture = fixture();

    let plan = verify(&fixture).unwrap();

    assert_eq!(plan.deployment_sequence(), 42);
    assert_eq!(plan.deployment_id().to_string(), __DEPLOYMENT_ID);
    assert_eq!(plan.release_id().to_string(), __RELEASE_ID);
    assert_eq!(
        plan.app_build_id(),
        "a7mc-app-0123456789abcdef0123456789abcdef01234567-9001"
    );
    assert_eq!(plan.core_build_id(), "a7mc-core-20260826.1");
    assert_eq!(plan.publisher_policy().as_str(), "free");
    assert_eq!(plan.artifacts().len(), 2);
    assert_eq!(
        plan.artifacts()[0].artifact_id().to_string(),
        __APP_ARTIFACT_ID
    );
    assert_eq!(
        plan.artifacts()[1].artifact_id().to_string(),
        __CORE_ARTIFACT_ID
    );
    assert!(plan.artifacts()[0].signer_spki_sha256().is_none());
    assert_eq!(
        plan.artifacts()[0].relative_path().to_string_lossy(),
        "Fatomic.exe"
    );
    assert_eq!(
        plan.artifacts()[1].relative_path().to_string_lossy(),
        "assets\\a7mc\\releases\\a7mc-core-20260826.1\\core.bin"
    );
}

#[test]
fn publisher_v5_artifact_ids_round_trip_into_download_requests() {
    let release_id = Uuid::parse_str(__RELEASE_ID).unwrap();
    let plan = verify(&fixture()).unwrap();
    for (kind, expected, artifact) in [
        ("app_exe", __APP_ARTIFACT_ID, &plan.artifacts()[0]),
        ("app_core", __CORE_ARTIFACT_ID, &plan.artifacts()[1]),
    ] {
        assert_eq!(
            Uuid::new_v5(&release_id, kind.as_bytes()).to_string(),
            expected
        );
        assert_eq!(artifact.artifact_id().to_string(), expected);
        let request = ticket_request(
            Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
            artifact.artifact_id(),
            0,
            &[0; 32],
        )
        .unwrap();
        let parsed: Value = serde_json::from_slice(&request).unwrap();
        assert_eq!(parsed[2], expected);
        let request = download_request(&[0; 32], artifact.artifact_id(), 0).unwrap();
        let parsed: Value = serde_json::from_slice(&request).unwrap();
        assert_eq!(parsed[2], expected);
    }

    let bootstrap = verify_bootstrap(&bootstrap_fixture()).unwrap();
    assert_eq!(
        Uuid::new_v5(&release_id, b"bootstrapper_exe").to_string(),
        __BOOTSTRAPPER_ARTIFACT_ID
    );
    assert_eq!(
        bootstrap.artifact().artifact_id().to_string(),
        __BOOTSTRAPPER_ARTIFACT_ID
    );
    let bootstrap_id = bootstrap.artifact().artifact_id();
    let lease_id = Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap();
    assert!(ticket_request(lease_id, bootstrap_id, 0, &[0; 32]).is_ok());
    assert!(download_request(&[0; 32], bootstrap_id, 0).is_ok());
}

#[test]
fn arbitrary_or_v4_artifact_ids_stay_invalid() {
    let mut fixture = fixture();
    let mut manifest: Value = serde_json::from_slice(&fixture.manifest).unwrap();
    manifest[16][0][0] = Value::from(
        Uuid::new_v5(&Uuid::parse_str(__RELEASE_ID).unwrap(), b"other_kind").to_string(),
    );
    resign_manifest(&mut fixture, manifest);
    assert_eq!(
        verify(&fixture).unwrap_err(),
        VerifyError::Invalid("artifact id")
    );

    let v4 = Uuid::parse_str("cccccccc-cccc-4ccc-8ccc-cccccccccccc").unwrap();
    assert_eq!(
        ticket_request(
            Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
            v4,
            0,
            &[0; 32],
        )
        .unwrap_err(),
        UpdateError::Invalid("artifact id")
    );
    assert_eq!(
        download_request(&[0; 32], v4, 0).unwrap_err(),
        UpdateError::Invalid("artifact id")
    );
    assert_eq!(
        ticket_request(
            Uuid::parse_str(__APP_ARTIFACT_ID).unwrap(),
            Uuid::parse_str(__APP_ARTIFACT_ID).unwrap(),
            0,
            &[0; 32],
        )
        .unwrap_err(),
        UpdateError::Invalid("update lease id")
    );
}

#[test]
fn manifest_tampering_never_reaches_the_release_parser() {
    let mut fixture = fixture();
    let index = fixture
        .manifest
        .windows(b"1.2.3".len())
        .position(|window| window == b"1.2.3")
        .unwrap();
    fixture.manifest[index + 4] = b'4';

    let error = verify(&fixture).unwrap_err();

    assert_eq!(error, VerifyError::ManifestSignature);
}

#[test]
fn update_lease_accepts_only_the_typed_lp_transcript_signature() {
    let mut fixture = fixture();
    fixture.lease_signature = SigningKey::from_bytes(&[9; 32])
        .sign(&fixture.lease)
        .to_bytes();

    assert_eq!(verify(&fixture).unwrap_err(), VerifyError::LeaseSignature);

    fixture.lease_signature = sign_lease(&SigningKey::from_bytes(&[9; 32]), &fixture.lease);
    assert!(verify(&fixture).is_ok());
}

#[test]
fn update_lease_transcript_matches_the_backend_fixture() {
    let raw = serde_json::to_vec(&json!([
        1,
        "a7mc-update-lease/2",
        "11111111-1111-4111-8111-111111111111",
        "11111111-1111-4111-8111-111111111111",
        "22222222-2222-4222-8222-222222222222",
        "7",
        "77777777-7777-4777-8777-777777777777",
        "42",
        "33333333-3333-4333-8333-333333333333",
        URL_SAFE_NO_PAD.encode([0x42; 32]),
        "88888888-8888-4888-8888-888888888888",
        "41",
        "44444444-4444-4444-8444-444444444444",
        URL_SAFE_NO_PAD.encode([0x41; 32]),
        "1787418000",
        "1787418000",
        "1787418120",
        "8"
    ]))
    .unwrap();

    let transcript = update_lease_transcript(&raw).unwrap();
    let digest = Sha256::digest(&transcript)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();

    assert_eq!(transcript.len(), 320);
    assert_eq!(
        digest,
        "047be8f539999637ffd7981324f2195b7c3413758b4cd2b232b3dbc6beab47c0"
    );
}

#[test]
fn invalid_offline_root_signature_rejects_the_delegation() {
    let mut fixture = fixture();
    fixture.certificate_signature[0] ^= 1;

    let error = verify(&fixture).unwrap_err();

    assert_eq!(error, VerifyError::DelegationSignature);
}

#[test]
fn deployment_outside_the_certificate_range_is_rejected() {
    let mut fixture = fixture();
    let mut certificate: Value = serde_json::from_slice(&fixture.certificate).unwrap();
    certificate.as_array_mut().unwrap()[10] = Value::from("41");
    fixture.certificate = serde_json::to_vec(&certificate).unwrap();
    let root_signing = SigningKey::from_bytes(&[7; 32]);
    fixture.certificate_signature = root_signing.sign(&fixture.certificate).to_bytes();

    let error = verify(&fixture).unwrap_err();

    assert_eq!(error, VerifyError::DelegationScope);
}

#[test]
fn free_publisher_policy_rejects_a_signer_pin() {
    let mut fixture = fixture();
    let mut manifest: Value = serde_json::from_slice(&fixture.manifest).unwrap();
    manifest.as_array_mut().unwrap()[16].as_array_mut().unwrap()[0]
        .as_array_mut()
        .unwrap()[4] = Value::from("IiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiI");
    resign_manifest(&mut fixture, manifest);

    let error = verify(&fixture).unwrap_err();

    assert_eq!(error, VerifyError::Invalid("publisher signer"));
}

#[test]
fn expired_delegation_is_rejected_even_with_valid_signatures() {
    let mut fixture = fixture();
    let mut certificate: Value = serde_json::from_slice(&fixture.certificate).unwrap();
    certificate.as_array_mut().unwrap()[13] = Value::from("1787700050");
    fixture.certificate = serde_json::to_vec(&certificate).unwrap();
    let root_signing = SigningKey::from_bytes(&[7; 32]);
    fixture.certificate_signature = root_signing.sign(&fixture.certificate).to_bytes();

    let error = verify(&fixture).unwrap_err();

    assert_eq!(error, VerifyError::DelegationExpired);
}

#[test]
fn expiry_is_exclusive_for_lease_and_delegation() {
    let mut lease_fixture = fixture();
    let mut lease: Value = serde_json::from_slice(&lease_fixture.lease).unwrap();
    lease.as_array_mut().unwrap()[16] = Value::from(__NOW.to_string());
    lease_fixture.lease = serde_json::to_vec(&lease).unwrap();
    lease_fixture.lease_signature =
        sign_lease(&SigningKey::from_bytes(&[9; 32]), &lease_fixture.lease);

    assert_eq!(
        verify(&lease_fixture).unwrap_err(),
        VerifyError::LeaseExpired
    );

    let mut cert_fixture = fixture();
    let mut certificate: Value = serde_json::from_slice(&cert_fixture.certificate).unwrap();
    certificate.as_array_mut().unwrap()[13] = Value::from(__NOW.to_string());
    cert_fixture.certificate = serde_json::to_vec(&certificate).unwrap();
    cert_fixture.certificate_signature = SigningKey::from_bytes(&[7; 32])
        .sign(&cert_fixture.certificate)
        .to_bytes();

    assert_eq!(
        verify(&cert_fixture).unwrap_err(),
        VerifyError::DelegationExpired
    );
}

#[test]
fn app_build_and_version_label_are_cross_bound_to_source_sha() {
    for (index, value) in [
        (8, "0123456789abcdef0123456789abcdef01234567-9001"),
        (8, "a7mc-app-0123456789abcdef0123456789abcdef01234567-09001"),
        (7, "version-fedcba9876543210"),
    ] {
        let mut fixture = fixture();
        let mut manifest: Value = serde_json::from_slice(&fixture.manifest).unwrap();
        manifest.as_array_mut().unwrap()[index] = Value::from(value);
        resign_manifest(&mut fixture, manifest);

        assert!(verify(&fixture).is_err());
    }
}

#[test]
fn signed_bootstrapper_manifest_becomes_a_self_update_plan() {
    let fixture = bootstrap_fixture();

    let plan = verify_bootstrap(&fixture).unwrap();

    assert_eq!(plan.deployment_sequence(), 42);
    assert_eq!(plan.release_id().to_string(), __RELEASE_ID);
    assert_eq!(
        plan.build_id(),
        "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-9001"
    );
    assert_eq!(plan.artifact().size(), 4 * 1024 * 1024);
    assert_eq!(
        plan.artifact().artifact_id().to_string(),
        __BOOTSTRAPPER_ARTIFACT_ID
    );
    assert!(plan.artifact().signer_spki_sha256().is_none());
}

#[test]
fn app_delegation_cannot_authorize_a_bootstrapper_manifest() {
    let mut fixture = bootstrap_fixture();
    let root_signing = SigningKey::from_bytes(&[7; 32]);
    let mut certificate: Value = serde_json::from_slice(&fixture.certificate).unwrap();
    certificate.as_array_mut().unwrap()[8] = Value::from("update_manifest");
    fixture.certificate = serde_json::to_vec(&certificate).unwrap();
    fixture.certificate_signature = root_signing.sign(&fixture.certificate).to_bytes();

    assert_eq!(
        verify_bootstrap(&fixture).unwrap_err(),
        VerifyError::DelegationScope
    );
}

#[test]
fn bootstrapper_lease_and_artifact_limits_are_enforced() {
    let mut ticket_fixture = bootstrap_fixture();
    let online_signing = SigningKey::from_bytes(&[9; 32]);
    let mut lease: Value = serde_json::from_slice(&ticket_fixture.lease).unwrap();
    lease.as_array_mut().unwrap()[17] = Value::from("5");
    ticket_fixture.lease = serde_json::to_vec(&lease).unwrap();
    ticket_fixture.lease_signature = sign_lease(&online_signing, &ticket_fixture.lease);
    assert_eq!(
        verify_bootstrap(&ticket_fixture).unwrap_err(),
        VerifyError::Invalid("max tickets")
    );

    let mut size_fixture = bootstrap_fixture();
    let mut manifest: Value = serde_json::from_slice(&size_fixture.manifest).unwrap();
    manifest.as_array_mut().unwrap()[13].as_array_mut().unwrap()[2] =
        Value::from((10 * 1024 * 1024_u64 + 1).to_string());
    resign_manifest(&mut size_fixture, manifest);
    assert_eq!(
        verify_bootstrap(&size_fixture).unwrap_err(),
        VerifyError::Invalid("bootstrapper artifact")
    );

    let mut undersized = bootstrap_fixture();
    let mut manifest: Value = serde_json::from_slice(&undersized.manifest).unwrap();
    manifest.as_array_mut().unwrap()[13].as_array_mut().unwrap()[2] =
        Value::from((1024 * 1024_u64 - 1).to_string());
    resign_manifest(&mut undersized, manifest);
    assert_eq!(
        verify_bootstrap(&undersized).unwrap_err(),
        VerifyError::Invalid("bootstrapper artifact")
    );
}

#[test]
fn stored_release_evidence_is_still_bound_to_the_current_device_generation() {
    let fixture = fixture();
    let device = Uuid::parse_str(__DEVICE_ID).unwrap();

    let plan = verify_stored_app_release(
        &stored(&fixture),
        &fixture.online,
        &fixture.roots,
        "1.0.0",
        device,
        7,
    )
    .unwrap();
    assert_eq!(plan.deployment_sequence(), 42);

    assert_eq!(
        verify_stored_app_release(
            &stored(&fixture),
            &fixture.online,
            &fixture.roots,
            "1.0.0",
            Uuid::parse_str("99999999-9999-4999-8999-999999999999").unwrap(),
            7,
        )
        .unwrap_err(),
        VerifyError::Invalid("stored lease device binding")
    );
    assert_eq!(
        verify_stored_app_release(
            &stored(&fixture),
            &fixture.online,
            &fixture.roots,
            "1.0.0",
            device,
            8,
        )
        .unwrap_err(),
        VerifyError::Invalid("stored lease device binding")
    );
}
