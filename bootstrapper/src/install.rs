use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use a7mc_client::release::{
    ArtifactRole, DelegatedManifest, DeploymentFallback, ReleaseArtifact, StoredReleaseEvidence,
    VerifiedBootstrapperPlan, VerifiedReleasePlan,
};
use a7mc_client::client_update::UpdatePlanWire;
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::{Uuid, Variant, Version};

const __STATE_FILE: &str = "state.v1.bin";
const __STATE_MAGIC: &[u8; 14] = b"A7MC_STATE_V1\0";
const __MAX_STATE_BYTES: u64 = 1024 * 1024;
const __MAX_MANIFEST_BYTES: usize = 64 * 1024;
const __MAX_SIGNED_CONTROL_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedInstallEvidence {
    update_lease_raw: Vec<u8>,
    update_lease_kid: String,
    update_lease_signature: [u8; 64],
    manifest_raw: Vec<u8>,
    manifest_leaf_kid: String,
    manifest_signature: [u8; 64],
    delegation_raw: Vec<u8>,
    delegation_root_kid: String,
    delegation_root_signature: [u8; 64],
}

impl SignedInstallEvidence {
    pub fn from_wire(wire: &UpdatePlanWire) -> Result<Self, InstallError> {
        let evidence = Self {
            update_lease_raw: wire.update_lease_raw.clone(),
            update_lease_kid: wire.update_lease_kid.clone(),
            update_lease_signature: wire.update_lease_signature,
            manifest_raw: wire.manifest_raw.clone(),
            manifest_leaf_kid: wire.manifest_leaf_kid.clone(),
            manifest_signature: wire.manifest_signature,
            delegation_raw: wire.delegation_raw.clone(),
            delegation_root_kid: wire.delegation_root_kid.clone(),
            delegation_root_signature: wire.delegation_root_signature,
        };
        validate_evidence(&evidence)?;
        Ok(evidence)
    }

    pub fn stored(&self) -> StoredReleaseEvidence<'_> {
        StoredReleaseEvidence::new(
            &self.update_lease_raw,
            &self.update_lease_kid,
            &self.update_lease_signature,
            DelegatedManifest::new(
                &self.manifest_raw,
                &self.manifest_leaf_kid,
                &self.manifest_signature,
                &self.delegation_raw,
                &self.delegation_root_kid,
                &self.delegation_root_signature,
            ),
        )
    }
}

pub trait ArtifactSource {
    fn write_artifact(
        &mut self,
        artifact: &ReleaseArtifact,
        output: &mut dyn Write,
    ) -> Result<(), InstallError>;

    fn begin_verification(&mut self, _artifact: &ReleaseArtifact) {}
}

pub trait ExecutableVerifier {
    fn verify(&self, path: &Path, signer_spki_sha256: &[u8; 32]) -> Result<(), InstallError>;
}

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("install path is invalid")]
    Path,
    #[error("install path contains a reparse point")]
    ReparsePoint,
    #[error("artifact download failed")]
    Download,
    #[error("artifact size or hash is invalid")]
    Integrity,
    #[error("artifact signature is invalid")]
    Signature,
    #[error("release is already installed")]
    AlreadyInstalled,
    #[error("install state is invalid")]
    State,
    #[error("install state rolled back")]
    Rollback,
    #[error("install storage failed")]
    Io(#[source] io::Error),
}

impl PartialEq for InstallError {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleasePointer {
    deployment_id: Uuid,
    deployment_sequence: u64,
    release_id: Uuid,
    app_build_id: String,
    manifest_sha256: [u8; 32],
    app_size: u64,
    app_sha256: [u8; 32],
    app_signer_spki_sha256: Option<[u8; 32]>,
    core_size: u64,
    core_sha256: [u8; 32],
    core_build_id: String,
    evidence: SignedInstallEvidence,
}

impl ReleasePointer {
    pub fn deployment_id(&self) -> Uuid {
        self.deployment_id
    }

    pub fn deployment_sequence(&self) -> u64 {
        self.deployment_sequence
    }

    pub fn release_id(&self) -> Uuid {
        self.release_id
    }

    pub fn app_build_id(&self) -> &str {
        &self.app_build_id
    }

    pub fn manifest_sha256(&self) -> &[u8; 32] {
        &self.manifest_sha256
    }

    pub fn app_signer_spki_sha256(&self) -> Option<&[u8; 32]> {
        self.app_signer_spki_sha256.as_ref()
    }

