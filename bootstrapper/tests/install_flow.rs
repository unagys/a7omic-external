use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;

use a7mc_client::release::{
    ArtifactRole, DelegatedManifest, LeasePolicy, OnlineKeySet, ReleaseArtifact, ReleasePolicy,
    RootSet, update_lease_transcript, verify_manifest, verify_update_lease,
};
use a7mc_client::client_update::{UpdatePlanWire, UpdatePurpose};
use a7omic_bootstrapper::install::{
    ArtifactSource, ExecutableVerifier, InstallError, InstallStore, SignedInstallEvidence,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::pkcs8::EncodePublicKey;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const __app_build_id: &str = "a7mc-app-0123456789abcdef0123456789abcdef01234567-9001";
const __core_build_id: &str = "a7mc-core-20260826.1";

struct MemorySource {
    files: HashMap<Uuid, Vec<u8>>,
}

impl ArtifactSource for MemorySource {
    fn write_artifact(
        &mut self,
        artifact: &ReleaseArtifact,
        output: &mut dyn Write,
    ) -> Result<(), InstallError> {
        let bytes = self
            .files
            .get(&artifact.artifact_id())
            .ok_or(InstallError::Download)?;
        output.write_all(bytes).map_err(InstallError::Io)
    }
}

struct FreePublisherVerifier;

impl ExecutableVerifier for FreePublisherVerifier {
    fn verify(&self, _path: &Path, _signer_spki_sha256: &[u8; 32]) -> Result<(), InstallError> {
        panic!("free publisher releases must not invoke Authenticode")
    }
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

fn plan() -> (
    a7mc_client::release::VerifiedReleasePlan,
    SignedInstallEvidence,
) {
    let root = SigningKey::from_bytes(&[7; 32]);
    let leaf = SigningKey::from_bytes(&[8; 32]);
    let online = SigningKey::from_bytes(&[9; 32]);
    let root_spki = spki(&root);
    let leaf_spki = spki(&leaf);
    let online_spki = spki(&online);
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
    let certificate_signature = root.sign(&certificate).to_bytes();
    let manifest = serde_json::to_vec(&json!([
        1,
        "a7mc-update-manifest/2",
        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        "stable",
        "windows",
        "x86_64",
        "1.2.3",
        "version-0123456789abcdef",
        __app_build_id,
        __core_build_id,
        "0123456789abcdef0123456789abcdef01234567",
        "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
        "a7mc-auth-20260826.1",
        "1.0.0",
        "free",
        "1787700000",
        [
            [
                "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
                "app_exe",
                "7",
                "soFmuHppPMUcbcOVqNnbMBRw26eiEmRN8Vxw3ietRwI",
                ""
            ],
            [
                "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
                "app_core",
                "8",
                "lCUVUnWflc-hMiTXko1YnUQkUFaKVZMFDbuVQEuJFH8",
                ""
            ]
        ]
    ]))
    .unwrap();
    let manifest_signature = leaf.sign(&manifest).to_bytes();
    let lease = serde_json::to_vec(&json!([
        1,
        "a7mc-update-lease/2",
        "33333333-3333-4333-8333-333333333333",
        "11111111-1111-4111-8111-111111111111",
        "22222222-2222-4222-8222-222222222222",
        "7",
        "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee",
        "42",
        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        URL_SAFE_NO_PAD.encode(Sha256::digest(&manifest)),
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
    let lease_signature = online
        .sign(&update_lease_transcript(&lease).unwrap())
        .to_bytes();
    let lease_policy = LeasePolicy::new(
        Uuid::parse_str("11111111-1111-4111-8111-111111111111").unwrap(),
        Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
        7,
        41,
        1_787_700_100,
    )
    .unwrap();
    let deployment = verify_update_lease(
        &lease,
        &online_kid,
        &lease_signature,
        &OnlineKeySet::from_spki(&[online_spki]).unwrap(),
        &lease_policy,
    )
    .unwrap();
    let signed = DelegatedManifest::new(
        &manifest,
        &leaf_kid,
        &manifest_signature,
        &certificate,
        &root_kid,
        &certificate_signature,
    );
    let plan = verify_manifest(
        &signed,
        &RootSet::from_spki(&[root_spki]).unwrap(),
        &deployment,
        &ReleasePolicy::new("1.0.0", 1_787_700_100).unwrap(),
    )
    .unwrap();
    let evidence = SignedInstallEvidence::from_wire(&UpdatePlanWire {
        purpose: UpdatePurpose::App,
        update_lease_raw: lease,
        update_lease_kid: online_kid,
        update_lease_signature: lease_signature,
        manifest_raw: manifest,
        manifest_leaf_kid: leaf_kid,
        delegation_raw: certificate,
        delegation_root_kid: root_kid,
        delegation_root_signature: certificate_signature,
        manifest_signature,
    })
    .unwrap();
    (plan, evidence)
}

fn test_root() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "a7omic-bootstrap-install-{}-{}",
        std::process::id(),
        Uuid::new_v4()
    ))
}

#[test]
fn verified_plan_becomes_a_pending_immutable_version() {
    let root = test_root();
    let program = root.join("program");
    let state = root.join("state");
    let (plan, evidence) = plan();
    let mut source = MemorySource {
        files: HashMap::from([
            (plan.artifacts()[0].artifact_id(), b"app-v42".to_vec()),
            (plan.artifacts()[1].artifact_id(), b"core-v42".to_vec()),
        ]),
    };
    let store = InstallStore::new(&program, &state).unwrap();

    let staged = store
        .stage(&plan, evidence, &mut source, &FreePublisherVerifier)
        .unwrap();
    let installed = store.commit(staged).unwrap();

    let pending = installed.pending().unwrap();
    assert_eq!(pending.deployment_id(), plan.deployment_id());
    assert_eq!(pending.deployment_sequence(), 42);
    assert_eq!(pending.release_id(), plan.release_id());
    assert_eq!(pending.app_build_id(), __app_build_id);
    assert!(installed.current().is_none());
    let version = program
        .join("versions")
        .join(format!("42-{__app_build_id}"));
    assert_eq!(fs::read(version.join("A7OMIC.exe")).unwrap(), b"app-v42");
    assert_eq!(
        fs::read(
            version
                .join("assets")
                .join("a7mc")
                .join("releases")
                .join(__core_build_id)
                .join("core.bin")
        )
        .unwrap(),
        b"core-v42"
    );
    let state_document = fs::read(state.join("state.v1.bin")).unwrap();
    assert!(state_document.starts_with(b"A7MC_STATE_V1\0"));
    assert!(
        !state_document
            .windows(root.as_os_str().len())
            .any(|window| window == root.to_string_lossy().as_bytes())
    );
    assert!(!version.join(".a7omic-release.v2.json").exists());
    assert_eq!(store.inspect().unwrap(), installed);

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn state_corruption_and_hardlinks_fail_closed() {
    let root = test_root();
    let program = root.join("program");
    let state = root.join("state");
    let (plan, evidence) = plan();
    let mut source = MemorySource {
        files: HashMap::from([
            (plan.artifacts()[0].artifact_id(), b"app-v42".to_vec()),
            (plan.artifacts()[1].artifact_id(), b"core-v42".to_vec()),
        ]),
    };
    let store = InstallStore::new(&program, &state).unwrap();
    let staged = store
        .stage(&plan, evidence, &mut source, &FreePublisherVerifier)
        .unwrap();
    store.commit(staged).unwrap();
    let state_path = state.join("state.v1.bin");
    let hardlink = root.join("state-hardlink.bin");
    fs::hard_link(&state_path, &hardlink).unwrap();

    assert_eq!(store.inspect().unwrap_err(), InstallError::ReparsePoint);
    fs::remove_file(hardlink).unwrap();

    let mut raw = fs::read(&state_path).unwrap();
    raw[20] ^= 1;
    fs::write(&state_path, raw).unwrap();
    assert_eq!(store.inspect().unwrap_err(), InstallError::State);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hash_mismatch_never_creates_a_version() {
    let root = test_root();
    let program = root.join("program");
    let state = root.join("state");
    let (plan, evidence) = plan();
    let mut source = MemorySource {
        files: HashMap::from([
            (plan.artifacts()[0].artifact_id(), b"tampered".to_vec()),
            (plan.artifacts()[1].artifact_id(), b"core-v42".to_vec()),
        ]),
    };
    let store = InstallStore::new(&program, &state).unwrap();

    let error = store
        .stage(&plan, evidence, &mut source, &FreePublisherVerifier)
        .unwrap_err();

    assert_eq!(error.to_string(), "artifact size or hash is invalid");
    assert!(!program.join("versions").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn artifact_roles_never_accept_a_server_supplied_path() {
    let (plan, _) = plan();

    assert_eq!(plan.artifacts()[0].role(), ArtifactRole::AppExe);
    assert_eq!(plan.artifacts()[1].role(), ArtifactRole::AppCore);
    assert!(
        plan.artifacts()
            .iter()
            .all(|artifact| !artifact.relative_path().is_absolute())
    );
}

#[test]
fn rewritten_local_hashes_cannot_replace_signed_evidence() {
    let root = test_root();
    let program = root.join("program");
    let state = root.join("state");
    let (plan, evidence) = plan();
    let mut source = MemorySource {
        files: HashMap::from([
            (plan.artifacts()[0].artifact_id(), b"app-v42".to_vec()),
            (plan.artifacts()[1].artifact_id(), b"core-v42".to_vec()),
        ]),
    };
    let store = InstallStore::new(&program, &state).unwrap();
    let staged = store
        .stage(&plan, evidence, &mut source, &FreePublisherVerifier)
        .unwrap();
    store.commit(staged).unwrap();
    let executable = program
        .join("versions")
        .join(format!("42-{__app_build_id}"))
        .join("A7OMIC.exe");
    fs::write(&executable, b"bad-v42").unwrap();

    let state_path = state.join("state.v1.bin");
    let mut raw = fs::read(&state_path).unwrap();
    let app_hash_offset = 114 + __app_build_id.len();
    raw[app_hash_offset..app_hash_offset + 32].copy_from_slice(&Sha256::digest(b"bad-v42"));
    let checksum_offset = raw.len() - 32;
    let checksum: [u8; 32] = Sha256::digest(&raw[..checksum_offset]).into();
    raw[checksum_offset..].copy_from_slice(&checksum);
    fs::write(&state_path, raw).unwrap();

    let rewritten = store.inspect().unwrap();
    assert_eq!(
        store
            .verify_installed(rewritten.pending().unwrap(), &plan, &FreePublisherVerifier,)
            .unwrap_err(),
        InstallError::State
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn recovery_removes_orphan_versions_and_staging_after_interruption() {
    let root = test_root();
    let program = root.join("program");
    let state = root.join("state");
    let (plan, evidence) = plan();
    let mut source = MemorySource {
        files: HashMap::from([
            (plan.artifacts()[0].artifact_id(), b"app-v42".to_vec()),
            (plan.artifacts()[1].artifact_id(), b"core-v42".to_vec()),
        ]),
    };
    let store = InstallStore::new(&program, &state).unwrap();
    let staged = store
        .stage(&plan, evidence, &mut source, &FreePublisherVerifier)
        .unwrap();
    let installed = store.commit(staged).unwrap();
    let orphan = program
        .join("versions")
        .join("99-a7mc-app-0123456789abcdef0123456789abcdef01234567-9002");
    fs::create_dir_all(&orphan).unwrap();
    fs::write(orphan.join("A7OMIC.exe"), b"orphan").unwrap();
    let abandoned = program.join(".staging").join("abandoned-stage");
    fs::create_dir(&abandoned).unwrap();
    fs::write(abandoned.join("partial.bin"), b"partial").unwrap();

    let recovered = store.recover().unwrap();
    assert_eq!(recovered.launch_pointer(), installed.pending());
    assert!(!orphan.exists());
    assert!(!abandoned.exists());
    fs::remove_dir_all(root).unwrap();
}
