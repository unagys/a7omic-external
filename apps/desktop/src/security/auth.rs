#![allow(non_upper_case_globals)]

use parking_lot::RwLock;
use serde::Serialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::auth_clock::monotonic_ms;
use crate::protocol_body::AccountProfile;

mod lease;

const max_lease_ttl_s: u64 = 90;
#[cfg(debug_assertions)]
const dev_session_id: &str = "00000000-0000-4000-8000-00000000d001";
#[cfg(debug_assertions)]
const dev_device_id: &str = "00000000-0000-4000-8000-00000000d002";
#[cfg(debug_assertions)]
const dev_release_id: &str = "00000000-0000-4000-8000-00000000d003";
#[cfg(debug_assertions)]
const dev_build_id: &str = "a7mc-dev-bypass";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthStatus {
    #[default]
    SignedOut,
    Authenticating,
    Active,
    Expired,
    Denied,
    Unavailable,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct AuthStateDto {
    pub status: AuthStatus,
    pub session_id: Option<String>,
    pub device_id: Option<String>,
    pub release_id: Option<String>,
    pub build_id: Option<String>,
    pub generation: Option<String>,
    pub expires_at_s: Option<String>,
    pub failure_code: Option<String>,
    pub retryable: bool,
}

pub(crate) struct VerifiedLease {
    pub session_id: Uuid,
    pub device_id: Uuid,
    pub release_id: Uuid,
    pub build_id: String,
    pub generation: u64,
    pub sequence: u64,
    pub issued_at_s: u64,
    pub server_time_s: u64,
    pub not_before_s: u64,
    pub expires_at_s: u64,
}

#[derive(Clone, Copy)]
enum LeaseTransition {
    Initial { attempt_epoch: u64 },
    Refresh { active_epoch: u64 },
}

#[derive(Default)]
struct AuthState {
    dto: AuthStateDto,
    profile: Option<AccountProfile>,
    deadline_ms: Option<u64>,
    session_since_s: Option<u64>,
    epoch: u64,
    server_time_watermark_s: Option<u64>,
    lease_sequence: Option<u64>,
    #[cfg(debug_assertions)]
    dev_bypass: bool,
}

impl AuthState {
    fn is_live_at(&self, now_ms: u64) -> bool {

        if self.dto.status != AuthStatus::Active {
            return false;
        }
        #[cfg(debug_assertions)]
        if self.dev_bypass {
            return true;
        }
        self.deadline_ms.is_some_and(|deadline| now_ms < deadline)

    }

    #[cfg(debug_assertions)]
    fn keep_dev_active(&mut self) {

        self.epoch = self.epoch.wrapping_add(1);
        self.deadline_ms = None;
        self.session_since_s = None;
        self.profile = None;
        self.server_time_watermark_s = None;
        self.lease_sequence = None;
        self.dto = AuthStateDto {
            status: AuthStatus::Active,
            session_id: Some(dev_session_id.to_string()),
            device_id: Some(dev_device_id.to_string()),
            release_id: Some(dev_release_id.to_string()),
            build_id: Some(dev_build_id.to_string()),
            generation: Some("1".to_string()),
            expires_at_s: None,
            failure_code: None,
            retryable: false,
        };

    }
}

#[derive(Clone, Default)]
pub struct AuthControl {
    inner: Arc<RwLock<AuthState>>,
}

#[derive(Clone)]
pub(crate) struct AuthPermit {
    control: AuthControl,
    epoch: u64,
}

impl AuthPermit {
    pub fn is_valid(&self) -> bool {

        self.control.is_epoch_active(self.epoch)

    }

    pub(crate) fn run_if_valid<T>(&self, action: impl FnOnce() -> T) -> Option<T> {

        let now_ms = monotonic_ms();
        let state = self.control.inner.read();
        (state.epoch == self.epoch && state.is_live_at(now_ms)).then(action)

    }

    pub(crate) fn epoch(&self) -> u64 {

        self.epoch

    }
}

impl AuthControl {
    #[cfg(debug_assertions)]
    pub(crate) fn enable_dev_bypass(&self) {

        let mut state = self.inner.write();
        state.dev_bypass = true;
        state.keep_dev_active();

    }

    #[cfg(debug_assertions)]
    pub(crate) fn dev_bypass_enabled(&self) -> bool {

        self.inner.read().dev_bypass

    }

    pub fn snapshot(&self) -> AuthStateDto {

        self.snapshot_at(monotonic_ms())

    }

    pub fn is_active(&self) -> bool {

        self.snapshot().status == AuthStatus::Active

    }

    pub fn require_active(&self) -> Result<(), String> {

        self.is_active().then_some(()).ok_or_else(|| "authentication is required".to_string())

    }

    pub(crate) fn session_since_s(&self) -> Option<u64> {

        let state = self.inner.read();
        state.is_live_at(monotonic_ms()).then_some(state.session_since_s).flatten()

    }

    pub(crate) fn profile_for_epoch(&self, epoch: u64) -> Result<Option<AccountProfile>, String> {

        let state = self.inner.read();
        if state.epoch != epoch || !state.is_live_at(monotonic_ms()) {
            return Err("authentication is required".to_string());
        }
        Ok(state.profile.clone())

    }

    pub(crate) fn permit(&self) -> Option<AuthPermit> {

        let now_ms = monotonic_ms();
        let state = self.inner.read();
        state.is_live_at(now_ms).then(|| AuthPermit { control: self.clone(), epoch: state.epoch })

    }

    pub fn begin_auth(&self) -> u64 {

        let mut state = self.inner.write();
        #[cfg(debug_assertions)]
        if state.dev_bypass {
            return state.epoch;
        }
        state.epoch = state.epoch.wrapping_add(1);
        state.deadline_ms = None;
        state.session_since_s = None;
        state.profile = None;
        state.server_time_watermark_s = None;
        state.lease_sequence = None;
        state.dto = AuthStateDto { status: AuthStatus::Authenticating, ..Default::default() };
        state.epoch

    }

    pub(crate) fn activate_initial(
        &self,
        lease: VerifiedLease,
        attempt_epoch: u64,
        deadline_anchor_ms: u64,
    ) -> Result<u64, String> {

        self.activate_with_profile_at(
            lease,
            monotonic_ms(),
            deadline_anchor_ms,
            LeaseTransition::Initial { attempt_epoch },
            None,
        )

    }

    pub(crate) fn activate_initial_with_profile(
        &self,
        lease: VerifiedLease,
        attempt_epoch: u64,
        deadline_anchor_ms: u64,
        profile: Option<AccountProfile>,
    ) -> Result<u64, String> {

        self.activate_with_profile_at(
            lease,
            monotonic_ms(),
            deadline_anchor_ms,
            LeaseTransition::Initial { attempt_epoch },
            profile,
        )

    }

    pub(crate) fn refresh(
        &self,
        lease: VerifiedLease,
        active_epoch: u64,
        deadline_anchor_ms: u64,
    ) -> Result<u64, String> {

        self.activate_with_profile_at(
            lease,
            monotonic_ms(),
            deadline_anchor_ms,
            LeaseTransition::Refresh { active_epoch },
            None,
        )

    }

    pub(crate) fn refresh_with_profile(
        &self,
        lease: VerifiedLease,
        active_epoch: u64,
        deadline_anchor_ms: u64,
        profile: Option<AccountProfile>,
    ) -> Result<u64, String> {

        self.activate_with_profile_at(
            lease,
            monotonic_ms(),
            deadline_anchor_ms,
            LeaseTransition::Refresh { active_epoch },
            profile,
        )

    }

    pub fn deny(&self, failure_code: impl Into<String>) {

        self.finish(AuthStatus::Denied, Some(failure_code.into()), false);

    }

    pub fn temporary_failure(&self, failure_code: impl Into<String>) {

        self.temporary_failure_at(failure_code.into(), monotonic_ms());

    }

    pub(crate) fn refresh_failed(&self, epoch: u64, code: &str, retryable: bool) -> bool {

        let mut state = self.inner.write();
        if state.epoch != epoch || state.dto.status != AuthStatus::Active {
            return false;
        }
        let live = state.is_live_at(monotonic_ms());
        if live && retryable {

            state.dto.failure_code = Some(code.to_string());
            state.dto.retryable = true;
            return true;

        }
        state.epoch = state.epoch.wrapping_add(1);
        state.deadline_ms = None;
        state.session_since_s = None;
        state.profile = None;
        state.server_time_watermark_s = None;
        state.lease_sequence = None;
        state.dto = AuthStateDto {
            status: if live { AuthStatus::Denied } else { AuthStatus::Expired },
            failure_code: Some(if live { code } else { "lease_expired" }.to_string()),
            ..Default::default()
        };
        true

    }

    fn temporary_failure_at(&self, failure_code: String, now_ms: u64) {

        let mut state = self.inner.write();
        #[cfg(debug_assertions)]
        if state.dev_bypass {
            return;
        }
        if state.is_live_at(now_ms) {

            state.dto.failure_code = Some(failure_code);
            state.dto.retryable = true;
            return;

        }
        state.epoch = state.epoch.wrapping_add(1);
        state.deadline_ms = None;
        state.session_since_s = None;
        state.profile = None;
        state.server_time_watermark_s = None;
        state.lease_sequence = None;
        state.dto = AuthStateDto {
            status: AuthStatus::Unavailable,
            failure_code: Some(failure_code),
            retryable: true,
            ..Default::default()
        };

    }

    pub fn sign_out(&self) {

        self.finish(AuthStatus::SignedOut, None, false);

    }
}

#[cfg(test)]
#[path = "../../tests/unit/security/auth_tests.rs"]
mod auth_tests;
