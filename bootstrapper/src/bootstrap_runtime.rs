use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use a7mc_client::auth_envelope::{open_response, seal_request};
use a7mc_client::client_update::{
    LeaseRefresh, PurposeState, ResolveResponse, TelemetryEvent, UpdatePurpose, download_request,
    parse_resolve_response, parse_telemetry_response, parse_ticket_response, resolve_request,
    telemetry_request, ticket_request,
};
use a7mc_client::device::{DeviceIdentity, TpmDeviceIdentity};
use a7mc_client::protocol::{Frame, Operation, ServerPins};
use a7mc_client::protocol_body::{
    AuthIdentity, AuthPurpose, ErrorAction, LeaseClaimsV2, classify_error, init_request_v3,
    parse_bootstrapper_start_response, parse_error, parse_init_response, parse_lease_v2,
    signed_lease_v2_hash, start_request_v3, validate_bootstrapper_start_binding,
    validate_init_binding_v3, verify_signed_lease_v2,
};
use a7mc_client::release::{
    DelegatedManifest, DeploymentPurpose, LeasePolicy, OnlineKeySet, ReleaseArtifact,
    ReleasePolicy, RootSet, VerifiedReleasePlan, verify_bootstrapper_manifest, verify_manifest,
    verify_stored_app_release, verify_stored_bootstrapper_release, verify_update_lease,
};
use a7mc_client::session_crypto::{
    SessionKeys, SessionWrapContext, WrappedSession, unwrap_bootstrapper_session,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::bootstrap_http::HttpClient;
use crate::install::{
    ArtifactSource, BootstrapperPointer, ExecutableVerifier, InstallError, InstallStore,
    ReleasePointer, SignedInstallEvidence,
};
use crate::launch;
use crate::trust::AuthenticodeVerifier;
use crate::ui::{UiHandle, UiMode, UiUpdate};

const __NETWORK_ERROR: &str = "network_error";
const __HASH_MISMATCH: &str = "hash_mismatch";
const __SIGNATURE_MISMATCH: &str = "signature_mismatch";
const __INSTALL_FAILED: &str = "install_failed";
const __LAUNCH_FAILED: &str = "launch_failed";
const __ROLLBACK_FAILED: &str = "rollback_failed";

#[cfg(test)]
mod telemetry_tests {
    use super::*;

    #[test]
    fn failure_codes_encode_as_canonical_telemetry_tokens() {

        for (event_name, error_code) in [
            ("download_failed", __NETWORK_ERROR),
            ("verify_failed", __HASH_MISMATCH),
            ("verify_failed", __SIGNATURE_MISMATCH),
            ("install_failed", __INSTALL_FAILED),
            ("launch_failed", __LAUNCH_FAILED),
            ("rollback_failed", __ROLLBACK_FAILED),
        ] {
            let event = TelemetryEvent {
                event_id: Uuid::new_v4(),
                attempt_id: Uuid::new_v4(),
                event_name,
                deployment_id: Uuid::new_v4(),
                release_id: Uuid::new_v4(),
                error_code: Some(error_code),
                bytes: 0,
                duration_ms: 1,
            };
            let body = telemetry_request(&event, &[1; 32]).unwrap();
            let fields: serde_json::Value = serde_json::from_slice(&body).unwrap();

            assert_eq!(fields[3], event_name);
            assert_eq!(fields[6], error_code);
        }

    }
}

pub struct RuntimeError {
    pub message: String,
    pub forget_login: bool,
}

pub fn run(
    ui: &UiHandle,
    license: &str,
    authenticated: impl FnOnce() -> Result<(), ()>,
) -> Result<(), RuntimeError> {
    let config =
        Config::load().map_err(|_| failure("This bootstrapper build is not configured.", false))?;
    let http =
        HttpClient::new().map_err(|_| failure("Luaegis is unavailable right now.", false))?;
    let device = TpmDeviceIdentity::load_or_create()
        .map_err(|_| failure("A hardware-backed device key is required.", false))?;
    let mut session = authenticate(&config, &http, &device, license)?;
    authenticated().map_err(|_| failure("Your verified login could not be saved.", false))?;

    ui.publish(UiUpdate::busy(
        "Checking for updates...",
        "Resolving the signed stable deployment…",
    ));
    let store = InstallStore::for_current_user()
        .map_err(|_| failure("The local update directory is unavailable.", false))?;
    let recovered = store
        .recover()
        .map_err(|_| failure("The local update state is invalid.", false))?;
    if let Some(pending) = recovered.bootstrapper_pending()
        && (pending.release_id() != config.client_release_id
            || pending.build_id() != config.client_build_id)
    {
        let plan = verify_bootstrapper_pointer(&config, &session, pending)?;
        let next = crate::self_update::next_path(&store);
        store
            .verify_bootstrapper_file(&next, pending, &plan, &AuthenticodeVerifier)
            .map_err(|_| failure("The pending bootstrapper is invalid.", false))?;
        crate::self_update::begin_swap(&store, pending, &plan, &next)
            .map_err(|_| failure("The pending bootstrapper could not resume.", false))?;
        std::process::exit(0);
    }
    let finishing_self_update = recovered.bootstrapper_pending().is_some_and(|pending| {
        pending.release_id() == config.client_release_id
            && pending.build_id() == config.client_build_id
    });
    let state = store
        .reconcile_bootstrapper(config.client_release_id, &config.client_build_id)
        .map_err(|_| failure("The bootstrapper update state is invalid.", false))?;
    if finishing_self_update {
        crate::self_update::finish_healthy(&store)
            .map_err(|_| failure("The previous bootstrapper could not be retired.", false))?;
    }
    let app_state = purpose_state(&state)?;
    let bootstrap_running = state.bootstrapper_current();
    let bootstrap_failed = state.bootstrapper_failed();
    let bootstrap_state = PurposeState::new(
        bootstrap_running.map(|pointer| pointer.deployment_id()),
        bootstrap_running
            .map(|pointer| pointer.deployment_sequence())
            .unwrap_or(0),
        state.highest_seen_bootstrapper_deployment_sequence(),
        bootstrap_running.map(|pointer| pointer.release_id()),
        bootstrap_failed.map(|pointer| pointer.deployment_id()),
        bootstrap_failed.map(|pointer| pointer.release_id()),
    )
    .map_err(|_| failure("The bootstrapper update state is invalid.", false))?;
    let body = resolve_request(
        env!("CARGO_PKG_VERSION"),
        &app_state,
        &bootstrap_state,
        &session.lease_hash,
    )
    .map_err(|_| failure("The update request could not be created.", false))?;
    let response_body = device_control(
        &http,
        &device,
        &config.pins,
        &session,
        Operation::UpdateResolve,
        session.lease.sequence + 1,
        body,
    )?;
    let response = parse_resolve_response(&response_body)
        .map_err(|_| failure("The signed update response is invalid.", false))?;

    let (target, launch_event) = match response {
        ResolveResponse::Current { refresh, .. } => {
            advance_session(&config, &mut session, refresh)?;
            let target = state
                .launch_pointer()
                .cloned()
                .ok_or_else(|| failure("No signed A7OMIC release is installed.", false))?;
            let attempt = Attempt::new(&target);
            (target, LaunchEvent::Cold(attempt))
        }
        ResolveResponse::Update { refresh, plan, .. } => {
            advance_session(&config, &mut session, refresh)?;
            let evidence = SignedInstallEvidence::from_wire(&plan)
                .map_err(|_| failure("The signed installation evidence is invalid.", false))?;
            let deployment_purpose = match plan.purpose {
                UpdatePurpose::App => DeploymentPurpose::App,
                UpdatePurpose::Bootstrapper => DeploymentPurpose::Bootstrapper,
            };
            let highest = match deployment_purpose {
                DeploymentPurpose::App => state.highest_seen_deployment_sequence(),
                DeploymentPurpose::Bootstrapper => {
                    state.highest_seen_bootstrapper_deployment_sequence()
                }
            };
            let lease_policy = LeasePolicy::new_for(
                deployment_purpose,
                session.lease.session_id,
                session.lease.device_id,
                session.lease.generation,
                highest,
                session.clock.now_s(),
            )
            .map_err(|_| failure("The update lease policy is invalid.", false))?;
            let deployment = verify_update_lease(
                &plan.update_lease_raw,
                &plan.update_lease_kid,
                &plan.update_lease_signature,
                &config.online,
                &lease_policy,
            )
            .map_err(|_| failure("The deployment authorization is invalid.", false))?;
            let signed = DelegatedManifest::new(
                &plan.manifest_raw,
                &plan.manifest_leaf_kid,
                &plan.manifest_signature,
                &plan.delegation_raw,
                &plan.delegation_root_kid,
                &plan.delegation_root_signature,
            );
            let release_policy =
                ReleasePolicy::new(env!("CARGO_PKG_VERSION"), session.clock.now_s())
                    .map_err(|_| failure("The release policy is invalid.", false))?;
            match plan.purpose {
                UpdatePurpose::App => {
                    let verified =
                        verify_manifest(&signed, &config.roots, &deployment, &release_policy)
                            .map_err(|_| {
                                failure("The signed release manifest is invalid.", false)
                            })?;
                    let attempt = Attempt::new_verified(&verified);
                    let target = install_app(
                        ui,
                        &http,
                        &device,
                        &config,
                        &mut session,
                        &store,
                        verified,
                        evidence,
                        &attempt,
                    )?;
                    (target, LaunchEvent::Updated(attempt))
                }
                UpdatePurpose::Bootstrapper => {
                    let verified = verify_bootstrapper_manifest(
                        &signed,
                        &config.roots,
                        &deployment,
                        &release_policy,
                    )
                    .map_err(|_| failure("The signed bootstrapper manifest is invalid.", false))?;
                    return install_bootstrapper(
                        ui,
                        &http,
                        &device,
                        &config,
                        &mut session,
                        &store,
                        verified,
                        evidence,
                    );
                }
            }
        }
    };

    launch_target(
        ui,
        &http,
        &device,
        &config,
        &mut session,
        &store,
        target,
        launch_event,
    )
}

#[allow(clippy::too_many_arguments)]
fn install_bootstrapper(
    ui: &UiHandle,
    http: &HttpClient,
    device: &TpmDeviceIdentity,
    config: &Config,
    session: &mut Session,
    store: &InstallStore,
    plan: a7mc_client::release::VerifiedBootstrapperPlan,
    evidence: SignedInstallEvidence,
) -> Result<(), RuntimeError> {
    ui.publish(UiUpdate {
        status: "Updating · 0%".to_string(),
        detail: "Downloading the signed bootstrapper release…".to_string(),
        progress: Some((0, plan.artifact().size())),
        mode: UiMode::Busy,
    });
    let next = crate::self_update::next_path(store);
    match fs::symlink_metadata(&next) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(failure("The self-update staging path is unsafe.", false));
        }
        Ok(_) => fs::remove_file(&next)
            .map_err(|_| failure("The old self-update stage could not be removed.", false))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(failure("The self-update staging path is invalid.", false)),
    }
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&next)
        .map_err(|_| failure("The self-update stage could not be created.", false))?;
    let mut output = DigestWriter::new(file, plan.artifact().size());
    let mut source = NetworkSource {
        http,
        device,
        config,
        session,
        ui,
        update_lease_id: plan.update_lease_id(),
        max_tickets: plan.max_tickets(),
        tickets: HashMap::new(),
        total: plan.artifact().size(),
        completed: 0,
        received: 0,
        verifying_published: false,
    };
    source.download(
        plan.artifact().artifact_id(),
        plan.artifact().size(),
        &mut output,
    )?;
    drop(source);
    output
        .flush()
        .and_then(|_| output.file.sync_all())
        .map_err(|_| failure("The self-update stage could not be flushed.", false))?;
    if output.written != plan.artifact().size() || output.hash() != *plan.artifact().sha256() {
        return Err(failure("The self-update hash is invalid.", false));
    }
    if let Some(signer) = plan.artifact().signer_spki_sha256() {
        AuthenticodeVerifier
            .verify(&next, signer)
            .map_err(|_| failure("The self-update publisher is invalid.", false))?;
    }
    let pointer = store
        .record_bootstrapper_pending(&plan, evidence)
        .map_err(|_| failure("The self-update state could not be committed.", false))?;
    crate::self_update::begin_swap(store, &pointer, &plan, &next)
        .map_err(|_| failure("The self-update restart could not be prepared.", false))?;
    std::process::exit(0)
}