    pub fn evidence(&self) -> &SignedInstallEvidence {
        &self.evidence
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstalledState {
    highest_seen_deployment_sequence: u64,
    highest_seen_bootstrapper_deployment_sequence: u64,
    current: Option<ReleasePointer>,
    pending: Option<ReleasePointer>,
    last_good: Option<ReleasePointer>,
    eligible_fallback: Option<ReleasePointer>,
    failed: Option<ReleasePointer>,
    bootstrapper_current: Option<BootstrapperPointer>,
    bootstrapper_pending: Option<BootstrapperPointer>,
    bootstrapper_failed: Option<BootstrapperPointer>,
}

impl InstalledState {
    pub fn highest_seen_deployment_sequence(&self) -> u64 {
        self.highest_seen_deployment_sequence
    }

    pub fn highest_seen_bootstrapper_deployment_sequence(&self) -> u64 {
        self.highest_seen_bootstrapper_deployment_sequence
    }

    pub fn current(&self) -> Option<&ReleasePointer> {
        self.current.as_ref()
    }

    pub fn pending(&self) -> Option<&ReleasePointer> {
        self.pending.as_ref()
    }

    pub fn last_good(&self) -> Option<&ReleasePointer> {
        self.last_good.as_ref()
    }

    pub fn eligible_fallback(&self) -> Option<&ReleasePointer> {
        self.eligible_fallback.as_ref()
    }

    pub fn failed(&self) -> Option<&ReleasePointer> {
        self.failed.as_ref()
    }

    pub fn bootstrapper_current(&self) -> Option<&BootstrapperPointer> {
        self.bootstrapper_current.as_ref()
    }

    pub fn bootstrapper_pending(&self) -> Option<&BootstrapperPointer> {
        self.bootstrapper_pending.as_ref()
    }

    pub fn bootstrapper_failed(&self) -> Option<&BootstrapperPointer> {
        self.bootstrapper_failed.as_ref()
    }

    pub fn launch_pointer(&self) -> Option<&ReleasePointer> {
        self.pending.as_ref().or(self.current.as_ref())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BootstrapperPointer {
    deployment_id: Uuid,
    deployment_sequence: u64,
    release_id: Uuid,
    build_id: String,
    manifest_sha256: [u8; 32],
    artifact_size: u64,
    artifact_sha256: [u8; 32],
    signer_spki_sha256: Option<[u8; 32]>,
    evidence: SignedInstallEvidence,
}

impl BootstrapperPointer {
    pub fn deployment_id(&self) -> Uuid {
        self.deployment_id
    }

    pub fn deployment_sequence(&self) -> u64 {
        self.deployment_sequence
    }

    pub fn release_id(&self) -> Uuid {
        self.release_id
    }

    pub fn build_id(&self) -> &str {
        &self.build_id
    }

    pub fn manifest_sha256(&self) -> &[u8; 32] {
        &self.manifest_sha256
    }

    pub fn artifact_size(&self) -> u64 {
        self.artifact_size
    }

    pub fn artifact_sha256(&self) -> &[u8; 32] {
        &self.artifact_sha256
    }

    pub fn signer_spki_sha256(&self) -> Option<&[u8; 32]> {
        self.signer_spki_sha256.as_ref()
    }

    pub fn evidence(&self) -> &SignedInstallEvidence {
        &self.evidence
    }
}

#[derive(Debug)]
pub struct StagedRelease {
    directory: PathBuf,
    version_name: String,
    pointer: ReleasePointer,
    fallback: Option<DeploymentFallback>,
}

pub struct InstallStore {
    program_root: PathBuf,
    state_root: PathBuf,
}

impl InstallStore {
    pub fn for_current_user() -> Result<Self, InstallError> {
        let local = local_app_data()?;
        Self::new(local.join("A7OMIC"), local.join("A7OMIC").join("update"))
    }

    pub fn new(
        program_root: impl AsRef<Path>,
        state_root: impl AsRef<Path>,
    ) -> Result<Self, InstallError> {
        let program_root = program_root.as_ref().to_path_buf();
        let state_root = state_root.as_ref().to_path_buf();
        if !program_root.is_absolute() || !state_root.is_absolute() {
            return Err(InstallError::Path);
        }
        ensure_directory_chain(&program_root.join(".staging"))?;
        ensure_directory_chain(&program_root.join("bootstrapper"))?;
        ensure_directory_chain(&state_root)?;
        Ok(Self {
            program_root,
            state_root,
        })
    }

    pub fn program_root(&self) -> &Path {
        &self.program_root
    }

    pub fn state_root(&self) -> &Path {
        &self.state_root
    }

    pub fn bootstrapper_root(&self) -> PathBuf {
        self.program_root.join("bootstrapper")
    }

    pub fn check_bootstrapper_path(
        &self,
        path: &Path,
        allow_missing: bool,
    ) -> Result<(), InstallError> {
        let root = self.bootstrapper_root();
        if path.parent() != Some(root.as_path()) {
            return Err(InstallError::Path);
        }
        reject_reparse(&root)?;
        match fs::symlink_metadata(path) {
            Ok(metadata) => {
                reject_file_metadata(&metadata)?;
                if !metadata.is_file() {
                    return Err(InstallError::Path);
                }
                let file = open_existing_nofollow(path)?;
                reject_open_file_links(&file)
            }
            Err(error) if allow_missing && error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(InstallError::Io(error)),
        }
    }

    pub fn copy_bootstrapper_new(
        &self,
        source: &Path,
        destination: &Path,
    ) -> Result<(), InstallError> {
        if destination.parent() != Some(self.bootstrapper_root().as_path()) {
            return Err(InstallError::Path);
        }
        reject_reparse(source.parent().ok_or(InstallError::Path)?)?;
        self.check_bootstrapper_path(destination, true)?;
        if destination.exists() {
            return Err(InstallError::AlreadyInstalled);
        }
        let mut source = open_existing_nofollow(source)?;
        reject_open_file_links(&source)?;
        let metadata = source.metadata().map_err(InstallError::Io)?;
        reject_file_metadata(&metadata)?;
        if metadata.len() == 0 || metadata.len() > 10 * 1024 * 1024 {
            return Err(InstallError::Integrity);
        }
        let mut destination_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)
            .map_err(InstallError::Io)?;
        reject_open_file_links(&destination_file)?;
        let copied = io::copy(&mut source, &mut destination_file).map_err(InstallError::Io)?;
        if copied != metadata.len() {
            return Err(InstallError::Integrity);
        }
        destination_file.flush().map_err(InstallError::Io)?;
        destination_file.sync_all().map_err(InstallError::Io)?;
        self.check_bootstrapper_path(destination, false)
    }

    pub fn remove_bootstrapper_file(&self, path: &Path) -> Result<(), InstallError> {
        let root = self.bootstrapper_root();
        reject_reparse(&root)?;
        remove_validated_file(path, &root)
    }

    pub fn stage(
        &self,
        plan: &VerifiedReleasePlan,
        evidence: SignedInstallEvidence,
        source: &mut dyn ArtifactSource,
        verifier: &dyn ExecutableVerifier,
    ) -> Result<StagedRelease, InstallError> {
        let version_name = version_name(plan.deployment_sequence(), plan.app_build_id());
        if self
            .program_root
            .join("versions")
            .join(&version_name)
            .exists()
        {
            return Err(InstallError::AlreadyInstalled);
        }
        let staging_root = self.program_root.join(".staging");
        reject_reparse(&staging_root)?;
        let directory = staging_root.join(format!("{version_name}-{}", Uuid::new_v4().simple()));
        fs::create_dir(&directory).map_err(InstallError::Io)?;
        let mut guard = StageGuard::new(directory.clone(), staging_root.clone());
        let mut checks = Vec::with_capacity(plan.artifacts().len());

        for artifact in plan.artifacts() {
            let output_path = join_artifact(&directory, artifact.relative_path())?;
            let parent = output_path.parent().ok_or(InstallError::Path)?;
            ensure_directory_chain(parent)?;
            let file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&output_path)
                .map_err(InstallError::Io)?;
            reject_open_file_links(&file)?;
            let mut output = BoundedFile::new(file, artifact.size());
            if let Err(error) = source.write_artifact(artifact, &mut output) {
                if output.overflowed {
                    return Err(InstallError::Integrity);
                }
                return Err(error);
            }
            output.flush().map_err(InstallError::Io)?;
            output.file.sync_all().map_err(InstallError::Io)?;
            checks.push((artifact, output_path, output.written, output.hash()));
        }

        source.begin_verification(&plan.artifacts()[0]);
        for (artifact, output_path, written, hash) in checks {
            if written != artifact.size() || hash != *artifact.sha256() {
                return Err(InstallError::Integrity);
            }
            if artifact.role() == ArtifactRole::AppExe
                && let Some(signer) = artifact.signer_spki_sha256()
            {
                verifier.verify(&output_path, signer)?;
            }
        }

        guard.keep = true;
        Ok(StagedRelease {
            directory,
            version_name,
            pointer: ReleasePointer {
                deployment_id: plan.deployment_id(),
                deployment_sequence: plan.deployment_sequence(),
                release_id: plan.release_id(),
                app_build_id: plan.app_build_id().to_string(),
                manifest_sha256: *plan.manifest_sha256(),
                app_size: plan.artifacts()[0].size(),
                app_sha256: *plan.artifacts()[0].sha256(),
                app_signer_spki_sha256: plan.artifacts()[0].signer_spki_sha256().copied(),
                core_size: plan.artifacts()[1].size(),
                core_sha256: *plan.artifacts()[1].sha256(),
                core_build_id: plan.core_build_id().to_string(),
                evidence,
            },
            fallback: plan.fallback().cloned(),
        })
    }

    pub fn commit(&self, staged: StagedRelease) -> Result<InstalledState, InstallError> {
        self.commit_with(staged, || {})
    }

    pub fn commit_with(
        &self,
        staged: StagedRelease,
        installing: impl FnOnce(),
    ) -> Result<InstalledState, InstallError> {
        installing();
        let mut state = self.inspect()?;
        if staged.pointer.deployment_sequence <= state.highest_seen_deployment_sequence {
            return Err(InstallError::Rollback);
        }
        let versions = self.program_root.join("versions");
        ensure_directory_chain(&versions)?;
        let version = versions.join(&staged.version_name);
        if version.exists() {
            return Err(InstallError::AlreadyInstalled);
        }
        fs::rename(&staged.directory, &version).map_err(InstallError::Io)?;
        reject_reparse(&version)?;
        sync_directory(&versions)?;

        let fallback = staged
            .fallback
            .as_ref()
            .and_then(|authorized| find_fallback(&state, authorized));
        state.highest_seen_deployment_sequence = staged.pointer.deployment_sequence;
        state.pending = Some(staged.pointer);
        state.eligible_fallback = fallback;
        state.failed = None;
        self.write_state(&state)?;
        self.prune_versions(&state)?;
        Ok(state)
    }

    pub fn inspect(&self) -> Result<InstalledState, InstallError> {
        let path = self.state_root.join(__STATE_FILE);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(InstalledState::default());
            }
            Err(error) => return Err(InstallError::Io(error)),
        };
        reject_file_metadata(&metadata)?;
        if metadata.len() == 0 || metadata.len() > __MAX_STATE_BYTES {
            return Err(InstallError::State);
        }
        let mut file = open_existing_nofollow(&path)?;
        reject_open_file_links(&file)?;
        let mut raw = Vec::with_capacity(metadata.len() as usize);
        file.read_to_end(&mut raw).map_err(InstallError::Io)?;
        parse_state(&raw)
    }

