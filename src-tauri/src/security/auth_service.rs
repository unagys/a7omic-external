use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::auth::{AuthControl, AuthStateDto, AuthStatus, VerifiedLease};
use crate::auth_clock::{AuthClock, monotonic_ms};
use crate::auth_envelope::{open_response, seal_request};
use crate::auth_transport::AuthTransport;
use crate::core_crypto::{
    CoreBindContext, WrapContext, WrappedEnvelope, decrypt_core, derive_core_bind_key,
    unwrap_device_keys,
};
use crate::core_runtime::{CoreCapability, CorePermit, CoreRuntime};
use crate::device::DeviceKeys;
use crate::protocol::{Frame, Operation, ServerPins};
use crate::protocol_body::{
    ErrorAction, LeaseClaims, ReleaseIdentity, classify_error, init_request, parse_error,
    parse_init_response, parse_refresh_response, parse_start_response, refresh_request,
    signed_lease_hash, start_request, validate_init_binding, validate_refresh_binding,
    validate_start_binding, verify_signed_lease,
};

pub(crate) trait AuthApp: Clone + Send + Sync + 'static {
    fn resource_dir(&self) -> Result<PathBuf, String>;
    fn emit_auth_state(&self, state: AuthStateDto);
}

impl<R: Runtime> AuthApp for AppHandle<R> {
    fn resource_dir(&self) -> Result<PathBuf, String> {
        self.path()
            .resource_dir()
            .map_err(|_| "client resource directory is unavailable".to_string())
    }

    fn emit_auth_state(&self, state: AuthStateDto) {
        let _ = self.emit("app://auth-state", state);
    }
}

const __FIXTURE_SCRIPT: &str = "11111111-1111-4111-8111-111111111111";
const __FIXTURE_KID: &str = "oFCDfYUHBYLM9zlLCYiEfMMSy4glm4lImfbyOc8XkaU";
const __REFRESH_INTERVAL: Duration = Duration::from_secs(30);
const __RETRY_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone)]
struct ClientRelease {
    script_id: Uuid,
    client_version: String,
    build_id: String,
    cipher_hash: [u8; 32],
    ciphertext: Arc<Vec<u8>>,
    pins: Arc<ServerPins>,
}

impl ClientRelease {
    fn identity(&self) -> ReleaseIdentity<'_> {
        ReleaseIdentity {
            script_id: self.script_id,
            client_version: &self.client_version,
            build_id: &self.build_id,
            cipher_hash: self.cipher_hash,
        }
    }
}

struct ActiveSession {
    release: ClientRelease,
    session_secret: Zeroizing<[u8; 32]>,
    lease: LeaseClaims,
    prior_lease_hash: [u8; 32],
    core: CoreRuntime,
}

impl Drop for ActiveSession {
    fn drop(&mut self) {
        self.prior_lease_hash.zeroize();
    }
}

enum FlowError {
    Terminal(String),
    Retry(String),
    Config,
}

impl From<String> for FlowError {
    fn from(_: String) -> Self {
        Self::Terminal("AUTH_DENIED".to_string())
    }
}

#[derive(Clone)]
pub(crate) struct AuthFlow {
    auth: AuthControl,
    clock: AuthClock,
    session: Arc<Mutex<Option<ActiveSession>>>,
    worker_generation: Arc<AtomicU64>,
}