struct DigestWriter {
    file: std::fs::File,
    digest: Sha256,
    limit: u64,
    written: u64,
}

impl DigestWriter {
    fn new(file: std::fs::File, limit: u64) -> Self {
        Self {
            file,
            digest: Sha256::new(),
            limit,
            written: 0,
        }
    }

    fn hash(&self) -> [u8; 32] {
        self.digest.clone().finalize().into()
    }
}

impl Write for DigestWriter {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        if buffer.len() as u64 > self.limit.saturating_sub(self.written) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "self-update exceeded signed size",
            ));
        }
        let written = self.file.write(buffer)?;
        self.digest.update(&buffer[..written]);
        self.written = self.written.saturating_add(written as u64);
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

fn authenticate(
    config: &Config,
    http: &HttpClient,
    device: &TpmDeviceIdentity,
    license: &str,
) -> Result<Session, RuntimeError> {
    let identity = config.identity();
    let init_body = init_request_v3(
        &identity,
        device.hardware_id(),
        device.sign_spki(),
        device.wrap_spki(),
    )
    .map_err(|_| failure("The authentication request is invalid.", false))?;
    let init_frame = Frame::init_request(system_time_s()?, init_body, license.as_bytes())
        .map_err(|_| failure("The authentication request could not be sealed.", false))?;
    let sealed = seal_request(init_frame, license, license.as_bytes())
        .map_err(|_| failure("The authentication request could not be sealed.", false))?;
    let wire = http
        .post_control(Operation::Init, None, &sealed.wire, Some(license))
        .map_err(|_| failure("Luaegis is unavailable right now.", false))?;
    let response = open_response(
        &wire.wire,
        license,
        license.as_bytes(),
        &sealed.frame,
        &config.pins,
    )
    .map_err(|_| failure("Luaegis returned an invalid signed response.", false))?;
    if wire.status != 200 {
        return Err(server_failure(wire.status, &response.body));
    }
    let init = parse_init_response(&response.body)
        .map_err(|_| failure("Luaegis returned an invalid session challenge.", false))?;
    validate_init_binding_v3(&init, &identity, device.sign_spki(), device.wrap_spki())
        .map_err(|_| failure("The session challenge does not match this build.", false))?;

    let start_body = start_request_v3(
        &init.challenge,
        device.hardware_id(),
        device.sign_spki(),
        device.wrap_spki(),
        &identity,
    )
    .map_err(|_| failure("The session request is invalid.", false))?;
    let start_frame = Frame::device_request(
        Operation::Start,
        init.server_time_s,
        1,
        init.session_id,
        start_body,
        &init.pre_session_secret,
        |hash| device.sign_hash(hash),
    )
    .map_err(|_| failure("The session request could not be signed.", false))?;
    let start_request_hash = start_frame
        .request_hash()
        .map_err(|_| failure("The session request hash is invalid.", false))?;
    let outer = Zeroizing::new(URL_SAFE_NO_PAD.encode(init.pre_session_secret));
    let sealed = seal_request(start_frame, &outer, &init.pre_session_secret)
        .map_err(|_| failure("The session request could not be sealed.", false))?;
    let wire = http
        .post_control(Operation::Start, Some(init.session_id), &sealed.wire, None)
        .map_err(|_| failure("Luaegis is unavailable right now.", false))?;
    let response = open_response(
        &wire.wire,
        &outer,
        &init.pre_session_secret,
        &sealed.frame,
        &config.pins,
    )
    .map_err(|_| failure("Luaegis returned an invalid signed response.", false))?;
    if wire.status != 200 {
        return Err(server_failure(wire.status, &response.body));
    }
    let start = parse_bootstrapper_start_response(&response.body)
        .map_err(|_| failure("Luaegis returned an invalid bootstrapper session.", false))?;
    validate_bootstrapper_start_binding(&start, &init, &identity)
        .map_err(|_| failure("The session does not match this bootstrapper.", false))?;
    verify_signed_lease_v2(
        &config.pins,
        &start.lease_claims,
        &start.lease_kid,
        &start.lease_sig,
    )
    .map_err(|_| failure("The signed session lease is invalid.", false))?;
    let keys = unwrap_bootstrapper_session(
        device,
        &SessionWrapContext {
            session_id: init.session_id,
            device_id: start.device_id,
            generation: start.generation,
            auth_release_id: config.auth_release_id,
            auth_build_id: &config.auth_build_id,
            auth_binding_hash: config.auth_binding_hash,
            start_request_hash,
        },
        &WrappedSession {
            server_sec1: &start.server_sec1,
            salt: start.wrap_salt,
            iv: start.wrap_iv,
            ciphertext: &start.wrapped_session_ciphertext,
            tag: start.wrap_tag,
        },
    )
    .map_err(|_| failure("The hardware-bound session could not be opened.", false))?;
    Session::new(
        keys,
        start.lease_claims,
        start.lease,
        start.lease_kid,
        start.lease_sig,
        start.server_time_s,
    )
}