    pub fn recover(&self) -> Result<InstalledState, InstallError> {
        let state = self.inspect()?;
        self.validate_versions(&state)?;
        self.cleanup_staging()?;
        self.prune_versions(&state)?;
        Ok(state)
    }

    pub fn version_directory(&self, pointer: &ReleasePointer) -> Result<PathBuf, InstallError> {
        let path = self.program_root.join("versions").join(version_name(
            pointer.deployment_sequence,
            &pointer.app_build_id,
        ));
        if !path.is_dir() {
            return Err(InstallError::State);
        }
        reject_reparse(&path)?;
        Ok(path)
    }

    pub fn executable_path(&self, pointer: &ReleasePointer) -> Result<PathBuf, InstallError> {
        let path = self.version_directory(pointer)?.join("A7OMIC.exe");
        let metadata = fs::symlink_metadata(&path).map_err(InstallError::Io)?;
        reject_file_metadata(&metadata)?;
        if !metadata.is_file() {
            return Err(InstallError::State);
        }
        Ok(path)
    }

    pub fn verify_installed(
        &self,
        pointer: &ReleasePointer,
        plan: &VerifiedReleasePlan,
        verifier: &dyn ExecutableVerifier,
    ) -> Result<PathBuf, InstallError> {
        if pointer.deployment_id != plan.deployment_id()
            || pointer.deployment_sequence != plan.deployment_sequence()
            || pointer.release_id != plan.release_id()
            || pointer.manifest_sha256 != *plan.manifest_sha256()
            || pointer.app_build_id != plan.app_build_id()
            || pointer.core_build_id != plan.core_build_id()
            || pointer.app_size != plan.artifacts()[0].size()
            || pointer.app_sha256 != *plan.artifacts()[0].sha256()
            || pointer.app_signer_spki_sha256 != plan.artifacts()[0].signer_spki_sha256().copied()
            || pointer.core_size != plan.artifacts()[1].size()
            || pointer.core_sha256 != *plan.artifacts()[1].sha256()
        {
            return Err(InstallError::State);
        }
        let version = self.version_directory(pointer)?;
        let executable = version.join("A7OMIC.exe");
        verify_file(
            &executable,
            plan.artifacts()[0].size(),
            plan.artifacts()[0].sha256(),
        )?;
        if let Some(signer) = plan.artifacts()[0].signer_spki_sha256() {
            verifier.verify(&executable, signer)?;
        }
        let core = version
            .join("assets")
            .join("a7mc")
            .join("releases")
            .join(&pointer.core_build_id)
            .join("core.bin");
        verify_file(
            &core,
            plan.artifacts()[1].size(),
            plan.artifacts()[1].sha256(),
        )?;
        Ok(executable)
    }

    pub fn mark_ready(&self, pointer: &ReleasePointer) -> Result<InstalledState, InstallError> {
        let mut state = self.inspect()?;
        match state.pending.as_ref() {
            Some(pending) if pending == pointer => {
                state.last_good = state.current.take();
                state.current = state.pending.take();
                state.failed = None;
                if state.last_good != state.eligible_fallback {
                    state.last_good = state.eligible_fallback.clone();
                }
                self.write_state(&state)?;
                self.prune_versions(&state)?;
            }
            None if state.current.as_ref() == Some(pointer) => {}
            _ => return Err(InstallError::State),
        }
        Ok(state)
    }

    pub fn rollback(
        &self,
        failed: &ReleasePointer,
    ) -> Result<Option<ReleasePointer>, InstallError> {
        let mut state = self.inspect()?;
        let active_matches =
            state.pending.as_ref() == Some(failed) || state.current.as_ref() == Some(failed);
        if !active_matches {
            return Err(InstallError::State);
        }
        let fallback = match state.eligible_fallback.clone() {
            Some(fallback) => fallback,
            None => return Ok(None),
        };
        self.version_directory(&fallback)?;
        state.failed = Some(failed.clone());
        state.pending = None;
        state.current = Some(fallback.clone());
        state.eligible_fallback = None;
        state.last_good = None;
        self.write_state(&state)?;
        self.prune_versions(&state)?;
        Ok(Some(fallback))
    }

    pub fn record_bootstrapper_pending(
        &self,
        plan: &VerifiedBootstrapperPlan,
        evidence: SignedInstallEvidence,
    ) -> Result<BootstrapperPointer, InstallError> {
        let mut state = self.inspect()?;
        if plan.deployment_sequence() <= state.highest_seen_bootstrapper_deployment_sequence {
            return Err(InstallError::Rollback);
        }
        let pointer = BootstrapperPointer {
            deployment_id: plan.deployment_id(),
            deployment_sequence: plan.deployment_sequence(),
            release_id: plan.release_id(),
            build_id: plan.build_id().to_string(),
            manifest_sha256: *plan.manifest_sha256(),
            artifact_size: plan.artifact().size(),
            artifact_sha256: *plan.artifact().sha256(),
            signer_spki_sha256: plan.artifact().signer_spki_sha256().copied(),
            evidence,
        };
        state.highest_seen_bootstrapper_deployment_sequence = pointer.deployment_sequence;
        state.bootstrapper_pending = Some(pointer.clone());
        state.bootstrapper_failed = None;
        self.write_state(&state)?;
        Ok(pointer)
    }

