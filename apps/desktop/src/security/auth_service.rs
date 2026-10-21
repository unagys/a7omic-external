#![allow(non_upper_case_globals)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use a7mc_client::credential;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::auth::{AuthControl, AuthStateDto, AuthStatus, VerifiedLease};
use crate::auth_clock::{AuthClock, monotonic_ms};
use crate::auth_envelope::{open_response, seal_request};
use crate::auth_transport::AuthTransport;
use crate::core_crypto::{
    CoreBindContext, WrapContext, WrappedEnvelope, decrypt_core, derive_core_bind_key, unwrap_device_keys,
};
use crate::core_runtime::{CoreCapability, CorePermit, CoreRuntime};
use crate::device::{DeviceIdentity, DeviceKeys};
use crate::protocol::{Frame, Operation, ServerPins};
use crate::protocol_body::{
    AuthIdentity, AuthPurpose, ErrorAction, LeaseClaims, LeaseClaimsV2, Manifest, ReleaseIdentity, classify_error,
    init_request, init_request_v2, init_request_v3, parse_error, parse_init_response, parse_refresh_response,
    parse_refresh_response_v2, parse_runtime_start_response_v3, parse_start_response, refresh_request,
    signed_lease_hash, signed_lease_v2_hash, start_request, start_request_v2, start_request_v3, validate_init_binding,
    validate_init_binding_v3, validate_refresh_binding, validate_runtime_refresh_binding_v2,
    validate_runtime_start_binding_v3, validate_start_binding, verify_signed_lease, verify_signed_lease_v2,
};
use crate::saved_license;

const fixture_script: &str = "11111111-1111-4111-8111-111111111111";
const fixture_kid: &str = "oFCDfYUHBYLM9zlLCYiEfMMSy4glm4lImfbyOc8XkaU";
const refresh_interval: Duration = Duration::from_secs(30);
const retry_interval: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AuthBodyVersion {
    V1,
    V2,
    V3,
}

#[derive(Clone)]
struct ClientRelease {
    script_id: Uuid,
    client_version: String,
    auth_release_id: Uuid,
    auth_build_id: String,
    auth_binding_hash: [u8; 32],
    client_release_id: Uuid,
    client_build_id: String,
    ciphertext: Arc<Vec<u8>>,
    pins: Arc<ServerPins>,
    auth_body_version: AuthBodyVersion,
}

impl ClientRelease {
    fn identity(&self) -> ReleaseIdentity<'_> {

        ReleaseIdentity {
            script_id: self.script_id,
            client_version: &self.client_version,
            build_id: &self.auth_build_id,
            cipher_hash: self.auth_binding_hash,
        }

    }

    fn auth_identity(&self) -> AuthIdentity<'_> {

        AuthIdentity {
            script_id: self.script_id,
            client_version: &self.client_version,
            auth_release_id: self.auth_release_id,
            auth_build_id: &self.auth_build_id,
            auth_binding_hash: self.auth_binding_hash,
            client_release_id: self.client_release_id,
            client_build_id: &self.client_build_id,
            purpose: AuthPurpose::Runtime,
        }

    }
}

struct ActiveSession {
    release: ClientRelease,
    session_secret: Zeroizing<[u8; 32]>,
    lease: SessionLease,
    prior_lease_hash: [u8; 32],
    core: CoreRuntime,
}

#[derive(Clone)]
enum SessionLease {
    Legacy(LeaseClaims),
    V2(LeaseClaimsV2),
}

struct RuntimeStart {
    device_id: Uuid,
    generation: u64,
    manifest: Manifest,
    server_sec1: [u8; 65],
    wrap_salt: [u8; 32],
    wrap_iv: [u8; 12],
    wrapped_ciphertext: [u8; 84],
    wrap_tag: [u8; 16],
    lease_raw: Vec<u8>,
    lease: SessionLease,
    lease_kid: String,
    lease_sig: [u8; 64],
    server_time_s: u64,
    profile: Option<crate::protocol_body::AccountProfile>,
}

impl SessionLease {
    fn session_id(&self) -> Uuid {

        match self {

            Self::Legacy(lease) => lease.session_id,
            Self::V2(lease) => lease.session_id,

        }

    }

    fn device_id(&self) -> Uuid {

        match self {

            Self::Legacy(lease) => lease.device_id,
            Self::V2(lease) => lease.device_id,

        }

    }

    fn generation(&self) -> u64 {

        match self {

            Self::Legacy(lease) => lease.generation,
            Self::V2(lease) => lease.generation,

        }

    }

    fn sequence(&self) -> u64 {

        match self {

            Self::Legacy(lease) => lease.sequence,
            Self::V2(lease) => lease.sequence,

        }

    }
}

impl Drop for ActiveSession {
    fn drop(&mut self) {

        self.prior_lease_hash.zeroize();

    }
}

#[derive(Debug)]
enum FlowError {
    Terminal(String),
    Retry(String, Option<u64>),
    Config,
}

impl From<String> for FlowError {
    fn from(_: String) -> Self {

        Self::Terminal("AUTH_DENIED".to_string())

    }
}

fn validate_login_license(license: &str) -> Result<(), FlowError> {

    credential::validate_license(license).map_err(|_| FlowError::Terminal("AUTH_DENIED".to_string()))

}

fn matches_license(expected: &[u8; 32], license: &str) -> bool {

    let hash = Sha256::digest(license.as_bytes());
    expected.as_slice() == &hash[..]

}

#[derive(Clone)]
pub(crate) struct AuthFlow {
    auth: AuthControl,
    auth_lock: Arc<Mutex<()>>,
    clock: AuthClock,
    session: Arc<Mutex<Option<ActiveSession>>>,
    license_hash: Arc<Mutex<Option<Zeroizing<[u8; 32]>>>>,
    worker_generation: Arc<AtomicU64>,
}

mod flow;

fn should_forget_saved_login(code: &str) -> bool {

    matches!(
        code,
        "AUTH_DENIED"
            | "ENTITLEMENT_BANNED"
            | "ENTITLEMENT_EXPIRED"
            | "ENTITLEMENT_FROZEN"
            | "DEVICE_ALREADY_BOUND"
            | "DEVICE_MISMATCH"
            | "DEVICE_REVOKED"
    )

}

#[path = "auth_refresh.rs"]
mod auth_refresh;
#[path = "auth_release.rs"]
mod auth_release;
use auth_release::*;

#[cfg(test)]
#[path = "../../tests/unit/security/auth_service_tests.rs"]
mod auth_service_tests;