#[allow(clippy::too_many_arguments)]
fn install_app(
    ui: &UiHandle,
    http: &HttpClient,
    device: &TpmDeviceIdentity,
    config: &Config,
    session: &mut Session,
    store: &InstallStore,
    plan: VerifiedReleasePlan,
    evidence: SignedInstallEvidence,
    attempt: &Attempt,
) -> Result<ReleasePointer, RuntimeError> {
    let total = plan.artifacts().iter().map(ReleaseArtifact::size).sum();
    emit_telemetry(
        http,
        device,
        config,
        session,
        attempt,
        "download_started",
        None,
        0,
    )?;
    ui.publish(UiUpdate {
        status: "Updating · 0%".to_string(),
        detail: "Receiving signed release bytes…".to_string(),
        progress: Some((0, total)),
        mode: UiMode::Busy,
    });
    let mut source = NetworkSource {
        http,
        device,
        config,
        session,
        ui,
        update_lease_id: plan.update_lease_id(),
        max_tickets: plan.max_tickets(),
        tickets: HashMap::new(),
        total,
        completed: 0,
        received: 0,
        verifying_published: false,
    };
    let staged = match store.stage(&plan, evidence, &mut source, &AuthenticodeVerifier) {
        Ok(staged) => staged,
        Err(error) => {
            let (event, code) = match error {
                InstallError::Download => ("download_failed", __NETWORK_ERROR),
                InstallError::Integrity => ("verify_failed", __HASH_MISMATCH),
                InstallError::Signature => ("verify_failed", __SIGNATURE_MISMATCH),
                _ => ("install_failed", __INSTALL_FAILED),
            };
            let received = source.received;
            drop(source);
            let _ = emit_telemetry(
                http,
                device,
                config,
                session,
                attempt,
                event,
                Some(code),
                received,
            );
            return Err(install_failure(error));
        }
    };
    drop(source);
    emit_telemetry(
        http,
        device,
        config,
        session,
        attempt,
        "download_ok",
        None,
        total,
    )?;
    emit_telemetry(
        http,
        device,
        config,
        session,
        attempt,
        "verify_ok",
        None,
        total,
    )?;
    let installed = match store.commit_with(staged, || {
        ui.publish(UiUpdate::busy(
            "Installing...",
            "Switching to the verified version atomically…",
        ));
    }) {
        Ok(installed) => installed,
        Err(error) => {
            let _ = emit_telemetry(
                http,
                device,
                config,
                session,
                attempt,
                "install_failed",
                Some(__INSTALL_FAILED),
                total,
            );
            return Err(install_failure(error));
        }
    };
    emit_telemetry(
        http,
        device,
        config,
        session,
        attempt,
        "install_ok",
        None,
        total,
    )?;
    installed
        .pending()
        .cloned()
        .ok_or_else(|| failure("The installed release was not committed.", false))
}