    pub fn finish_bootstrapper_swap(
        &self,
        deployment_id: Uuid,
        deployment_sequence: u64,
        release_id: Uuid,
        build_id: &str,
        manifest_sha256: &[u8; 32],
    ) -> Result<(), InstallError> {
        let mut state = self.inspect()?;
        let expected = state
            .bootstrapper_pending
            .as_ref()
            .ok_or(InstallError::State)?;
        if expected.deployment_id != deployment_id
            || expected.deployment_sequence != deployment_sequence
            || expected.release_id != release_id
            || expected.build_id != build_id
            || expected.manifest_sha256 != *manifest_sha256
        {
            return Err(InstallError::State);
        }
        state.bootstrapper_current = state.bootstrapper_pending.take();
        state.bootstrapper_failed = None;
        self.write_state(&state)
    }

    pub fn fail_bootstrapper_swap(
        &self,
        pending: &BootstrapperPointer,
    ) -> Result<(), InstallError> {
        let mut state = self.inspect()?;
        if state.bootstrapper_pending.as_ref() != Some(pending) {
            return Err(InstallError::State);
        }
        state.bootstrapper_failed = state.bootstrapper_pending.take();
        self.write_state(&state)
    }

    pub fn verify_bootstrapper_file(
        &self,
        path: &Path,
        pointer: &BootstrapperPointer,
        plan: &VerifiedBootstrapperPlan,
        verifier: &dyn ExecutableVerifier,
    ) -> Result<(), InstallError> {
        if pointer.deployment_id != plan.deployment_id()
            || pointer.deployment_sequence != plan.deployment_sequence()
            || pointer.release_id != plan.release_id()
            || pointer.manifest_sha256 != *plan.manifest_sha256()
            || pointer.build_id != plan.build_id()
            || pointer.artifact_size != plan.artifact().size()
            || pointer.artifact_sha256 != *plan.artifact().sha256()
            || pointer.signer_spki_sha256 != plan.artifact().signer_spki_sha256().copied()
        {
            return Err(InstallError::State);
        }
        verify_file(path, plan.artifact().size(), plan.artifact().sha256())?;
        if let Some(signer) = plan.artifact().signer_spki_sha256() {
            verifier.verify(path, signer)?;
        }
        Ok(())
    }

    pub fn reconcile_bootstrapper(
        &self,
        release_id: Uuid,
        build_id: &str,
    ) -> Result<InstalledState, InstallError> {
        let mut state = self.inspect()?;
        let Some(pending) = state.bootstrapper_pending.as_ref() else {
            return Ok(state);
        };
        if pending.release_id == release_id && pending.build_id == build_id {
            state.bootstrapper_current = state.bootstrapper_pending.take();
            state.bootstrapper_failed = None;
            self.write_state(&state)?;
        }
        Ok(state)
    }

    fn validate_versions(&self, state: &InstalledState) -> Result<(), InstallError> {
        for pointer in [
            state.current.as_ref(),
            state.pending.as_ref(),
            state.last_good.as_ref(),
            state.eligible_fallback.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            self.version_directory(pointer)?;
        }
        Ok(())
    }

    fn write_state(&self, state: &InstalledState) -> Result<(), InstallError> {
        let raw = state_document(state)?;
        write_atomic(&self.state_root.join(__STATE_FILE), &raw)
    }

    fn prune_versions(&self, state: &InstalledState) -> Result<(), InstallError> {
        let versions = self.program_root.join("versions");
        let entries = match fs::read_dir(&versions) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(InstallError::Io(error)),
        };
        let keep = [
            state.current.as_ref(),
            state.pending.as_ref(),
            state.eligible_fallback.as_ref(),
        ]
        .into_iter()
        .flatten()
        .map(|pointer| version_name(pointer.deployment_sequence, &pointer.app_build_id))
        .collect::<Vec<_>>();
        for entry in entries {
            let entry = entry.map_err(InstallError::Io)?;
            let name = entry
                .file_name()
                .to_str()
                .filter(|name| valid_component(name))
                .ok_or(InstallError::Path)?
                .to_string();
            if !keep.iter().any(|kept| kept == &name) {
                safe_remove_tree(&entry.path(), &versions)?;
            }
        }
        sync_directory(&versions)
    }

    fn cleanup_staging(&self) -> Result<(), InstallError> {
        let staging = self.program_root.join(".staging");
        for entry in fs::read_dir(&staging).map_err(InstallError::Io)? {
            let entry = entry.map_err(InstallError::Io)?;
            safe_remove_tree(&entry.path(), &staging)?;
        }
        sync_directory(&staging)
    }
}

fn find_fallback(
    state: &InstalledState,
    authorized: &DeploymentFallback,
) -> Option<ReleasePointer> {
    [
        state.current.as_ref(),
        state.last_good.as_ref(),
        state.pending.as_ref(),
    ]
    .into_iter()
    .flatten()
    .find(|pointer| {
        pointer.deployment_id == authorized.deployment_id()
            && pointer.deployment_sequence == authorized.deployment_sequence()
            && pointer.release_id == authorized.release_id()
            && pointer.manifest_sha256 == *authorized.manifest_sha256()
    })
    .cloned()
}

struct StageGuard {
    path: PathBuf,
    parent: PathBuf,
    keep: bool,
}

impl StageGuard {
    fn new(path: PathBuf, parent: PathBuf) -> Self {
        Self {
            path,
            parent,
            keep: false,
        }
    }
}

impl Drop for StageGuard {
    fn drop(&mut self) {
        if !self.keep {
            let _ = safe_remove_tree(&self.path, &self.parent);
        }
    }
}

struct BoundedFile {
    file: File,
    limit: u64,
    written: u64,
    overflowed: bool,
    digest: Sha256,
}

impl BoundedFile {
    fn new(file: File, limit: u64) -> Self {
        Self {
            file,
            limit,
            written: 0,
            overflowed: false,
            digest: Sha256::new(),
        }
    }

    fn hash(&self) -> [u8; 32] {
        self.digest.clone().finalize().into()
    }
}

impl Write for BoundedFile {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let remaining = self.limit.saturating_sub(self.written);
        if buffer.len() as u64 > remaining {
            self.overflowed = true;
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "artifact exceeded signed size",
            ));
        }
        let written = self.file.write(buffer)?;
        self.digest.update(&buffer[..written]);
        self.written = self.written.saturating_add(written as u64);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn join_artifact(root: &Path, relative: &Path) -> Result<PathBuf, InstallError> {
    if relative.is_absolute()
        || relative.components().any(|component| match component {
            Component::Normal(name) => name.to_str().is_none_or(|name| !valid_component(name)),
            _ => true,
        })
    {
        return Err(InstallError::Path);
    }
    let output = root.join(relative);
    if !output.starts_with(root) {
        return Err(InstallError::Path);
    }
    Ok(output)
}

