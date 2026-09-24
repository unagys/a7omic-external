use std::collections::HashMap;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::pkcs8::DecodePublicKey;
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::{Uuid, Variant, Version as UuidVersion};

const __MANIFEST_DOMAIN: &str = "a7mc-update-manifest/2";
const __BOOTSTRAPPER_MANIFEST_DOMAIN: &str = "a7mc-bootstrapper-manifest/1";
const __DELEGATION_DOMAIN: &str = "a7mc-update-delegation/1";
const __LEASE_DOMAIN: &str = "a7mc-update-lease/2";
const __LEASE_TRANSCRIPT_DOMAIN: &[u8] = b"A7MC-UPDATE-LEASE-V2";
const __REPO: &str = "bimoraa/a7omic-external";
const __WORKFLOW: &str = ".github/workflows/a7mc_update_release.yml";
const __REF_NAME: &str = "refs/heads/main";
const __CHANNEL: &str = "stable";
const __PURPOSE: &str = "update_manifest";
const __BOOTSTRAPPER_PURPOSE: &str = "bootstrapper_manifest";
const __MAX_MANIFEST_BYTES: usize = 64 * 1024;
const __MAX_DELEGATION_BYTES: usize = 16 * 1024;
const __MAX_LEASE_BYTES: usize = 16 * 1024;
const __MAX_APP_BYTES: u64 = 512 * 1024 * 1024;
const __MAX_CORE_BYTES: u64 = 16 * 1024 * 1024;
const __MAX_BOOTSTRAPPER_BYTES: u64 = 10 * 1024 * 1024;
const __MIN_BOOTSTRAPPER_BYTES: u64 = 1024 * 1024;
const __MAX_BUILD_ID_BYTES: usize = 128;
const __MAX_LABEL_BYTES: usize = 96;
const __MAX_FUTURE_SKEW_S: u64 = 300;
const __MAX_DELEGATION_LIFETIME_S: u64 = 90 * 24 * 60 * 60;
const __MAX_UPDATE_LEASE_LIFETIME_S: u64 = 120;
const __MAX_TICKETS: u64 = 8;
const __MAX_BOOTSTRAPPER_TICKETS: u64 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeploymentPurpose {
    App,
    Bootstrapper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactRole {
    AppExe,
    AppCore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublisherPolicy {
    Free,
    TrustedPublisher,
}

impl PublisherPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::TrustedPublisher => "trusted_publisher",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseArtifact {
    artifact_id: Uuid,
    role: ArtifactRole,
    size: u64,
    sha256: [u8; 32],
    signer_spki_sha256: Option<[u8; 32]>,
    relative_path: PathBuf,
}

impl ReleaseArtifact {
    pub fn artifact_id(&self) -> Uuid {
        self.artifact_id
    }

    pub fn role(&self) -> ArtifactRole {
        self.role
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    pub fn signer_spki_sha256(&self) -> Option<&[u8; 32]> {
        self.signer_spki_sha256.as_ref()
    }

    pub fn relative_path(&self) -> &Path {
        &self.relative_path
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeploymentFallback {
    deployment_id: Uuid,
    deployment_sequence: u64,
    release_id: Uuid,
    manifest_sha256: [u8; 32],
}

impl DeploymentFallback {
    pub fn deployment_id(&self) -> Uuid {
        self.deployment_id
    }

    pub fn deployment_sequence(&self) -> u64 {
        self.deployment_sequence
    }

    pub fn release_id(&self) -> Uuid {
        self.release_id
    }

    pub fn manifest_sha256(&self) -> &[u8; 32] {
        &self.manifest_sha256
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedDeployment {
    lease_id: Uuid,
    session_id: Uuid,
    device_id: Uuid,
    generation: u64,
    deployment_id: Uuid,
    deployment_sequence: u64,
    release_id: Uuid,
    manifest_sha256: [u8; 32],
    fallback: Option<DeploymentFallback>,
    expires_at_s: u64,
    max_tickets: u64,
    purpose: DeploymentPurpose,
}

impl VerifiedDeployment {
    pub fn lease_id(&self) -> Uuid {
        self.lease_id
    }

    pub fn session_id(&self) -> Uuid {
        self.session_id
    }

    pub fn device_id(&self) -> Uuid {
        self.device_id
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn deployment_id(&self) -> Uuid {
        self.deployment_id
    }

    pub fn deployment_sequence(&self) -> u64 {
        self.deployment_sequence
    }

    pub fn release_id(&self) -> Uuid {
        self.release_id
    }

    pub fn manifest_sha256(&self) -> &[u8; 32] {
        &self.manifest_sha256
    }

    pub fn fallback(&self) -> Option<&DeploymentFallback> {
        self.fallback.as_ref()
    }

    pub fn expires_at_s(&self) -> u64 {
        self.expires_at_s
    }

    pub fn max_tickets(&self) -> u64 {
        self.max_tickets
    }

    pub fn purpose(&self) -> DeploymentPurpose {
        self.purpose
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedReleasePlan {
    deployment: VerifiedDeployment,
    app_version: Version,
    version_label: String,
    app_build_id: String,
    core_build_id: String,
    source_commit: String,
    runtime_auth_release_id: Uuid,
    runtime_auth_build_id: String,
    minimum_bootstrap_version: Version,
    publisher_policy: PublisherPolicy,
    created_at_s: u64,
    artifacts: [ReleaseArtifact; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootstrapperArtifact {
    artifact_id: Uuid,
    size: u64,
    sha256: [u8; 32],
    signer_spki_sha256: Option<[u8; 32]>,
}

impl BootstrapperArtifact {
    pub fn artifact_id(&self) -> Uuid {
        self.artifact_id
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    pub fn signer_spki_sha256(&self) -> Option<&[u8; 32]> {
        self.signer_spki_sha256.as_ref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedBootstrapperPlan {
    deployment: VerifiedDeployment,
    version: Version,
    version_label: String,
    build_id: String,
    source_commit: String,
    minimum_current_version: Version,
    publisher_policy: PublisherPolicy,
    created_at_s: u64,
    artifact: BootstrapperArtifact,
}

impl VerifiedBootstrapperPlan {
    pub fn update_lease_id(&self) -> Uuid {
        self.deployment.lease_id()
    }

    pub fn max_tickets(&self) -> u64 {
        self.deployment.max_tickets()
    }

    pub fn deployment_id(&self) -> Uuid {
        self.deployment.deployment_id()
    }

    pub fn deployment_sequence(&self) -> u64 {
        self.deployment.deployment_sequence()
    }

    pub fn release_id(&self) -> Uuid {
        self.deployment.release_id()
    }

    pub fn manifest_sha256(&self) -> &[u8; 32] {
        self.deployment.manifest_sha256()
    }

    pub fn version(&self) -> &Version {
        &self.version
    }

    pub fn version_label(&self) -> &str {
        &self.version_label
    }

    pub fn build_id(&self) -> &str {
        &self.build_id
    }

    pub fn source_commit(&self) -> &str {
        &self.source_commit
    }

    pub fn minimum_current_version(&self) -> &Version {
        &self.minimum_current_version
    }

    pub fn publisher_policy(&self) -> PublisherPolicy {
        self.publisher_policy
    }

    pub fn created_at_s(&self) -> u64 {
        self.created_at_s
    }

    pub fn artifact(&self) -> &BootstrapperArtifact {
        &self.artifact
    }
}

impl VerifiedReleasePlan {
    pub fn update_lease_id(&self) -> Uuid {
        self.deployment.lease_id()
    }

    pub fn max_tickets(&self) -> u64 {
        self.deployment.max_tickets()
    }

    pub fn deployment_id(&self) -> Uuid {
        self.deployment.deployment_id()
    }

    pub fn deployment_sequence(&self) -> u64 {
        self.deployment.deployment_sequence()
    }

    pub fn release_id(&self) -> Uuid {
        self.deployment.release_id()
    }

    pub fn manifest_sha256(&self) -> &[u8; 32] {
        self.deployment.manifest_sha256()
    }

    pub fn fallback(&self) -> Option<&DeploymentFallback> {
        self.deployment.fallback()
    }

    pub fn app_version(&self) -> &Version {
        &self.app_version
    }

    pub fn version_label(&self) -> &str {
        &self.version_label
    }

    pub fn app_build_id(&self) -> &str {
        &self.app_build_id
    }

    pub fn core_build_id(&self) -> &str {
        &self.core_build_id
    }

    pub fn source_commit(&self) -> &str {
        &self.source_commit
    }

    pub fn runtime_auth_release_id(&self) -> Uuid {
        self.runtime_auth_release_id
    }

    pub fn runtime_auth_build_id(&self) -> &str {
        &self.runtime_auth_build_id
    }

    pub fn minimum_bootstrap_version(&self) -> &Version {
        &self.minimum_bootstrap_version
    }

    pub fn publisher_policy(&self) -> PublisherPolicy {
        self.publisher_policy
    }

    pub fn created_at_s(&self) -> u64 {
        self.created_at_s
    }

    pub fn artifacts(&self) -> &[ReleaseArtifact; 2] {
        &self.artifacts
    }
}

#[derive(Clone, Debug)]
pub struct LeasePolicy {
    session_id: Uuid,
    device_id: Uuid,
    generation: u64,
    highest_seen_deployment_sequence: u64,
    now_s: u64,
    purpose: DeploymentPurpose,
}

impl LeasePolicy {
    pub fn new(
        session_id: Uuid,
        device_id: Uuid,
        generation: u64,
        highest_seen_deployment_sequence: u64,
        now_s: u64,
    ) -> Result<Self, VerifyError> {
        Self::new_for(
            DeploymentPurpose::App,
            session_id,
            device_id,
            generation,
            highest_seen_deployment_sequence,
            now_s,
        )
    }

    pub fn new_for(
        purpose: DeploymentPurpose,
        session_id: Uuid,
        device_id: Uuid,
        generation: u64,
        highest_seen_deployment_sequence: u64,
        now_s: u64,
    ) -> Result<Self, VerifyError> {
        validate_uuid(session_id, "session id")?;
        validate_uuid(device_id, "device id")?;
        if generation == 0 || now_s == 0 {
            return Err(VerifyError::Invalid("lease policy"));
        }
        Ok(Self {
            session_id,
            device_id,
            generation,
            highest_seen_deployment_sequence,
            now_s,
            purpose,
        })
    }
}

#[derive(Clone, Debug)]
pub struct ReleasePolicy {
    bootstrap_version: Version,
    now_s: u64,
}

impl ReleasePolicy {
    pub fn new(bootstrap_version: &str, now_s: u64) -> Result<Self, VerifyError> {
        let raw_version = bootstrap_version;
        let bootstrap_version =
            Version::parse(raw_version).map_err(|_| VerifyError::Invalid("bootstrap version"))?;
        if bootstrap_version.to_string() != raw_version || now_s == 0 {
            return Err(VerifyError::Invalid("release policy"));
        }
        Ok(Self {
            bootstrap_version,
            now_s,
        })
    }
}

#[derive(Clone)]
pub struct RootSet {
    roots: HashMap<String, VerifyingKey>,
}

impl RootSet {
    pub fn from_spki(spkis: &[Vec<u8>]) -> Result<Self, VerifyError> {
        Ok(Self {
            roots: parse_keys(spkis, 2, "offline root")?,
        })
    }

    pub fn from_compiled() -> Result<Self, VerifyError> {
        let current_root = compiled_b64(
            option_env!("A7MC_UPDATE_ROOT_CURRENT_SPKI_B64"),
            "current offline root",
        )?;
        let current_kid = option_env!("A7MC_UPDATE_ROOT_CURRENT_KID")
            .filter(|value| !value.is_empty())
            .ok_or(VerifyError::TrustNotConfigured)?;
        require_compiled_kid(&current_root, current_kid, "current offline root kid")?;
        let mut roots = vec![current_root];
        if let Some(next) = compiled_optional_b64(
            option_env!("A7MC_UPDATE_ROOT_NEXT_SPKI_B64"),
            "next offline root",
        )? {
            let next_kid = option_env!("A7MC_UPDATE_ROOT_NEXT_KID")
                .filter(|value| !value.is_empty())
                .ok_or(VerifyError::TrustNotConfigured)?;
            require_compiled_kid(&next, next_kid, "next offline root kid")?;
            roots.push(next);
        } else if option_env!("A7MC_UPDATE_ROOT_NEXT_KID").is_some() {
            return Err(VerifyError::TrustNotConfigured);
        }
        Self::from_spki(&roots)
    }

    fn verify_root(&self, kid: &str, raw: &[u8], signature: &[u8; 64]) -> Result<(), VerifyError> {
        let key = self.roots.get(kid).ok_or(VerifyError::UnknownRoot)?;
        verify_signature(key, raw, signature).map_err(|_| VerifyError::DelegationSignature)
    }
}

#[derive(Clone)]
pub struct OnlineKeySet {
    keys: HashMap<String, VerifyingKey>,
}

impl OnlineKeySet {
    pub fn from_spki(spkis: &[Vec<u8>]) -> Result<Self, VerifyError> {
        Ok(Self {
            keys: parse_keys(spkis, 4, "online key")?,
        })
    }

    fn verify(&self, kid: &str, raw: &[u8], signature: &[u8; 64]) -> Result<(), VerifyError> {
        let key = self.keys.get(kid).ok_or(VerifyError::UnknownOnlineKey)?;
        verify_signature(key, raw, signature).map_err(|_| VerifyError::LeaseSignature)
    }
}

pub struct DelegatedManifest<'a> {
    manifest_raw: &'a [u8],
    manifest_leaf_kid: &'a str,
    manifest_signature: &'a [u8; 64],
    certificate_raw: &'a [u8],
    certificate_root_kid: &'a str,
    certificate_root_signature: &'a [u8; 64],
}

pub struct StoredReleaseEvidence<'a> {
    lease_raw: &'a [u8],
    lease_kid: &'a str,
    lease_signature: &'a [u8; 64],
    manifest: DelegatedManifest<'a>,
}

impl<'a> StoredReleaseEvidence<'a> {
    pub fn new(
        lease_raw: &'a [u8],
        lease_kid: &'a str,
        lease_signature: &'a [u8; 64],
        manifest: DelegatedManifest<'a>,
    ) -> Self {
        Self {
            lease_raw,
            lease_kid,
            lease_signature,
            manifest,
        }
    }
}

impl<'a> DelegatedManifest<'a> {
    pub fn new(
        manifest_raw: &'a [u8],
        manifest_leaf_kid: &'a str,
        manifest_signature: &'a [u8; 64],
        certificate_raw: &'a [u8],
        certificate_root_kid: &'a str,
        certificate_root_signature: &'a [u8; 64],
    ) -> Self {
        Self {
            manifest_raw,
            manifest_leaf_kid,
            manifest_signature,
            certificate_raw,
            certificate_root_kid,
            certificate_root_signature,
        }
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum VerifyError {
    #[error("signed update document is too large")]
    TooLarge,
    #[error("update trust material is not configured")]
    TrustNotConfigured,
    #[error("offline update root is unknown")]
    UnknownRoot,
    #[error("online update key is unknown")]
    UnknownOnlineKey,
    #[error("delegation signature is invalid")]
    DelegationSignature,
    #[error("delegation is outside its validity window")]
    DelegationExpired,
    #[error("delegation does not authorize this release")]
    DelegationScope,
    #[error("update lease signature is invalid")]
    LeaseSignature,
    #[error("update lease is outside its validity window")]
    LeaseExpired,
    #[error("update manifest signature is invalid")]
    ManifestSignature,
    #[error("signed update document is not canonical")]
    NotCanonical,
    #[error("signed update document {0} is invalid")]
    Invalid(&'static str),
    #[error("deployment sequence rolled back")]
    Rollback,
    #[error("bootstrapper update is required")]
    BootstrapOutdated,
}

pub fn verify_update_lease(
    raw: &[u8],
    kid: &str,
    signature: &[u8; 64],
    online: &OnlineKeySet,
    policy: &LeasePolicy,
) -> Result<VerifiedDeployment, VerifyError> {
    size(raw, __MAX_LEASE_BYTES)?;
    let transcript = update_lease_transcript(raw)?;
    online.verify(kid, &transcript, signature)?;
    let value = canonical_json(raw)?;
    let fields = array(&value, 18, "update lease shape")?;
    if fields[0].as_u64() != Some(1) || string(&fields[1], "update lease domain")? != __LEASE_DOMAIN
    {
        return Err(VerifyError::Invalid("update lease identity"));
    }
    let lease_id = uuid(&fields[2], "lease id")?;
    let session_id = uuid(&fields[3], "session id")?;
    let device_id = uuid(&fields[4], "device id")?;
    let generation = positive_decimal(&fields[5], "lease generation")?;
    if session_id != policy.session_id
        || device_id != policy.device_id
        || generation != policy.generation
    {
        return Err(VerifyError::Invalid("lease binding"));
    }
    let deployment_id = uuid(&fields[6], "deployment id")?;
    let deployment_sequence = positive_decimal(&fields[7], "deployment sequence")?;
    if deployment_sequence <= policy.highest_seen_deployment_sequence {
        return Err(VerifyError::Rollback);
    }
    let release_id = uuid(&fields[8], "release id")?;
    let manifest_sha256 = digest(&fields[9], "manifest hash")?;
    let fallback = parse_fallback(&fields[10..14], deployment_id, deployment_sequence)?;
    let issued_at_s = positive_decimal(&fields[14], "lease issued time")?;
    let not_before_s = positive_decimal(&fields[15], "lease not before")?;
    let expires_at_s = positive_decimal(&fields[16], "lease expiry")?;
    if not_before_s < issued_at_s
        || expires_at_s <= not_before_s
        || expires_at_s.saturating_sub(issued_at_s) > __MAX_UPDATE_LEASE_LIFETIME_S
        || policy.now_s < not_before_s
        || policy.now_s >= expires_at_s
    {
        return Err(VerifyError::LeaseExpired);
    }
    let max_tickets = positive_decimal(&fields[17], "max tickets")?;
    let ticket_limit = match policy.purpose {
        DeploymentPurpose::App => __MAX_TICKETS,
        DeploymentPurpose::Bootstrapper => __MAX_BOOTSTRAPPER_TICKETS,
    };
    if max_tickets > ticket_limit {
        return Err(VerifyError::Invalid("max tickets"));
    }
    Ok(VerifiedDeployment {
        lease_id,
        session_id,
        device_id,
        generation,
        deployment_id,
        deployment_sequence,
        release_id,
        manifest_sha256,
        fallback,
        expires_at_s,
        max_tickets,
        purpose: policy.purpose,
    })
}

pub fn verify_stored_app_release(
    evidence: &StoredReleaseEvidence<'_>,
    online: &OnlineKeySet,
    roots: &RootSet,
    bootstrap_version: &str,
    expected_device_id: Uuid,
    expected_generation: u64,
) -> Result<VerifiedReleasePlan, VerifyError> {
    let (session_id, device_id, generation, deployment_sequence, not_before_s) =
        stored_lease_policy(evidence.lease_raw)?;
    if device_id != expected_device_id || generation != expected_generation {
        return Err(VerifyError::Invalid("stored lease device binding"));
    }
    let policy = LeasePolicy::new(
        session_id,
        device_id,
        generation,
        deployment_sequence.saturating_sub(1),
        not_before_s,
    )?;
    let deployment = verify_update_lease(
        evidence.lease_raw,
        evidence.lease_kid,
        evidence.lease_signature,
        online,
        &policy,
    )?;
    let release_policy = ReleasePolicy::new(bootstrap_version, not_before_s)?;
    verify_manifest(&evidence.manifest, roots, &deployment, &release_policy)
}

pub fn verify_stored_bootstrapper_release(
    evidence: &StoredReleaseEvidence<'_>,
    online: &OnlineKeySet,
    roots: &RootSet,
    bootstrap_version: &str,
    expected_device_id: Uuid,
    expected_generation: u64,
) -> Result<VerifiedBootstrapperPlan, VerifyError> {
    let (session_id, device_id, generation, deployment_sequence, not_before_s) =
        stored_lease_policy(evidence.lease_raw)?;
    if device_id != expected_device_id || generation != expected_generation {
        return Err(VerifyError::Invalid("stored lease device binding"));
    }
    let policy = LeasePolicy::new_for(
        DeploymentPurpose::Bootstrapper,
        session_id,
        device_id,
        generation,
        deployment_sequence.saturating_sub(1),
        not_before_s,
    )?;
    let deployment = verify_update_lease(
        evidence.lease_raw,
        evidence.lease_kid,
        evidence.lease_signature,
        online,
        &policy,
    )?;
    let release_policy = ReleasePolicy::new(bootstrap_version, not_before_s)?;
    verify_bootstrapper_manifest(&evidence.manifest, roots, &deployment, &release_policy)
}

fn stored_lease_policy(raw: &[u8]) -> Result<(Uuid, Uuid, u64, u64, u64), VerifyError> {
    size(raw, __MAX_LEASE_BYTES)?;
    let value = canonical_json(raw)?;
    let fields = array(&value, 18, "update lease shape")?;
    if fields[0].as_u64() != Some(1) || string(&fields[1], "update lease domain")? != __LEASE_DOMAIN
    {
        return Err(VerifyError::Invalid("update lease identity"));
    }
    Ok((
        uuid(&fields[3], "session id")?,
        uuid(&fields[4], "device id")?,
        positive_decimal(&fields[5], "lease generation")?,
        positive_decimal(&fields[7], "deployment sequence")?,
        positive_decimal(&fields[15], "lease not before")?,
    ))
}

pub fn update_lease_transcript(raw: &[u8]) -> Result<Vec<u8>, VerifyError> {
    size(raw, __MAX_LEASE_BYTES)?;
    let value = canonical_json(raw)?;
    let fields = array(&value, 18, "update lease shape")?;
    if fields[0].as_u64() != Some(1) || string(&fields[1], "update lease domain")? != __LEASE_DOMAIN
    {
        return Err(VerifyError::Invalid("update lease identity"));
    }
    let lease_id = uuid(&fields[2], "lease id")?;
    let session_id = uuid(&fields[3], "session id")?;
    let device_id = uuid(&fields[4], "device id")?;
    let generation = positive_decimal(&fields[5], "lease generation")?;
    let deployment_id = uuid(&fields[6], "deployment id")?;
    let deployment_sequence = positive_decimal(&fields[7], "deployment sequence")?;
    let release_id = uuid(&fields[8], "release id")?;
    let manifest_sha256 = digest(&fields[9], "manifest hash")?;
    let fallback = parse_fallback(&fields[10..14], deployment_id, deployment_sequence)?;
    let issued_at_s = positive_decimal(&fields[14], "lease issued time")?;
    let not_before_s = positive_decimal(&fields[15], "lease not before")?;
    let expires_at_s = positive_decimal(&fields[16], "lease expiry")?;
    let max_tickets = positive_decimal(&fields[17], "max tickets")?;

    let mut transcript = Vec::with_capacity(384);
    push_lp(&mut transcript, __LEASE_TRANSCRIPT_DOMAIN)?;
    push_lp(&mut transcript, lease_id.as_bytes())?;
    push_lp(&mut transcript, session_id.as_bytes())?;
    push_lp(&mut transcript, device_id.as_bytes())?;
    push_lp(&mut transcript, &generation.to_be_bytes())?;
    push_lp(&mut transcript, deployment_id.as_bytes())?;
    push_lp(&mut transcript, &deployment_sequence.to_be_bytes())?;
    push_lp(&mut transcript, release_id.as_bytes())?;
    push_lp(&mut transcript, &manifest_sha256)?;
    match fallback {
        Some(fallback) => {
            push_lp(&mut transcript, fallback.deployment_id.as_bytes())?;
            push_lp(&mut transcript, &fallback.deployment_sequence.to_be_bytes())?;
            push_lp(&mut transcript, fallback.release_id.as_bytes())?;
            push_lp(&mut transcript, &fallback.manifest_sha256)?;
        }
        None => {
            for _ in 0..4 {
                push_lp(&mut transcript, &[])?;
            }
        }
    }
    push_lp(&mut transcript, &issued_at_s.to_be_bytes())?;
    push_lp(&mut transcript, &not_before_s.to_be_bytes())?;
    push_lp(&mut transcript, &expires_at_s.to_be_bytes())?;
    push_lp(&mut transcript, &max_tickets.to_be_bytes())?;
    Ok(transcript)
}

pub fn verify_manifest(
    signed: &DelegatedManifest<'_>,
    roots: &RootSet,
    deployment: &VerifiedDeployment,
    policy: &ReleasePolicy,
) -> Result<VerifiedReleasePlan, VerifyError> {
    if deployment.purpose != DeploymentPurpose::App {
        return Err(VerifyError::Invalid("deployment purpose"));
    }
    size(signed.certificate_raw, __MAX_DELEGATION_BYTES)?;
    roots.verify_root(
        signed.certificate_root_kid,
        signed.certificate_raw,
        signed.certificate_root_signature,
    )?;
    let delegation = parse_delegation(signed.certificate_raw, deployment, policy, __PURPOSE)?;
    if signed.manifest_leaf_kid != delegation.leaf_kid {
        return Err(VerifyError::DelegationScope);
    }

    size(signed.manifest_raw, __MAX_MANIFEST_BYTES)?;
    verify_signature(
        &delegation.leaf_key,
        signed.manifest_raw,
        signed.manifest_signature,
    )
    .map_err(|_| VerifyError::ManifestSignature)?;
    let raw_sha256: [u8; 32] = Sha256::digest(signed.manifest_raw).into();
    if raw_sha256 != deployment.manifest_sha256 {
        return Err(VerifyError::Invalid("manifest binding"));
    }

    let value = canonical_json(signed.manifest_raw)?;
    let fields = array(&value, 17, "manifest shape")?;
    if fields[0].as_u64() != Some(1)
        || string(&fields[1], "manifest domain")? != __MANIFEST_DOMAIN
        || string(&fields[3], "channel")? != __CHANNEL
        || string(&fields[4], "platform")? != "windows"
        || string(&fields[5], "architecture")? != "x86_64"
    {
        return Err(VerifyError::Invalid("manifest identity"));
    }

    let release_id = uuid(&fields[2], "release id")?;
    if release_id != deployment.release_id {
        return Err(VerifyError::Invalid("release binding"));
    }
    let app_version = version(&fields[6], "app version")?;
    let version_label = label(&fields[7])?;
    let app_build_id = build_id(&fields[8], "app build id")?;
    let core_build_id = build_id(&fields[9], "core build id")?;
    let source_commit = source_commit(&fields[10])?;
    validate_app_build_id(&app_build_id, &source_commit)?;
    if version_label != format!("version-{}", &source_commit[..16]) {
        return Err(VerifyError::Invalid("version label"));
    }
    let runtime_auth_release_id = uuid(&fields[11], "runtime auth release id")?;
    let runtime_auth_build_id = build_id(&fields[12], "runtime auth build id")?;
    let minimum_bootstrap_version = version(&fields[13], "minimum bootstrap version")?;
    if minimum_bootstrap_version > policy.bootstrap_version {
        return Err(VerifyError::BootstrapOutdated);
    }
    let publisher_policy = publisher_policy(&fields[14])?;
    let created_at_s = positive_decimal(&fields[15], "creation time")?;
    if created_at_s > policy.now_s.saturating_add(__MAX_FUTURE_SKEW_S)
        || created_at_s < delegation.not_before_s
        || created_at_s >= delegation.expires_at_s
    {
        return Err(VerifyError::Invalid("creation time"));
    }
    let artifacts = parse_artifacts(&fields[16], release_id, &core_build_id, publisher_policy)?;

    Ok(VerifiedReleasePlan {
        deployment: deployment.clone(),
        app_version,
        version_label,
        app_build_id,
        core_build_id,
        source_commit,
        runtime_auth_release_id,
        runtime_auth_build_id,
        minimum_bootstrap_version,
        publisher_policy,
        created_at_s,
        artifacts,
    })
}

pub fn verify_bootstrapper_manifest(
    signed: &DelegatedManifest<'_>,
    roots: &RootSet,
    deployment: &VerifiedDeployment,
    policy: &ReleasePolicy,
) -> Result<VerifiedBootstrapperPlan, VerifyError> {
    if deployment.purpose != DeploymentPurpose::Bootstrapper {
        return Err(VerifyError::Invalid("deployment purpose"));
    }
    size(signed.certificate_raw, __MAX_DELEGATION_BYTES)?;
    roots.verify_root(
        signed.certificate_root_kid,
        signed.certificate_raw,
        signed.certificate_root_signature,
    )?;
    let delegation = parse_delegation(
        signed.certificate_raw,
        deployment,
        policy,
        __BOOTSTRAPPER_PURPOSE,
    )?;
    if signed.manifest_leaf_kid != delegation.leaf_kid {
        return Err(VerifyError::DelegationScope);
    }

    size(signed.manifest_raw, __MAX_MANIFEST_BYTES)?;
    verify_signature(
        &delegation.leaf_key,
        signed.manifest_raw,
        signed.manifest_signature,
    )
    .map_err(|_| VerifyError::ManifestSignature)?;
    let raw_sha256: [u8; 32] = Sha256::digest(signed.manifest_raw).into();
    if raw_sha256 != deployment.manifest_sha256 {
        return Err(VerifyError::Invalid("manifest binding"));
    }

    let value = canonical_json(signed.manifest_raw)?;
    let fields = array(&value, 14, "bootstrapper manifest shape")?;
    if fields[0].as_u64() != Some(1)
        || string(&fields[1], "bootstrapper manifest domain")? != __BOOTSTRAPPER_MANIFEST_DOMAIN
        || string(&fields[3], "channel")? != __CHANNEL
        || string(&fields[4], "platform")? != "windows"
        || string(&fields[5], "architecture")? != "x86_64"
    {
        return Err(VerifyError::Invalid("bootstrapper manifest identity"));
    }

    let release_id = uuid(&fields[2], "bootstrapper release id")?;
    if release_id != deployment.release_id {
        return Err(VerifyError::Invalid("release binding"));
    }
    let bootstrapper_version = version(&fields[6], "bootstrapper version")?;
    let version_label = label(&fields[7])?;
    let build_id = build_id(&fields[8], "bootstrapper build id")?;
    let source_commit = source_commit(&fields[9])?;
    validate_bootstrapper_build_id(&build_id, &source_commit)?;
    if version_label != format!("version-{}", &source_commit[..16]) {
        return Err(VerifyError::Invalid("version label"));
    }
    let minimum_current_version = version(&fields[10], "minimum current bootstrapper version")?;
    if minimum_current_version > policy.bootstrap_version {
        return Err(VerifyError::BootstrapOutdated);
    }
    let publisher_policy = publisher_policy(&fields[11])?;
    let created_at_s = positive_decimal(&fields[12], "creation time")?;
    if created_at_s > policy.now_s.saturating_add(__MAX_FUTURE_SKEW_S)
        || created_at_s < delegation.not_before_s
        || created_at_s >= delegation.expires_at_s
    {
        return Err(VerifyError::Invalid("creation time"));
    }
    let artifact = parse_bootstrapper_artifact(&fields[13], release_id, publisher_policy)?;

    Ok(VerifiedBootstrapperPlan {
        deployment: deployment.clone(),
        version: bootstrapper_version,
        version_label,
        build_id,
        source_commit,
        minimum_current_version,
        publisher_policy,
        created_at_s,
        artifact,
    })
}

struct Delegation {
    leaf_kid: String,
    leaf_key: VerifyingKey,
    not_before_s: u64,
    expires_at_s: u64,
}

fn parse_delegation(
    raw: &[u8],
    deployment: &VerifiedDeployment,
    policy: &ReleasePolicy,
    expected_purpose: &'static str,
) -> Result<Delegation, VerifyError> {
    let value = canonical_json(raw)?;
    let fields = array(&value, 14, "delegation shape")?;
    if fields[0].as_u64() != Some(1)
        || string(&fields[1], "delegation domain")? != __DELEGATION_DOMAIN
    {
        return Err(VerifyError::Invalid("delegation identity"));
    }
    let leaf_kid = canonical_digest_text(&fields[2], "leaf kid")?.0;
    let leaf_spki = canonical_b64(&fields[3], "leaf SPKI")?;
    let calculated_kid = URL_SAFE_NO_PAD.encode(Sha256::digest(&leaf_spki));
    if calculated_kid != leaf_kid {
        return Err(VerifyError::Invalid("leaf kid"));
    }
    let leaf_key = VerifyingKey::from_public_key_der(&leaf_spki)
        .map_err(|_| VerifyError::Invalid("leaf SPKI"))?;
    if string(&fields[4], "repository")? != __REPO
        || string(&fields[5], "workflow")? != __WORKFLOW
        || string(&fields[6], "ref")? != __REF_NAME
        || string(&fields[7], "delegation channel")? != __CHANNEL
        || string(&fields[8], "delegation purpose")? != expected_purpose
    {
        return Err(VerifyError::DelegationScope);
    }
    let minimum_sequence = positive_decimal(&fields[9], "minimum deployment sequence")?;
    let maximum_sequence = positive_decimal(&fields[10], "maximum deployment sequence")?;
    if minimum_sequence > maximum_sequence
        || deployment.deployment_sequence < minimum_sequence
        || deployment.deployment_sequence > maximum_sequence
    {
        return Err(VerifyError::DelegationScope);
    }
    let issued_at_s = positive_decimal(&fields[11], "delegation issued time")?;
    let not_before_s = positive_decimal(&fields[12], "delegation not before")?;
    let expires_at_s = positive_decimal(&fields[13], "delegation expiry")?;
    if not_before_s < issued_at_s
        || expires_at_s <= not_before_s
        || expires_at_s.saturating_sub(issued_at_s) > __MAX_DELEGATION_LIFETIME_S
        || policy.now_s < not_before_s
        || policy.now_s >= expires_at_s
    {
        return Err(VerifyError::DelegationExpired);
    }
    Ok(Delegation {
        leaf_kid,
        leaf_key,
        not_before_s,
        expires_at_s,
    })
}

fn parse_bootstrapper_artifact(
    value: &Value,
    release_id: Uuid,
    publisher_policy: PublisherPolicy,
) -> Result<BootstrapperArtifact, VerifyError> {
    let fields = array(value, 5, "bootstrapper artifact")?;
    let artifact_id = artifact_uuid(&fields[0], release_id, "bootstrapper_exe")?;
    if string(&fields[1], "artifact role")? != "bootstrapper_exe" {
        return Err(VerifyError::Invalid("artifact role"));
    }
    let size = positive_decimal(&fields[2], "artifact size")?;
    if !(__MIN_BOOTSTRAPPER_BYTES..=__MAX_BOOTSTRAPPER_BYTES).contains(&size) {
        return Err(VerifyError::Invalid("bootstrapper artifact"));
    }
    let sha256 = digest(&fields[3], "artifact hash")?;
    let signer = string(&fields[4], "artifact signer")?;
    let signer_spki_sha256 = match publisher_policy {
        PublisherPolicy::Free if signer.is_empty() => None,
        PublisherPolicy::TrustedPublisher if !signer.is_empty() => {
            Some(decode_digest(signer, "artifact signer")?)
        }
        _ => return Err(VerifyError::Invalid("publisher signer")),
    };
    Ok(BootstrapperArtifact {
        artifact_id,
        size,
        sha256,
        signer_spki_sha256,
    })
}

fn parse_artifacts(
    value: &Value,
    release_id: Uuid,
    core_build_id: &str,
    publisher_policy: PublisherPolicy,
) -> Result<[ReleaseArtifact; 2], VerifyError> {
    let fields = array(value, 2, "artifact set")?;
    let app = parse_artifact(
        &fields[0],
        ArtifactRole::AppExe,
        release_id,
        core_build_id,
        publisher_policy,
    )?;
    let core = parse_artifact(
        &fields[1],
        ArtifactRole::AppCore,
        release_id,
        core_build_id,
        publisher_policy,
    )?;
    if app.artifact_id == core.artifact_id {
        return Err(VerifyError::Invalid("duplicate artifact id"));
    }
    app.size
        .checked_add(core.size)
        .ok_or(VerifyError::Invalid("artifact size"))?;
    Ok([app, core])
}

fn parse_artifact(
    value: &Value,
    expected_role: ArtifactRole,
    release_id: Uuid,
    core_build_id: &str,
    publisher_policy: PublisherPolicy,
) -> Result<ReleaseArtifact, VerifyError> {
    let fields = array(value, 5, "artifact")?;
    let expected_kind = match expected_role {
        ArtifactRole::AppExe => "app_exe",
        ArtifactRole::AppCore => "app_core",
    };
    let artifact_id = artifact_uuid(&fields[0], release_id, expected_kind)?;
    let role = match string(&fields[1], "artifact role")? {
        "app_exe" => ArtifactRole::AppExe,
        "app_core" => ArtifactRole::AppCore,
        _ => return Err(VerifyError::Invalid("artifact role")),
    };
    if role != expected_role {
        return Err(VerifyError::Invalid("artifact order"));
    }
    let size = positive_decimal(&fields[2], "artifact size")?;
    let sha256 = digest(&fields[3], "artifact hash")?;
    let signer = string(&fields[4], "artifact signer")?;
    let (signer_spki_sha256, relative_path) = match role {
        ArtifactRole::AppExe => {
            if size > __MAX_APP_BYTES {
                return Err(VerifyError::Invalid("app artifact"));
            }
            let signer = match publisher_policy {
                PublisherPolicy::Free if signer.is_empty() => None,
                PublisherPolicy::TrustedPublisher if !signer.is_empty() => {
                    Some(decode_digest(signer, "artifact signer")?)
                }
                _ => return Err(VerifyError::Invalid("publisher signer")),
            };
            (signer, PathBuf::from("Fatomic.exe"))
        }
        ArtifactRole::AppCore => {
            if size > __MAX_CORE_BYTES || !signer.is_empty() {
                return Err(VerifyError::Invalid("core artifact"));
            }
            let mut path = PathBuf::from("assets");
            path.push("a7mc");
            path.push("releases");
            path.push(core_build_id);
            path.push("core.bin");
            (None, path)
        }
    };
    Ok(ReleaseArtifact {
        artifact_id,
        role,
        size,
        sha256,
        signer_spki_sha256,
        relative_path,
    })
}

fn parse_fallback(
    values: &[Value],
    deployment_id: Uuid,
    deployment_sequence: u64,
) -> Result<Option<DeploymentFallback>, VerifyError> {
    let fields = values
        .iter()
        .map(|value| string(value, "fallback"))
        .collect::<Result<Vec<_>, _>>()?;
    if fields.iter().all(|value| value.is_empty()) {
        return Ok(None);
    }
    if fields.iter().any(|value| value.is_empty()) {
        return Err(VerifyError::Invalid("fallback"));
    }
    let fallback_deployment_id = uuid_text(fields[0], "fallback deployment id")?;
    let fallback_sequence = decimal_text(fields[1], "fallback deployment sequence", false)?;
    let fallback_release_id = uuid_text(fields[2], "fallback release id")?;
    let fallback_hash = decode_digest(fields[3], "fallback manifest hash")?;
    if fallback_deployment_id == deployment_id || fallback_sequence >= deployment_sequence {
        return Err(VerifyError::Invalid("fallback binding"));
    }
    Ok(Some(DeploymentFallback {
        deployment_id: fallback_deployment_id,
        deployment_sequence: fallback_sequence,
        release_id: fallback_release_id,
        manifest_sha256: fallback_hash,
    }))
}

fn parse_keys(
    spkis: &[Vec<u8>],
    maximum: usize,
    field: &'static str,
) -> Result<HashMap<String, VerifyingKey>, VerifyError> {
    if spkis.is_empty() || spkis.len() > maximum {
        return Err(VerifyError::Invalid(field));
    }
    let mut keys = HashMap::with_capacity(spkis.len());
    for spki in spkis {
        let key =
            VerifyingKey::from_public_key_der(spki).map_err(|_| VerifyError::Invalid(field))?;
        let kid = URL_SAFE_NO_PAD.encode(Sha256::digest(spki));
        if keys.insert(kid, key).is_some() {
            return Err(VerifyError::Invalid(field));
        }
    }
    Ok(keys)
}

fn verify_signature(key: &VerifyingKey, raw: &[u8], signature: &[u8; 64]) -> Result<(), ()> {
    let signature = Signature::from_slice(signature).map_err(|_| ())?;
    key.verify_strict(raw, &signature).map_err(|_| ())
}

fn size(raw: &[u8], maximum: usize) -> Result<(), VerifyError> {
    if raw.is_empty() || raw.len() > maximum {
        return Err(VerifyError::TooLarge);
    }
    Ok(())
}

fn canonical_json(raw: &[u8]) -> Result<Value, VerifyError> {
    let value: Value = serde_json::from_slice(raw).map_err(|_| VerifyError::Invalid("JSON"))?;
    if serde_json::to_vec(&value).map_err(|_| VerifyError::Invalid("JSON"))? != raw {
        return Err(VerifyError::NotCanonical);
    }
    Ok(value)
}

fn array<'a>(
    value: &'a Value,
    length: usize,
    field: &'static str,
) -> Result<&'a [Value], VerifyError> {
    value
        .as_array()
        .filter(|fields| fields.len() == length)
        .map(Vec::as_slice)
        .ok_or(VerifyError::Invalid(field))
}

fn string<'a>(value: &'a Value, field: &'static str) -> Result<&'a str, VerifyError> {
    let value = value.as_str().ok_or(VerifyError::Invalid(field))?;
    if !value.is_ascii() {
        return Err(VerifyError::Invalid(field));
    }
    Ok(value)
}

fn positive_decimal(value: &Value, field: &'static str) -> Result<u64, VerifyError> {
    decimal_text(string(value, field)?, field, false)
}

fn decimal_text(value: &str, field: &'static str, allow_zero: bool) -> Result<u64, VerifyError> {
    if value.is_empty()
        || (!allow_zero && value == "0")
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(VerifyError::Invalid(field));
    }
    value.parse().map_err(|_| VerifyError::Invalid(field))
}

fn artifact_uuid(value: &Value, release_id: Uuid, kind: &str) -> Result<Uuid, VerifyError> {
    let text = string(value, "artifact id")?;
    let parsed = Uuid::parse_str(text).map_err(|_| VerifyError::Invalid("artifact id"))?;
    if parsed.to_string() != text
        || parsed.get_variant() != Variant::RFC4122
        || parsed.get_version() != Some(UuidVersion::Sha1)
        || parsed != Uuid::new_v5(&release_id, kind.as_bytes())
    {
        return Err(VerifyError::Invalid("artifact id"));
    }
    Ok(parsed)
}

fn uuid(value: &Value, field: &'static str) -> Result<Uuid, VerifyError> {
    uuid_text(string(value, field)?, field)
}

fn uuid_text(value: &str, field: &'static str) -> Result<Uuid, VerifyError> {
    let parsed = Uuid::parse_str(value).map_err(|_| VerifyError::Invalid(field))?;
    validate_uuid(parsed, field)?;
    if parsed.to_string() != value {
        return Err(VerifyError::Invalid(field));
    }
    Ok(parsed)
}

fn validate_uuid(value: Uuid, field: &'static str) -> Result<(), VerifyError> {
    if value.get_variant() != Variant::RFC4122 || value.get_version() != Some(UuidVersion::Random) {
        return Err(VerifyError::Invalid(field));
    }
    Ok(())
}

fn version(value: &Value, field: &'static str) -> Result<Version, VerifyError> {
    let value = string(value, field)?;
    let parsed = Version::parse(value).map_err(|_| VerifyError::Invalid(field))?;
    if parsed.to_string() != value {
        return Err(VerifyError::Invalid(field));
    }
    Ok(parsed)
}

fn build_id(value: &Value, field: &'static str) -> Result<String, VerifyError> {
    let value = string(value, field)?;
    if value.is_empty()
        || value.len() > __MAX_BUILD_ID_BYTES
        || value.ends_with(['.', ' '])
        || matches!(value, "." | "..")
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(VerifyError::Invalid(field));
    }
    Ok(value.to_string())
}

fn validate_app_build_id(value: &str, source_commit: &str) -> Result<(), VerifyError> {
    let run_id = value
        .strip_prefix("a7mc-app-")
        .and_then(|value| value.strip_prefix(source_commit))
        .and_then(|suffix| suffix.strip_prefix('-'))
        .ok_or(VerifyError::Invalid("app build id"))?;
    decimal_text(run_id, "app build id", false)?;
    Ok(())
}

fn validate_bootstrapper_build_id(value: &str, source_commit: &str) -> Result<(), VerifyError> {
    let run_id = value
        .strip_prefix("a7mc-bootstrapper-")
        .and_then(|value| value.strip_prefix(source_commit))
        .and_then(|suffix| suffix.strip_prefix('-'))
        .ok_or(VerifyError::Invalid("bootstrapper build id"))?;
    decimal_text(run_id, "bootstrapper build id", false)?;
    Ok(())
}

fn label(value: &Value) -> Result<String, VerifyError> {
    let value = string(value, "version label")?;
    if value.is_empty()
        || value.len() > __MAX_LABEL_BYTES
        || !value.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
    {
        return Err(VerifyError::Invalid("version label"));
    }
    Ok(value.to_string())
}

fn source_commit(value: &Value) -> Result<String, VerifyError> {
    let value = string(value, "source commit")?;
    if value.len() != 40
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(VerifyError::Invalid("source commit"));
    }
    Ok(value.to_string())
}

fn publisher_policy(value: &Value) -> Result<PublisherPolicy, VerifyError> {
    match string(value, "publisher policy")? {
        "free" => Ok(PublisherPolicy::Free),
        "trusted_publisher" => Ok(PublisherPolicy::TrustedPublisher),
        _ => Err(VerifyError::Invalid("publisher policy")),
    }
}

fn digest(value: &Value, field: &'static str) -> Result<[u8; 32], VerifyError> {
    canonical_digest_text(value, field).map(|(_, digest)| digest)
}

fn canonical_digest_text(
    value: &Value,
    field: &'static str,
) -> Result<(String, [u8; 32]), VerifyError> {
    let text = string(value, field)?;
    Ok((text.to_string(), decode_digest(text, field)?))
}

fn decode_digest(value: &str, field: &'static str) -> Result<[u8; 32], VerifyError> {
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| VerifyError::Invalid(field))?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(VerifyError::Invalid(field));
    }
    decoded.try_into().map_err(|_| VerifyError::Invalid(field))
}

fn canonical_b64(value: &Value, field: &'static str) -> Result<Vec<u8>, VerifyError> {
    let text = string(value, field)?;
    let decoded = URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| VerifyError::Invalid(field))?;
    if decoded.is_empty() || URL_SAFE_NO_PAD.encode(&decoded) != text {
        return Err(VerifyError::Invalid(field));
    }
    Ok(decoded)
}

fn compiled_b64(value: Option<&'static str>, field: &'static str) -> Result<Vec<u8>, VerifyError> {
    let value = value
        .filter(|value| !value.is_empty())
        .ok_or(VerifyError::TrustNotConfigured)?;
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| VerifyError::Invalid(field))?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(VerifyError::Invalid(field));
    }
    Ok(decoded)
}

fn compiled_optional_b64(
    value: Option<&'static str>,
    field: &'static str,
) -> Result<Option<Vec<u8>>, VerifyError> {
    match value {
        Some(value) if !value.is_empty() => compiled_b64(Some(value), field).map(Some),
        _ => Ok(None),
    }
}

fn require_compiled_kid(
    spki: &[u8],
    configured: &str,
    field: &'static str,
) -> Result<(), VerifyError> {
    let decoded = URL_SAFE_NO_PAD
        .decode(configured)
        .map_err(|_| VerifyError::Invalid(field))?;
    if decoded.len() != 32
        || URL_SAFE_NO_PAD.encode(&decoded) != configured
        || URL_SAFE_NO_PAD.encode(Sha256::digest(spki)) != configured
    {
        return Err(VerifyError::Invalid(field));
    }
    Ok(())
}

fn push_lp(output: &mut Vec<u8>, value: &[u8]) -> Result<(), VerifyError> {
    let length =
        u32::try_from(value.len()).map_err(|_| VerifyError::Invalid("transcript field"))?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}