#[allow(clippy::too_many_arguments)]
fn launch_target(
    ui: &UiHandle,
    http: &HttpClient,
    device: &TpmDeviceIdentity,
    config: &Config,
    session: &mut Session,
    store: &InstallStore,
    target: ReleasePointer,
    launch_event: LaunchEvent,
) -> Result<(), RuntimeError> {
    if !crate::webview::is_present()
        .map_err(|_| failure("The WebView2 prerequisite could not be checked.", false))?
    {
        return Err(failure("Microsoft WebView2 is required.", false));
    }
    ui.publish(UiUpdate::busy(
        "Starting...",
        "Waiting for the signed release to report ready…",
    ));
    let plan = verify_pointer(config, session, &target)?;
    let executable = store
        .verify_installed(&target, &plan, &AuthenticodeVerifier)
        .map_err(|_| failure("The installed executable is invalid.", false))?;
    if launch::launch_and_wait(&executable, target.release_id()).is_ok() {
        store
            .mark_ready(&target)
            .map_err(|_| failure("The ready release state could not be saved.", false))?;
        ui.publish(UiUpdate {
            status: "Ready".to_string(),
            detail: "A7OMIC is running.".to_string(),
            progress: Some((1, 1)),
            mode: UiMode::Ready,
        });
        let (attempt, event_name) = match &launch_event {
            LaunchEvent::Cold(attempt) => (attempt, "cold_launch_ok"),
            LaunchEvent::Updated(attempt) => (attempt, "launch_ok"),
        };
        emit_telemetry(http, device, config, session, attempt, event_name, None, 0)?;
        return Ok(());
    }

    let attempt = launch_event.attempt();
    let _ = emit_telemetry(
        http,
        device,
        config,
        session,
        attempt,
        "launch_failed",
        Some(__LAUNCH_FAILED),
        0,
    );

    ui.publish(UiUpdate::busy(
        "Rolling back",
        "The new release did not become ready. Restoring the signed fallback…",
    ));
    let fallback = match store.rollback(&target) {
        Ok(fallback) => fallback,
        Err(_) => {
            let _ = emit_telemetry(
                http,
                device,
                config,
                session,
                attempt,
                "rollback_failed",
                Some(__ROLLBACK_FAILED),
                0,
            );
            return Err(failure("Rollback state is invalid.", false));
        }
    }
    .ok_or_else(|| {
        failure(
            "A7OMIC failed to launch and no fallback is authorized.",
            false,
        )
    })?;
    let fallback_plan = verify_pointer(config, session, &fallback)?;
    let executable = store
        .verify_installed(&fallback, &fallback_plan, &AuthenticodeVerifier)
        .map_err(|_| failure("The fallback executable is invalid.", false))?;
    launch::launch_and_wait(&executable, fallback.release_id())
        .map_err(|_| failure("The signed fallback did not become ready.", false))?;
    store
        .mark_ready(&fallback)
        .map_err(|_| failure("The fallback ready state could not be saved.", false))?;
    Ok(())
}