fn verify_file(path: &Path, size: u64, expected: &[u8; 32]) -> Result<(), InstallError> {
    let mut file = open_existing_nofollow(path)?;
    reject_open_file_links(&file)?;
    let metadata = file.metadata().map_err(InstallError::Io)?;
    reject_file_metadata(&metadata)?;
    if metadata.len() != size {
        return Err(InstallError::Integrity);
    }
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(InstallError::Io)?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    let actual: [u8; 32] = digest.finalize().into();
    if &actual != expected {
        return Err(InstallError::Integrity);
    }
    Ok(())
}

fn state_document(state: &InstalledState) -> Result<Vec<u8>, InstallError> {
    let mut raw = Vec::with_capacity(1024);
    raw.extend_from_slice(__STATE_MAGIC);
    raw.extend_from_slice(&state.highest_seen_deployment_sequence.to_be_bytes());
    raw.extend_from_slice(
        &state
            .highest_seen_bootstrapper_deployment_sequence
            .to_be_bytes(),
    );
    for pointer in [
        state.current.as_ref(),
        state.pending.as_ref(),
        state.last_good.as_ref(),
        state.eligible_fallback.as_ref(),
        state.failed.as_ref(),
    ] {
        encode_pointer(&mut raw, pointer)?;
    }
    for pointer in [
        state.bootstrapper_current.as_ref(),
        state.bootstrapper_pending.as_ref(),
        state.bootstrapper_failed.as_ref(),
    ] {
        encode_bootstrapper_pointer(&mut raw, pointer)?;
    }
    if raw.len().saturating_add(32) > __MAX_STATE_BYTES as usize {
        return Err(InstallError::State);
    }
    let checksum: [u8; 32] = Sha256::digest(&raw).into();
    raw.extend_from_slice(&checksum);
    Ok(raw)
}

fn parse_state(raw: &[u8]) -> Result<InstalledState, InstallError> {
    if raw.len() < __STATE_MAGIC.len() + 16 + 5 + 32 || raw.len() as u64 > __MAX_STATE_BYTES {
        return Err(InstallError::State);
    }
    let (document, checksum) = raw.split_at(raw.len() - 32);
    let expected_checksum: [u8; 32] = Sha256::digest(document).into();
    if expected_checksum != checksum {
        return Err(InstallError::State);
    }
    let mut cursor = StateCursor::new(document);
    if cursor.take(__STATE_MAGIC.len())? != __STATE_MAGIC {
        return Err(InstallError::State);
    }
    let state = InstalledState {
        highest_seen_deployment_sequence: cursor.u64()?,
        highest_seen_bootstrapper_deployment_sequence: cursor.u64()?,
        current: decode_pointer(&mut cursor)?,
        pending: decode_pointer(&mut cursor)?,
        last_good: decode_pointer(&mut cursor)?,
        eligible_fallback: decode_pointer(&mut cursor)?,
        failed: decode_pointer(&mut cursor)?,
        bootstrapper_current: decode_bootstrapper_pointer(&mut cursor)?,
        bootstrapper_pending: decode_bootstrapper_pointer(&mut cursor)?,
        bootstrapper_failed: decode_bootstrapper_pointer(&mut cursor)?,
    };
    if !cursor.done() {
        return Err(InstallError::State);
    }
    for pointer in [
        state.current.as_ref(),
        state.pending.as_ref(),
        state.last_good.as_ref(),
        state.eligible_fallback.as_ref(),
        state.failed.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        if pointer.deployment_sequence > state.highest_seen_deployment_sequence {
            return Err(InstallError::State);
        }
    }
    for pointer in [
        state.bootstrapper_current.as_ref(),
        state.bootstrapper_pending.as_ref(),
        state.bootstrapper_failed.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        if pointer.deployment_sequence > state.highest_seen_bootstrapper_deployment_sequence {
            return Err(InstallError::State);
        }
    }
    Ok(state)
}

fn encode_bootstrapper_pointer(
    output: &mut Vec<u8>,
    pointer: Option<&BootstrapperPointer>,
) -> Result<(), InstallError> {
    let Some(pointer) = pointer else {
        output.push(0);
        return Ok(());
    };
    validate_build_id(&pointer.build_id)?;
    output.push(1);
    output.extend_from_slice(pointer.deployment_id.as_bytes());
    output.extend_from_slice(&pointer.deployment_sequence.to_be_bytes());
    output.extend_from_slice(pointer.release_id.as_bytes());
    let build_length = u16::try_from(pointer.build_id.len()).map_err(|_| InstallError::State)?;
    output.extend_from_slice(&build_length.to_be_bytes());
    output.extend_from_slice(pointer.build_id.as_bytes());
    output.extend_from_slice(&pointer.manifest_sha256);
    output.extend_from_slice(&pointer.artifact_size.to_be_bytes());
    output.extend_from_slice(&pointer.artifact_sha256);
    match pointer.signer_spki_sha256 {
        Some(signer) => {
            output.push(1);
            output.extend_from_slice(&signer);
        }
        None => output.push(0),
    }
    encode_evidence(output, &pointer.evidence)?;
    Ok(())
}

fn decode_bootstrapper_pointer(
    cursor: &mut StateCursor<'_>,
) -> Result<Option<BootstrapperPointer>, InstallError> {
    match cursor.byte()? {
        0 => Ok(None),
        1 => {
            let deployment_id = parse_uuid_bytes(cursor.take(16)?)?;
            let deployment_sequence = cursor.u64()?;
            if deployment_sequence == 0 {
                return Err(InstallError::State);
            }
            let release_id = parse_uuid_bytes(cursor.take(16)?)?;
            let build_length = cursor.u16()? as usize;
            let build_id = std::str::from_utf8(cursor.take(build_length)?)
                .map_err(|_| InstallError::State)?
                .to_string();
            validate_build_id(&build_id)?;
            let manifest_sha256 = cursor
                .take(32)?
                .try_into()
                .map_err(|_| InstallError::State)?;
            let artifact_size = cursor.u64()?;
            if artifact_size == 0 {
                return Err(InstallError::State);
            }
            let artifact_sha256 = cursor
                .take(32)?
                .try_into()
                .map_err(|_| InstallError::State)?;
            let signer_spki_sha256 = match cursor.byte()? {
                0 => None,
                1 => Some(
                    cursor
                        .take(32)?
                        .try_into()
                        .map_err(|_| InstallError::State)?,
                ),
                _ => return Err(InstallError::State),
            };
            let evidence = decode_evidence(cursor)?;
            Ok(Some(BootstrapperPointer {
                deployment_id,
                deployment_sequence,
                release_id,
                build_id,
                manifest_sha256,
                artifact_size,
                artifact_sha256,
                signer_spki_sha256,
                evidence,
            }))
        }
        _ => Err(InstallError::State),
    }
}