impl AuthFlow {
    pub fn new(auth: AuthControl) -> Self {
        Self {
            auth,
            clock: AuthClock::default(),
            session: Arc::new(Mutex::new(None)),
            worker_generation: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn login<A: AuthApp>(&self, app: &A, license: String) -> Result<AuthStateDto, String> {
        let generation = self.next_generation();
        let attempt_epoch = self.auth.begin_auth();
        self.clear_session();
        emit_auth(app, &self.auth);
        let license = Zeroizing::new(license);
        let result = self.login_inner(app, &license, attempt_epoch, generation);
        if let Err(error) = result {
            if self.worker_generation.load(Ordering::Acquire) == generation {
                self.clear_session();
                match &error {
                    FlowError::Retry(code) => self.auth.temporary_failure(code.clone()),
                    FlowError::Terminal(code) => self.auth.deny(code.clone()),
                    FlowError::Config => self.auth.deny("CLIENT_NOT_CONFIGURED"),
                }
                emit_auth(app, &self.auth);
            }
            return Err(match error {
                FlowError::Retry(_) => "Authentication service is unavailable.".to_string(),
                FlowError::Terminal(code) if code == "CLIENT_OUTDATED" => {
                    "This client must be updated.".to_string()
                }
                FlowError::Terminal(_) => "Authentication failed.".to_string(),
                FlowError::Config => "This client release is not configured.".to_string(),
            });
        }
        Ok(self.auth.snapshot())
    }

    pub fn sign_out<A: AuthApp>(&self, app: &A) -> AuthStateDto {
        self.next_generation();
        self.auth.sign_out();
        self.clear_session();
        emit_auth(app, &self.auth);
        self.auth.snapshot()
    }

    pub(crate) fn authorize(&self, capability: CoreCapability) -> Result<CorePermit, String> {
        let permit = self
            .auth
            .permit()
            .ok_or_else(|| "authentication is required".to_string())?;
        let session = self.session.lock();
        let active = session
            .as_ref()
            .ok_or_else(|| "authenticated core is unavailable".to_string())?;
        active.core.authorize(
            permit,
            capability,
            active.lease.generation,
            active.lease.sequence,
        )
    }

    fn login_inner<A: AuthApp>(
        &self,
        app: &A,
        license: &str,
        attempt_epoch: u64,
        generation: u64,
    ) -> Result<(), FlowError> {
        let release = load_release(app).map_err(|_| FlowError::Config)?;
        let device = DeviceKeys::load_or_create()?;
        let transport = AuthTransport::new()?;
        let init_body = init_request(&release.identity(), device.sign_spki(), device.wrap_spki())?;
        let init_frame = Frame::init_request(self.clock.now_s()?, init_body, license.as_bytes())?;
        let init_sealed = seal_request(init_frame, license, license.as_bytes())?;
        let init_wire = transport
            .post(Operation::Init, None, &init_sealed.wire, Some(license))
            .map_err(|_| FlowError::Retry("AUTH_UNAVAILABLE".to_string()))?;
        let init_response = open_response(
            &init_wire.wire,
            license,
            license.as_bytes(),
            &init_sealed.frame,
            &release.pins,
        )?;
        if init_wire.status != 200 {
            return Err(response_error(init_wire.status, &init_response.body)?);
        }
        let init = parse_init_response(&init_response.body)?;
        validate_init_binding(
            &init,
            &release.identity(),
            device.sign_spki(),
            device.wrap_spki(),
        )?;
        self.clock.accept_signed_time(init.server_time_s)?;
        self.require_generation(generation)?;

        let start_body = start_request(
            &init.challenge,
            device.sign_spki(),
            device.wrap_spki(),
            &release.identity(),
        )?;
        let start_frame = Frame::device_request(
            Operation::Start,
            self.clock.now_s()?,
            1,
            init.session_id,
            start_body,
            &init.pre_session_secret,
            |hash| device.sign_hash(hash),
        )?;
        let start_request_hash = start_frame.request_hash()?;
        let start_outer_key = Zeroizing::new(URL_SAFE_NO_PAD.encode(init.pre_session_secret));
        let start_sealed = seal_request(start_frame, &start_outer_key, &init.pre_session_secret)?;
        let start_deadline_anchor_ms = monotonic_ms();
        let start_wire = transport
            .post(
                Operation::Start,
                Some(init.session_id),
                &start_sealed.wire,
                None,
            )
            .map_err(|_| FlowError::Retry("AUTH_UNAVAILABLE".to_string()))?;
        let start_frame = open_response(
            &start_wire.wire,
            &start_outer_key,
            &init.pre_session_secret,
            &start_sealed.frame,
            &release.pins,
        )?;
        if start_wire.status != 200 {
            return Err(response_error(start_wire.status, &start_frame.body)?);
        }
        let start = parse_start_response(&start_frame.body)?;
        validate_start_binding(&start, &init, &release.identity())?;
        verify_signed_lease(
            &release.pins,
            &start.lease_claims,
            &start.lease_kid,
            &start.lease_sig,
        )?;
        self.clock.accept_signed_time(start.server_time_s)?;
        self.require_generation(generation)?;

        let wrap_context = WrapContext {
            session_id: init.session_id,
            device_id: start.device_id,
            generation: start.generation,
            release_id: start.manifest.release_id,
            build_id: &start.manifest.build_id,
            cipher_hash: start.manifest.cipher_hash,
            plain_hash: start.manifest.plain_hash,
            request_hash: start_request_hash,
        };
        let wrapped = WrappedEnvelope {
            server_sec1: &start.server_sec1,
            salt: start.wrap_salt,
            iv: start.wrap_iv,
            ciphertext: &start.wrapped_ciphertext,
            tag: start.wrap_tag,
        };
        let keys = unwrap_device_keys(&device, &wrap_context, &wrapped)?;
        let core_bytes = decrypt_core(
            &keys.release_dek,
            &start.manifest.core_nonce,
            &start.manifest.core_tag,
            &release.ciphertext,
            &start.manifest.cipher_hash,
            &start.manifest.plain_hash,
        )?;
        let core_bind_key = derive_core_bind_key(
            &keys.session_secret,
            &CoreBindContext {
                session_id: start.lease_claims.session_id,
                device_id: start.lease_claims.device_id,
                release_id: start.lease_claims.release_id,
                build_id: &start.lease_claims.build_id,
                generation: start.lease_claims.generation,
                cipher_hash: start.lease_claims.cipher_hash,
                plain_hash: start.lease_claims.plain_hash,
            },
        )?;
        let core = CoreRuntime::load(&core_bytes, &core_bind_key)?;
        let prior_lease_hash = signed_lease_hash(&start.lease, &start.lease_kid, &start.lease_sig)?;
        let verified = verified_lease(&start.lease_claims, start.server_time_s);
        let mut session = self.session.lock();
        self.require_generation(generation)?;
        let active_epoch =
            self.auth
                .activate_initial(verified, attempt_epoch, start_deadline_anchor_ms)?;
        *session = Some(ActiveSession {
            release,
            session_secret: Zeroizing::new(keys.session_secret),
            lease: start.lease_claims,
            prior_lease_hash,
            core,
        });
        emit_auth(app, &self.auth);
        self.spawn_refresh(app.clone(), generation, active_epoch);
        Ok(())
    }
}

#[path = "auth_refresh.rs"]
mod auth_refresh;
#[path = "auth_release.rs"]
mod auth_release;
use auth_release::*;

#[cfg(test)]
#[path = "auth_service_tests.rs"]
mod auth_service_tests;