struct Attempt {
    id: Uuid,
    deployment_id: Uuid,
    release_id: Uuid,
    started: Instant,
}

impl Attempt {
    fn new(pointer: &ReleasePointer) -> Self {
        Self {
            id: Uuid::new_v4(),
            deployment_id: pointer.deployment_id(),
            release_id: pointer.release_id(),
            started: Instant::now(),
        }
    }

    fn new_verified(plan: &VerifiedReleasePlan) -> Self {
        Self {
            id: Uuid::new_v4(),
            deployment_id: plan.deployment_id(),
            release_id: plan.release_id(),
            started: Instant::now(),
        }
    }
}

enum LaunchEvent {
    Cold(Attempt),
    Updated(Attempt),
}

impl LaunchEvent {
    fn attempt(&self) -> &Attempt {
        match self {
            Self::Cold(attempt) | Self::Updated(attempt) => attempt,
        }
    }
}

fn verify_pointer(
    config: &Config,
    session: &Session,
    pointer: &ReleasePointer,
) -> Result<VerifiedReleasePlan, RuntimeError> {
    verify_stored_app_release(
        &pointer.evidence().stored(),
        &config.online,
        &config.roots,
        env!("CARGO_PKG_VERSION"),
        session.lease.device_id,
        session.lease.generation,
    )
    .map_err(|_| failure("The installed release evidence is invalid.", false))
}

pub(crate) fn verify_bootstrapper_pointer_compiled(
    pointer: &BootstrapperPointer,
) -> Result<a7mc_client::release::VerifiedBootstrapperPlan, String> {
    let config = Config::load()?;
    let http = HttpClient::new()?;
    let device = TpmDeviceIdentity::load_or_create().map_err(|error| error.to_string())?;
    let credentials = a7mc_client::credential::DpapiCredentialStore::for_current_user()
        .map_err(|error| error.to_string())?;
    let license = a7mc_client::credential::CredentialStore::load(&credentials)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "self-update login is unavailable".to_string())?;
    let session = authenticate(&config, &http, &device, &license).map_err(|error| error.message)?;
    verify_bootstrapper_pointer(&config, &session, pointer).map_err(|error| error.message)
}

fn verify_bootstrapper_pointer(
    config: &Config,
    session: &Session,
    pointer: &BootstrapperPointer,
) -> Result<a7mc_client::release::VerifiedBootstrapperPlan, RuntimeError> {
    verify_stored_bootstrapper_release(
        &pointer.evidence().stored(),
        &config.online,
        &config.roots,
        env!("CARGO_PKG_VERSION"),
        session.lease.device_id,
        session.lease.generation,
    )
    .map_err(|_| failure("The bootstrapper installation evidence is invalid.", false))
}

struct NetworkSource<'a> {
    http: &'a HttpClient,
    device: &'a TpmDeviceIdentity,
    config: &'a Config,
    session: &'a mut Session,
    ui: &'a UiHandle,
    update_lease_id: Uuid,
    max_tickets: u64,
    tickets: HashMap<Uuid, u64>,
    total: u64,
    completed: u64,
    received: u64,
    verifying_published: bool,
}