fn validate_evidence(evidence: &SignedInstallEvidence) -> Result<(), InstallError> {
    if evidence.update_lease_raw.is_empty()
        || evidence.update_lease_raw.len() > __MAX_SIGNED_CONTROL_BYTES
        || evidence.manifest_raw.is_empty()
        || evidence.manifest_raw.len() > __MAX_MANIFEST_BYTES
        || evidence.delegation_raw.is_empty()
        || evidence.delegation_raw.len() > __MAX_SIGNED_CONTROL_BYTES
        || !valid_kid(&evidence.update_lease_kid)
        || !valid_kid(&evidence.manifest_leaf_kid)
        || !valid_kid(&evidence.delegation_root_kid)
    {
        return Err(InstallError::State);
    }
    Ok(())
}

fn valid_kid(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn encode_evidence(
    output: &mut Vec<u8>,
    evidence: &SignedInstallEvidence,
) -> Result<(), InstallError> {
    validate_evidence(evidence)?;
    encode_blob(output, &evidence.update_lease_raw)?;
    output.extend_from_slice(evidence.update_lease_kid.as_bytes());
    output.extend_from_slice(&evidence.update_lease_signature);
    encode_blob(output, &evidence.manifest_raw)?;
    output.extend_from_slice(evidence.manifest_leaf_kid.as_bytes());
    output.extend_from_slice(&evidence.manifest_signature);
    encode_blob(output, &evidence.delegation_raw)?;
    output.extend_from_slice(evidence.delegation_root_kid.as_bytes());
    output.extend_from_slice(&evidence.delegation_root_signature);
    Ok(())
}

fn encode_blob(output: &mut Vec<u8>, value: &[u8]) -> Result<(), InstallError> {
    let length = u32::try_from(value.len()).map_err(|_| InstallError::State)?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}

fn decode_evidence(cursor: &mut StateCursor<'_>) -> Result<SignedInstallEvidence, InstallError> {
    let update_lease_raw = decode_blob(cursor, __MAX_SIGNED_CONTROL_BYTES)?;
    let update_lease_kid = decode_kid(cursor)?;
    let update_lease_signature = cursor
        .take(64)?
        .try_into()
        .map_err(|_| InstallError::State)?;
    let manifest_raw = decode_blob(cursor, __MAX_MANIFEST_BYTES)?;
    let manifest_leaf_kid = decode_kid(cursor)?;
    let manifest_signature = cursor
        .take(64)?
        .try_into()
        .map_err(|_| InstallError::State)?;
    let delegation_raw = decode_blob(cursor, __MAX_SIGNED_CONTROL_BYTES)?;
    let delegation_root_kid = decode_kid(cursor)?;
    let delegation_root_signature = cursor
        .take(64)?
        .try_into()
        .map_err(|_| InstallError::State)?;
    let evidence = SignedInstallEvidence {
        update_lease_raw,
        update_lease_kid,
        update_lease_signature,
        manifest_raw,
        manifest_leaf_kid,
        manifest_signature,
        delegation_raw,
        delegation_root_kid,
        delegation_root_signature,
    };
    validate_evidence(&evidence)?;
    Ok(evidence)
}

fn decode_blob(cursor: &mut StateCursor<'_>, maximum: usize) -> Result<Vec<u8>, InstallError> {
    let length = usize::try_from(cursor.u32()?).map_err(|_| InstallError::State)?;
    if length == 0 || length > maximum {
        return Err(InstallError::State);
    }
    Ok(cursor.take(length)?.to_vec())
}

fn decode_kid(cursor: &mut StateCursor<'_>) -> Result<String, InstallError> {
    let value = std::str::from_utf8(cursor.take(43)?)
        .map_err(|_| InstallError::State)?
        .to_string();
    if !valid_kid(&value) {
        return Err(InstallError::State);
    }
    Ok(value)
}

fn validate_build_id(value: &str) -> Result<(), InstallError> {
    if value.is_empty()
        || value.len() > 128
        || value.ends_with(['.', ' '])
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(InstallError::State);
    }
    Ok(())
}

fn encode_pointer(
    output: &mut Vec<u8>,
    pointer: Option<&ReleasePointer>,
) -> Result<(), InstallError> {
    let Some(pointer) = pointer else {
        output.push(0);
        return Ok(());
    };
    validate_build_id(&pointer.app_build_id)?;
    let build_length =
        u16::try_from(pointer.app_build_id.len()).map_err(|_| InstallError::State)?;
    output.push(1);
    output.extend_from_slice(pointer.deployment_id.as_bytes());
    output.extend_from_slice(&pointer.deployment_sequence.to_be_bytes());
    output.extend_from_slice(pointer.release_id.as_bytes());
    output.extend_from_slice(&build_length.to_be_bytes());
    output.extend_from_slice(pointer.app_build_id.as_bytes());
    output.extend_from_slice(&pointer.manifest_sha256);
    output.extend_from_slice(&pointer.app_size.to_be_bytes());
    output.extend_from_slice(&pointer.app_sha256);
    match pointer.app_signer_spki_sha256 {
        Some(signer) => {
            output.push(1);
            output.extend_from_slice(&signer);
        }
        None => output.push(0),
    }
    output.extend_from_slice(&pointer.core_size.to_be_bytes());
    output.extend_from_slice(&pointer.core_sha256);
    let core_build_length =
        u16::try_from(pointer.core_build_id.len()).map_err(|_| InstallError::State)?;
    output.extend_from_slice(&core_build_length.to_be_bytes());
    output.extend_from_slice(pointer.core_build_id.as_bytes());
    encode_evidence(output, &pointer.evidence)?;
    Ok(())
}

fn decode_pointer(cursor: &mut StateCursor<'_>) -> Result<Option<ReleasePointer>, InstallError> {
    match cursor.byte()? {
        0 => Ok(None),
        1 => {
            let deployment_id = parse_uuid_bytes(cursor.take(16)?)?;
            let deployment_sequence = cursor.u64()?;
            if deployment_sequence == 0 {
                return Err(InstallError::State);
            }
            let release_id = parse_uuid_bytes(cursor.take(16)?)?;
            let build_length = cursor.u16()? as usize;
            let app_build_id = std::str::from_utf8(cursor.take(build_length)?)
                .map_err(|_| InstallError::State)?
                .to_string();
            validate_build_id(&app_build_id)?;
            let manifest_sha256 = cursor
                .take(32)?
                .try_into()
                .map_err(|_| InstallError::State)?;
            let app_size = cursor.u64()?;
            let app_sha256 = cursor
                .take(32)?
                .try_into()
                .map_err(|_| InstallError::State)?;
            let app_signer_spki_sha256 = match cursor.byte()? {
                0 => None,
                1 => Some(
                    cursor
                        .take(32)?
                        .try_into()
                        .map_err(|_| InstallError::State)?,
                ),
                _ => return Err(InstallError::State),
            };
            let core_size = cursor.u64()?;
            let core_sha256 = cursor
                .take(32)?
                .try_into()
                .map_err(|_| InstallError::State)?;
            let core_build_length = cursor.u16()? as usize;
            let core_build_id = std::str::from_utf8(cursor.take(core_build_length)?)
                .map_err(|_| InstallError::State)?
                .to_string();
            validate_build_id(&core_build_id)?;
            if app_size == 0 || core_size == 0 {
                return Err(InstallError::State);
            }
            let evidence = decode_evidence(cursor)?;
            Ok(Some(ReleasePointer {
                deployment_id,
                deployment_sequence,
                release_id,
                app_build_id,
                manifest_sha256,
                app_size,
                app_sha256,
                app_signer_spki_sha256,
                core_size,
                core_sha256,
                core_build_id,
                evidence,
            }))
        }
        _ => Err(InstallError::State),
    }
}