impl ArtifactSource for NetworkSource<'_> {
    fn write_artifact(
        &mut self,
        artifact: &ReleaseArtifact,
        output: &mut dyn Write,
    ) -> Result<(), InstallError> {
        self.download(artifact.artifact_id(), artifact.size(), output)
            .map_err(|_| InstallError::Download)
    }

    fn begin_verification(&mut self, _artifact: &ReleaseArtifact) {
        if !self.verifying_published {
            self.verifying_published = true;
            self.ui.publish(UiUpdate::busy(
                "Verifying...",
                "Checking exact hashes and publisher policy…",
            ));
        }
    }
}

impl NetworkSource<'_> {
    fn download(
        &mut self,
        artifact_id: Uuid,
        size: u64,
        output: &mut dyn Write,
    ) -> Result<(), RuntimeError> {
        let mut offset = 0u64;
        loop {
            let used = self.tickets.get(&artifact_id).copied().unwrap_or_default();
            if used >= 4 || self.tickets.values().sum::<u64>() >= self.max_tickets {
                return Err(failure(
                    "The signed artifact ticket limit was exceeded.",
                    false,
                ));
            }
            let ticket_body = ticket_request(
                self.update_lease_id,
                artifact_id,
                offset,
                &self.session.lease_hash,
            )
            .map_err(|_| failure("The artifact ticket request is invalid.", false))?;
            let response = device_control(
                self.http,
                self.device,
                &self.config.pins,
                self.session,
                Operation::UpdateTicket,
                self.session.lease.sequence + 1,
                ticket_body,
            )?;
            let ticket = parse_ticket_response(&response)
                .map_err(|_| failure("The signed artifact ticket is invalid.", false))?;
            advance_session(self.config, self.session, ticket.refresh)?;
            self.tickets.insert(artifact_id, used + 1);

            let inner = download_request(&ticket.ticket, artifact_id, offset)
                .map_err(|_| failure("The artifact download request is invalid.", false))?;
            let request = Frame::device_request(
                Operation::UpdateDownload,
                self.session.clock.now_s(),
                self.session.lease.sequence,
                self.session.lease.session_id,
                inner,
                self.session.secret.as_ref(),
                |hash| self.device.sign_hash(hash),
            )
            .map_err(|_| failure("The artifact download request could not be signed.", false))?;
            let outer = Zeroizing::new(URL_SAFE_NO_PAD.encode(self.session.secret.as_ref()));
            let sealed =
                seal_request(request, &outer, self.session.secret.as_ref()).map_err(|_| {
                    failure("The artifact download request could not be sealed.", false)
                })?;
            let base = self.completed;
            let mut observed = offset;
            let result = self.http.post_download(
                self.session.lease.session_id,
                &sealed.wire,
                offset,
                size,
                output,
                |received, _| {
                    observed = received;
                    self.ui.publish(UiUpdate {
                        status: format!(
                            "Updating · {}%",
                            base.saturating_add(received)
                                .saturating_mul(100)
                                .checked_div(self.total)
                                .unwrap_or(0)
                                .min(100)
                        ),
                        detail: "Receiving signed release bytes…".to_string(),
                        progress: Some((base.saturating_add(received), self.total)),
                        mode: UiMode::Busy,
                    });
                },
            );
            self.received = base.saturating_add(observed);
            match result {
                Ok(_) => {
                    self.completed = self.completed.saturating_add(size);
                    self.received = self.completed;
                    return Ok(());
                }
                Err(_) if observed < size => {
                    offset = observed;
                }
                Err(_) => {
                    return Err(failure("The signed artifact download failed.", false));
                }
            }
        }
    }
}

fn device_control(
    http: &HttpClient,
    device: &TpmDeviceIdentity,
    pins: &ServerPins,
    session: &Session,
    operation: Operation,
    sequence: u64,
    body: Vec<u8>,
) -> Result<Vec<u8>, RuntimeError> {
    let request = Frame::device_request(
        operation,
        session.clock.now_s(),
        sequence,
        session.lease.session_id,
        body,
        session.secret.as_ref(),
        |hash| device.sign_hash(hash),
    )
    .map_err(|_| failure("The A7MC request could not be signed.", false))?;
    let outer = Zeroizing::new(URL_SAFE_NO_PAD.encode(session.secret.as_ref()));
    let sealed = seal_request(request, &outer, session.secret.as_ref())
        .map_err(|_| failure("The A7MC request could not be sealed.", false))?;
    let wire = http
        .post_control(
            operation,
            Some(session.lease.session_id),
            &sealed.wire,
            None,
        )
        .map_err(|_| failure("Luaegis is unavailable right now.", false))?;
    let mut response = open_response(
        &wire.wire,
        &outer,
        session.secret.as_ref(),
        &sealed.frame,
        pins,
    )
    .map_err(|_| failure("Luaegis returned an invalid signed response.", false))?;
    if wire.status != 200 {
        return Err(server_failure(wire.status, &response.body));
    }
    Ok(std::mem::take(&mut response.body))
}

#[allow(clippy::too_many_arguments)]
fn emit_telemetry(
    http: &HttpClient,
    device: &TpmDeviceIdentity,
    config: &Config,
    session: &mut Session,
    attempt: &Attempt,
    event_name: &str,
    error_code: Option<&str>,
    bytes: u64,
) -> Result<(), RuntimeError> {
    let duration_ms = u64::try_from(attempt.started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let body = telemetry_request(
        &TelemetryEvent {
            event_id: Uuid::new_v4(),
            attempt_id: attempt.id,
            event_name,
            deployment_id: attempt.deployment_id,
            release_id: attempt.release_id,
            error_code,
            bytes,
            duration_ms,
        },
        &session.lease_hash,
    )
    .map_err(|_| failure("Update telemetry could not be encoded.", false))?;
    let response = device_control(
        http,
        device,
        &config.pins,
        session,
        Operation::UpdateTelemetry,
        session.lease.sequence + 1,
        body,
    )?;
    let refresh = parse_telemetry_response(&response)
        .map_err(|_| failure("Update telemetry returned an invalid response.", false))?;
    advance_session(config, session, refresh)
}

fn advance_session(
    config: &Config,
    session: &mut Session,
    refresh: LeaseRefresh,
) -> Result<(), RuntimeError> {
    let next = parse_lease_v2(&refresh.lease_raw)
        .map_err(|_| failure("The refreshed session lease is invalid.", false))?;
    verify_signed_lease_v2(
        &config.pins,
        &next,
        &refresh.lease_kid,
        &refresh.lease_signature,
    )
    .map_err(|_| failure("The refreshed session signature is invalid.", false))?;
    let previous = &session.lease;
    if refresh.generation != previous.generation
        || next.session_id != previous.session_id
        || next.device_id != previous.device_id
        || next.generation != previous.generation
        || next.auth_release_id != previous.auth_release_id
        || next.auth_build_id != previous.auth_build_id
        || next.auth_binding_hash != previous.auth_binding_hash
        || next.plain_hash.is_some()
        || next.purpose != AuthPurpose::Bootstrapper
        || next.client_release_id != previous.client_release_id
        || next.client_build_id != previous.client_build_id
        || next.sequence != previous.sequence.saturating_add(1)
        || refresh.server_time_s < session.clock.now_s()
        || refresh.server_time_s < next.not_before_s
        || refresh.server_time_s >= next.expires_at_s
    {
        return Err(failure(
            "The refreshed session changed identity or sequence.",
            false,
        ));
    }
    let hash = signed_lease_v2_hash(
        &refresh.lease_raw,
        &refresh.lease_kid,
        &refresh.lease_signature,
    )
    .map_err(|_| failure("The refreshed session chain is invalid.", false))?;
    session.lease_raw.zeroize();
    session.lease = next;
    session.lease_raw = refresh.lease_raw;
    session.lease_kid = refresh.lease_kid;
    session.lease_signature = refresh.lease_signature;
    session.lease_hash = hash;
    session.clock.accept(refresh.server_time_s);
    Ok(())
}

fn purpose_state(state: &crate::install::InstalledState) -> Result<PurposeState, RuntimeError> {
    let running = state.launch_pointer();
    let failed = state.failed();
    PurposeState::new(
        running.map(ReleasePointer::deployment_id),
        running
            .map(ReleasePointer::deployment_sequence)
            .unwrap_or(0),
        state.highest_seen_deployment_sequence(),
        running.map(ReleasePointer::release_id),
        failed.map(ReleasePointer::deployment_id),
        failed.map(ReleasePointer::release_id),
    )
    .map_err(|_| failure("The installed deployment state is invalid.", false))
}

struct Session {
    secret: Zeroizing<[u8; 32]>,
    lease: LeaseClaimsV2,
    lease_raw: Vec<u8>,
    lease_kid: String,
    lease_signature: [u8; 64],
    lease_hash: [u8; 32],
    clock: SignedClock,
}

impl Session {
    fn new(
        keys: SessionKeys,
        lease: LeaseClaimsV2,
        lease_raw: Vec<u8>,
        lease_kid: String,
        lease_signature: [u8; 64],
        server_time_s: u64,
    ) -> Result<Self, RuntimeError> {
        let lease_hash = signed_lease_v2_hash(&lease_raw, &lease_kid, &lease_signature)
            .map_err(|_| failure("The signed session chain is invalid.", false))?;
        Ok(Self {
            secret: Zeroizing::new(keys.session_secret),
            lease,
            lease_raw,
            lease_kid,
            lease_signature,
            lease_hash,
            clock: SignedClock::new(server_time_s),
        })
    }
}

struct SignedClock {
    server_time_s: u64,
    anchor: Instant,
}

impl SignedClock {
    fn new(server_time_s: u64) -> Self {
        Self {
            server_time_s,
            anchor: Instant::now(),
        }
    }

    fn now_s(&self) -> u64 {
        self.server_time_s
            .saturating_add(self.anchor.elapsed().as_secs())
    }

    fn accept(&mut self, server_time_s: u64) {
        self.server_time_s = server_time_s;
        self.anchor = Instant::now();
    }
}

struct Config {
    script_id: Uuid,
    auth_release_id: Uuid,
    auth_build_id: String,
    auth_binding_hash: [u8; 32],
    client_release_id: Uuid,
    client_build_id: String,
    pins: ServerPins,
    online: OnlineKeySet,
    roots: RootSet,
}

impl Config {
    fn load() -> Result<Self, String> {
        if option_env!("A7MC_AUTH_PURPOSE") != Some("bootstrapper") {
            return Err("auth purpose is missing".to_string());
        }
        let script_id = compiled_uuid(option_env!("A7MC_SCRIPT_ID"), "script id")?;
        if script_id.to_string() == "11111111-1111-4111-8111-111111111111" {
            return Err("fixture script id".to_string());
        }
        let auth_release_id =
            compiled_uuid(option_env!("A7MC_AUTH_RELEASE_ID"), "auth release id")?;
        let auth_build_id = compiled_text(option_env!("A7MC_AUTH_BUILD_ID"), "auth build id")?;
        let auth_binding_hash =
            compiled_array(option_env!("A7MC_AUTH_BINDING_HASH_B64"), "auth binding")?;
        let client_release_id =
            compiled_uuid(option_env!("A7MC_CLIENT_RELEASE_ID"), "client release id")?;
        let client_build_id =
            compiled_text(option_env!("A7MC_CLIENT_BUILD_ID"), "client build id")?;
        let current = compiled_b64(option_env!("A7MC_SERVER_SPKI_CURRENT_B64"), "server pin")?;
        let next = compiled_b64(option_env!("A7MC_SERVER_SPKI_NEXT_B64"), "next server pin")?;
        if current == next
            || URL_SAFE_NO_PAD.encode(&current)
                == "MCowBQYDK2VwAyEAA6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg"
            || URL_SAFE_NO_PAD.encode(&next)
                == "MCowBQYDK2VwAyEAA6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg"
        {
            return Err("server pin rotation is invalid".to_string());
        }
        let spkis = vec![current, next];
        Ok(Self {
            script_id,
            auth_release_id,
            auth_build_id,
            auth_binding_hash,
            client_release_id,
            client_build_id,
            pins: ServerPins::from_spki(&spkis)?,
            online: OnlineKeySet::from_spki(&spkis)
                .map_err(|error| format!("online update pins: {error}"))?,
            roots: RootSet::from_compiled()
                .map_err(|error| format!("offline update roots: {error}"))?,
        })
    }

    fn identity(&self) -> AuthIdentity<'_> {
        AuthIdentity {
            script_id: self.script_id,
            client_version: env!("CARGO_PKG_VERSION"),
            auth_release_id: self.auth_release_id,
            auth_build_id: &self.auth_build_id,
            auth_binding_hash: self.auth_binding_hash,
            client_release_id: self.client_release_id,
            client_build_id: &self.client_build_id,
            purpose: AuthPurpose::Bootstrapper,
        }
    }
}