fn parse_uuid_bytes(value: &[u8]) -> Result<Uuid, InstallError> {
    let bytes: [u8; 16] = value.try_into().map_err(|_| InstallError::State)?;
    let parsed = Uuid::from_bytes(bytes);
    if parsed.get_variant() != Variant::RFC4122 || parsed.get_version() != Some(Version::Random) {
        return Err(InstallError::State);
    }
    Ok(parsed)
}

struct StateCursor<'a> {
    raw: &'a [u8],
    offset: usize,
}

impl<'a> StateCursor<'a> {
    fn new(raw: &'a [u8]) -> Self {
        Self { raw, offset: 0 }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], InstallError> {
        let end = self
            .offset
            .checked_add(length)
            .filter(|end| *end <= self.raw.len())
            .ok_or(InstallError::State)?;
        let value = &self.raw[self.offset..end];
        self.offset = end;
        Ok(value)
    }

    fn byte(&mut self) -> Result<u8, InstallError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, InstallError> {
        Ok(u16::from_be_bytes(
            self.take(2)?.try_into().map_err(|_| InstallError::State)?,
        ))
    }

    fn u64(&mut self) -> Result<u64, InstallError> {
        Ok(u64::from_be_bytes(
            self.take(8)?.try_into().map_err(|_| InstallError::State)?,
        ))
    }

    fn u32(&mut self) -> Result<u32, InstallError> {
        Ok(u32::from_be_bytes(
            self.take(4)?.try_into().map_err(|_| InstallError::State)?,
        ))
    }

    fn done(&self) -> bool {
        self.offset == self.raw.len()
    }
}

fn version_name(sequence: u64, app_build_id: &str) -> String {
    format!("{sequence}-{app_build_id}")
}

fn write_new(path: &Path, raw: &[u8]) -> Result<(), InstallError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(InstallError::Io)?;
    reject_open_file_links(&file)?;
    file.write_all(raw).map_err(InstallError::Io)?;
    file.flush().map_err(InstallError::Io)?;
    file.sync_all().map_err(InstallError::Io)
}

fn write_atomic(destination: &Path, raw: &[u8]) -> Result<(), InstallError> {
    let parent = destination.parent().ok_or(InstallError::Path)?;
    reject_reparse(parent)?;
    reject_existing_file(destination)?;
    let temporary = parent.join(format!(".a7mc-state-{}.tmp", Uuid::new_v4().simple()));
    let mut guard = TempGuard {
        path: temporary.clone(),
        parent: parent.to_path_buf(),
    };
    write_new(&temporary, raw)?;
    reject_reparse(parent)?;
    reject_existing_file(destination)?;
    let temporary_file = open_existing_nofollow(&temporary)?;
    reject_open_file_links(&temporary_file)?;
    replace_file(&temporary, destination).map_err(InstallError::Io)?;
    guard.path.clear();
    sync_directory(parent)
}

struct TempGuard {
    path: PathBuf,
    parent: PathBuf,
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if !self.path.as_os_str().is_empty()
            && self.path.parent() == Some(self.parent.as_path())
            && self
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(".a7mc-state-") && name.ends_with(".tmp"))
        {
            let _ = remove_validated_file(&self.path, &self.parent);
        }
    }
}

fn reject_existing_file(path: &Path) -> Result<(), InstallError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => reject_file_metadata(&metadata),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(InstallError::Io(error)),
    }
}

fn reject_file_metadata(metadata: &fs::Metadata) -> Result<(), InstallError> {
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(InstallError::ReparsePoint);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        if metadata.file_attributes() & 0x400 != 0 {
            return Err(InstallError::ReparsePoint);
        }
    }
    Ok(())
}

#[cfg(windows)]
fn reject_open_file_links(file: &File) -> Result<(), InstallError> {
    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };

    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    unsafe {
        GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut information)
            .map_err(|error| InstallError::Io(io::Error::other(error)))?;
    }
    if information.nNumberOfLinks != 1 || information.dwFileAttributes & 0x400 != 0 {
        return Err(InstallError::ReparsePoint);
    }
    Ok(())
}

#[cfg(not(windows))]
fn reject_open_file_links(file: &File) -> Result<(), InstallError> {
    use std::os::unix::fs::MetadataExt;

    if file.metadata().map_err(InstallError::Io)?.nlink() != 1 {
        return Err(InstallError::ReparsePoint);
    }
    Ok(())
}

#[cfg(windows)]
fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    use windows::core::PCWSTR;

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(destination.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(io::Error::other)
    }
}

#[cfg(not(windows))]
fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    if destination.exists() {
        fs::remove_file(destination)?;
    }
    fs::rename(source, destination)
}

#[cfg(windows)]
fn reject_reparse(path: &Path) -> Result<(), InstallError> {
    use std::os::windows::fs::MetadataExt;

    if !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
    {
        return Err(InstallError::Path);
    }
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component.as_os_str());
        if matches!(component, Component::Prefix(_)) || current.as_os_str().is_empty() {
            continue;
        }
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(InstallError::Io(error)),
        };
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(InstallError::ReparsePoint);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn reject_reparse(path: &Path) -> Result<(), InstallError> {
    let metadata = fs::symlink_metadata(path).map_err(InstallError::Io)?;
    if metadata.file_type().is_symlink() {
        return Err(InstallError::ReparsePoint);
    }
    Ok(())
}

fn ensure_directory_chain(path: &Path) -> Result<(), InstallError> {
    if !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::CurDir | Component::ParentDir))
    {
        return Err(InstallError::Path);
    }
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component.as_os_str());
        if matches!(component, Component::Prefix(_)) || current.as_os_str().is_empty() {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                reject_directory_metadata(&metadata)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&current).map_err(InstallError::Io)?;
                reject_directory_metadata(
                    &fs::symlink_metadata(&current).map_err(InstallError::Io)?,
                )?;
            }
            Err(error) => return Err(InstallError::Io(error)),
        }
    }
    reject_reparse(path)
}

fn reject_directory_metadata(metadata: &fs::Metadata) -> Result<(), InstallError> {
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(InstallError::ReparsePoint);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;

        if metadata.file_attributes() & 0x400 != 0 {
            return Err(InstallError::ReparsePoint);
        }
    }
    Ok(())
}