fn server_failure(status: u16, raw: &[u8]) -> RuntimeError {
    let Ok(error) = parse_error(raw) else {
        return failure("Luaegis returned an invalid signed error.", false);
    };
    let Ok(action) = classify_error(status, &error) else {
        return failure("Luaegis returned an invalid signed error.", false);
    };
    let forget = matches!(
        error.machine_code.as_str(),
        "AUTH_DENIED"
            | "ENTITLEMENT_BANNED"
            | "ENTITLEMENT_FROZEN"
            | "ENTITLEMENT_EXPIRED"
            | "DEVICE_REVOKED"
            | "DEVICE_MISMATCH"
            | "DEVICE_ALREADY_BOUND"
    );
    let message = match action {
        ErrorAction::RetryWhileLeaseValid => "Luaegis is temporarily unavailable.",
        ErrorAction::UpdateRequired => "This bootstrapper must be updated.",
        _ => "This license or device was not accepted.",
    };
    failure(message, forget)
}

fn install_failure(_error: InstallError) -> RuntimeError {
    failure("The verified release could not be installed.", false)
}

fn system_time_s() -> Result<u64, RuntimeError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| failure("The system clock is invalid.", false))
}

fn compiled_uuid(value: Option<&str>, field: &str) -> Result<Uuid, String> {
    let value = value
        .filter(|value| !value.is_empty())
        .ok_or_else(|| field.to_string())?;
    let parsed = Uuid::parse_str(value).map_err(|_| field.to_string())?;
    if parsed.to_string() != value {
        return Err(field.to_string());
    }
    Ok(parsed)
}

fn compiled_text(value: Option<&str>, field: &str) -> Result<String, String> {
    let value = value
        .filter(|value| !value.is_empty())
        .ok_or_else(|| field.to_string())?;
    if !value.is_ascii() || value.len() > 128 {
        return Err(field.to_string());
    }
    Ok(value.to_string())
}

fn compiled_b64(value: Option<&str>, field: &str) -> Result<Vec<u8>, String> {
    let value = value
        .filter(|value| !value.is_empty())
        .ok_or_else(|| field.to_string())?;
    let decoded = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| field.to_string())?;
    if URL_SAFE_NO_PAD.encode(&decoded) != value {
        return Err(field.to_string());
    }
    Ok(decoded)
}

fn compiled_array(value: Option<&str>, field: &str) -> Result<[u8; 32], String> {
    compiled_b64(value, field)?
        .try_into()
        .map_err(|_| field.to_string())
}

fn failure(message: impl Into<String>, forget_login: bool) -> RuntimeError {
    RuntimeError {
        message: message.into(),
        forget_login,
    }
}