fn valid_component(value: &str) -> bool {
    if value.is_empty()
        || value.len() > 180
        || value.ends_with(['.', ' '])
        || matches!(value, "." | "..")
        || value.bytes().any(|byte| {
            byte < 0x20
                || matches!(
                    byte,
                    b'"' | b'*' | b'/' | b':' | b'<' | b'>' | b'?' | b'\\' | b'|'
                )
        })
    {
        return false;
    }
    let stem = value
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$")
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

fn safe_remove_tree(path: &Path, expected_parent: &Path) -> Result<(), InstallError> {
    if path.parent() != Some(expected_parent)
        || path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| !valid_component(name))
    {
        return Err(InstallError::Path);
    }
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(InstallError::Io(error)),
    };
    reject_directory_metadata(&metadata)?;
    for entry in fs::read_dir(path).map_err(InstallError::Io)? {
        let entry = entry.map_err(InstallError::Io)?;
        let child = entry.path();
        let name = entry
            .file_name()
            .to_str()
            .filter(|name| valid_component(name))
            .ok_or(InstallError::Path)?
            .to_string();
        let metadata = fs::symlink_metadata(&child).map_err(InstallError::Io)?;
        if metadata.file_type().is_symlink() {
            return Err(InstallError::ReparsePoint);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;

            if metadata.file_attributes() & 0x400 != 0 {
                return Err(InstallError::ReparsePoint);
            }
        }
        if metadata.is_dir() {
            let _ = name;
            safe_remove_tree(&child, path)?;
        } else if metadata.is_file() {
            remove_validated_file(&child, path)?;
        } else {
            return Err(InstallError::ReparsePoint);
        }
    }
    reject_directory_metadata(&fs::symlink_metadata(path).map_err(InstallError::Io)?)?;
    fs::remove_dir(path).map_err(InstallError::Io)
}

fn remove_validated_file(path: &Path, expected_parent: &Path) -> Result<(), InstallError> {
    if path.parent() != Some(expected_parent) {
        return Err(InstallError::Path);
    }
    let file = match open_existing_nofollow(path) {
        Ok(file) => file,
        Err(InstallError::Io(error)) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    reject_open_file_links(&file)?;
    drop(file);
    reject_file_metadata(&fs::symlink_metadata(path).map_err(InstallError::Io)?)?;
    fs::remove_file(path).map_err(InstallError::Io)
}

#[cfg(windows)]
fn open_existing_nofollow(path: &Path) -> Result<File, InstallError> {
    use std::os::windows::fs::OpenOptionsExt;

    use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

    OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
        .map_err(InstallError::Io)
}

#[cfg(not(windows))]
fn open_existing_nofollow(path: &Path) -> Result<File, InstallError> {
    File::open(path).map_err(InstallError::Io)
}

#[cfg(windows)]
fn sync_directory(path: &Path) -> Result<(), InstallError> {
    use std::os::windows::fs::OpenOptionsExt;

    use windows::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;

    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
        .map_err(InstallError::Io)?;
    match directory.sync_all() {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::PermissionDenied
                    | io::ErrorKind::Unsupported
                    | io::ErrorKind::InvalidInput
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(InstallError::Io(error)),
    }
}

#[cfg(not(windows))]
fn sync_directory(path: &Path) -> Result<(), InstallError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(InstallError::Io)
}

#[cfg(windows)]
fn local_app_data() -> Result<PathBuf, InstallError> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

    let raw = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None) }
        .map_err(|error| InstallError::Io(io::Error::other(error)))?;
    let value = unsafe { raw.to_string() }
        .map(PathBuf::from)
        .map_err(|error| InstallError::Io(io::Error::other(error)));
    unsafe { CoTaskMemFree(Some(raw.0.cast())) };
    value
}

#[cfg(test)]
mod state_tests {
    use super::*;

    fn evidence() -> SignedInstallEvidence {
        SignedInstallEvidence {
            update_lease_raw: vec![1],
            update_lease_kid: "A".repeat(43),
            update_lease_signature: [1; 64],
            manifest_raw: vec![2],
            manifest_leaf_kid: "B".repeat(43),
            manifest_signature: [2; 64],
            delegation_raw: vec![3],
            delegation_root_kid: "C".repeat(43),
            delegation_root_signature: [3; 64],
        }
    }

    fn pointer(sequence: u64, release: &str, build: &str) -> BootstrapperPointer {
        BootstrapperPointer {
            deployment_id: Uuid::new_v4(),
            deployment_sequence: sequence,
            release_id: Uuid::parse_str(release).unwrap(),
            build_id: build.to_string(),
            manifest_sha256: [sequence as u8; 32],
            artifact_size: 1024 * 1024,
            artifact_sha256: [sequence as u8 + 1; 32],
            signer_spki_sha256: None,
            evidence: evidence(),
        }
    }

    fn store() -> (PathBuf, InstallStore) {
        let root = std::env::temp_dir().join(format!(
            "a7omic-bootstrap-state-{}-{}",
            std::process::id(),
            Uuid::new_v4()
        ));
        let store = InstallStore::new(root.join("program"), root.join("state")).unwrap();
        (root, store)
    }

    #[test]
    fn old_process_keeps_a_recorded_pending_swap_for_resume() {
        let (root, store) = store();
        let old = pointer(
            1,
            "11111111-1111-4111-8111-111111111111",
            "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-1",
        );
        let new = pointer(
            2,
            "22222222-2222-4222-8222-222222222222",
            "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-2",
        );
        let state = InstalledState {
            highest_seen_bootstrapper_deployment_sequence: 2,
            bootstrapper_current: Some(old.clone()),
            bootstrapper_pending: Some(new.clone()),
            ..Default::default()
        };
        store.write_state(&state).unwrap();

        let recovered = store
            .reconcile_bootstrapper(old.release_id, &old.build_id)
            .unwrap();
        assert_eq!(recovered.bootstrapper_current(), Some(&old));
        assert_eq!(recovered.bootstrapper_pending(), Some(&new));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_child_restores_old_current_and_records_only_the_exact_pending() {
        let (root, store) = store();
        let old = pointer(
            1,
            "11111111-1111-4111-8111-111111111111",
            "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-1",
        );
        let new = pointer(
            2,
            "22222222-2222-4222-8222-222222222222",
            "a7mc-bootstrapper-0123456789abcdef0123456789abcdef01234567-2",
        );
        let state = InstalledState {
            highest_seen_bootstrapper_deployment_sequence: 2,
            bootstrapper_current: Some(old.clone()),
            bootstrapper_pending: Some(new.clone()),
            ..Default::default()
        };
        store.write_state(&state).unwrap();

        store.fail_bootstrapper_swap(&new).unwrap();
        let recovered = store.inspect().unwrap();
        assert_eq!(recovered.bootstrapper_current(), Some(&old));
        assert!(recovered.bootstrapper_pending().is_none());
        assert_eq!(recovered.bootstrapper_failed(), Some(&new));
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(not(windows))]
fn local_app_data() -> Result<PathBuf, InstallError> {
    Err(InstallError::Path)
}
