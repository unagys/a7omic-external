use parking_lot::RwLock;
use serde::Serialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::auth_clock::monotonic_ms;
use crate::protocol_body::AccountProfile;

const __MAX_LEASE_TTL_S: u64 = 90;
#[cfg(debug_assertions)]
const __DEV_SESSION_ID: &str = "00000000-0000-4000-8000-00000000d001";
#[cfg(debug_assertions)]
const __DEV_DEVICE_ID: &str = "00000000-0000-4000-8000-00000000d002";
#[cfg(debug_assertions)]
const __DEV_RELEASE_ID: &str = "00000000-0000-4000-8000-00000000d003";
#[cfg(debug_assertions)]
const __DEV_BUILD_ID: &str = "a7mc-dev-bypass";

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
            session_id: Some(__DEV_SESSION_ID.to_string()),
            device_id: Some(__DEV_DEVICE_ID.to_string()),
            release_id: Some(__DEV_RELEASE_ID.to_string()),
            build_id: Some(__DEV_BUILD_ID.to_string()),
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
        self.is_active()
            .then_some(())
            .ok_or_else(|| "authentication is required".to_string())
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
        state.is_live_at(now_ms).then(|| AuthPermit {
            control: self.clone(),
            epoch: state.epoch,
        })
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
        state.dto = AuthStateDto {
            status: AuthStatus::Authenticating,
            ..Default::default()
        };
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
            status: if live {
                AuthStatus::Denied
            } else {
                AuthStatus::Expired
            },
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

    fn activate_at(
        &self,
        lease: VerifiedLease,
        now_ms: u64,
        deadline_anchor_ms: u64,
        transition: LeaseTransition,
    ) -> Result<u64, String> {
        self.activate_with_profile_at(lease, now_ms, deadline_anchor_ms, transition, None)
    }

    fn activate_with_profile_at(
        &self,
        lease: VerifiedLease,
        now_ms: u64,
        deadline_anchor_ms: u64,
        transition: LeaseTransition,
        profile: Option<AccountProfile>,
    ) -> Result<u64, String> {
        if lease.not_before_s > lease.server_time_s {
            return Err("lease is not active yet".to_string());
        }
        if lease.issued_at_s > lease.not_before_s || lease.issued_at_s > lease.server_time_s {
            return Err("lease issue time is invalid".to_string());
        }
        let ttl_s = lease
            .expires_at_s
            .checked_sub(lease.server_time_s)
            .ok_or_else(|| "lease has expired".to_string())?;
        if ttl_s == 0 || ttl_s > __MAX_LEASE_TTL_S {
            return Err("lease lifetime is invalid".to_string());
        }
        if lease.build_id.is_empty() {
            return Err("lease identity is incomplete".to_string());
        }
        if lease.generation == 0 || lease.sequence == 0 {
            return Err("lease generation is invalid".to_string());
        }
        let deadline_ms = ttl_s
            .checked_mul(1_000)
            .and_then(|ttl_ms| deadline_anchor_ms.checked_add(ttl_ms))
            .ok_or_else(|| "lease deadline overflowed".to_string())?;
        if now_ms >= deadline_ms {
            return Err("lease expired before activation".to_string());
        }

        let mut state = self.inner.write();
        match transition {
            LeaseTransition::Initial { attempt_epoch }
                if state.dto.status == AuthStatus::Authenticating
                    && state.epoch == attempt_epoch
                    && lease.sequence == 1 => {}
            LeaseTransition::Refresh { active_epoch }
                if state.dto.status == AuthStatus::Active
                    && state.epoch == active_epoch
                    && state.deadline_ms.is_some_and(|deadline| now_ms < deadline) => {}
            _ => return Err("auth response belongs to a stale state".to_string()),
        }
        if let Some(watermark) = state.server_time_watermark_s
            && lease.server_time_s < watermark
        {
            return Err("lease server time rolled back".to_string());
        }
        if matches!(transition, LeaseTransition::Refresh { .. }) {
            let session_id = lease.session_id.to_string();
            let device_id = lease.device_id.to_string();
            let release_id = lease.release_id.to_string();
            let generation = lease.generation.to_string();
            let same_identity = state.dto.session_id.as_deref() == Some(session_id.as_str())
                && state.dto.device_id.as_deref() == Some(device_id.as_str())
                && state.dto.release_id.as_deref() == Some(release_id.as_str())
                && state.dto.build_id.as_deref() == Some(lease.build_id.as_str())
                && state.dto.generation.as_deref() == Some(generation.as_str());
            let next_sequence = state
                .lease_sequence
                .and_then(|sequence| sequence.checked_add(1));
            if !same_identity || next_sequence != Some(lease.sequence) {
                return Err("lease identity or sequence changed".to_string());
            }
        }
        state.epoch = state.epoch.wrapping_add(1);
        state.deadline_ms = Some(deadline_ms);
        if matches!(transition, LeaseTransition::Initial { .. }) {
            state.session_since_s = Some(lease.issued_at_s);
        }
        state.server_time_watermark_s = Some(lease.server_time_s);
        state.lease_sequence = Some(lease.sequence);
        state.profile = profile;
        state.dto = AuthStateDto {
            status: AuthStatus::Active,
            session_id: Some(lease.session_id.to_string()),
            device_id: Some(lease.device_id.to_string()),
            release_id: Some(lease.release_id.to_string()),
            build_id: Some(lease.build_id.clone()),
            generation: Some(lease.generation.to_string()),
            expires_at_s: Some(lease.expires_at_s.to_string()),
            failure_code: None,
            retryable: false,
        };
        Ok(state.epoch)
    }

    fn finish(&self, status: AuthStatus, failure_code: Option<String>, retryable: bool) {
        let mut state = self.inner.write();
        #[cfg(debug_assertions)]
        if state.dev_bypass {
            state.keep_dev_active();
            return;
        }
        state.epoch = state.epoch.wrapping_add(1);
        state.deadline_ms = None;
        state.session_since_s = None;
        state.profile = None;
        state.server_time_watermark_s = None;
        state.lease_sequence = None;
        state.dto = AuthStateDto {
            status,
            failure_code,
            retryable,
            ..Default::default()
        };
    }

    #[cfg(test)]
    fn is_active_at(&self, now_ms: u64) -> bool {
        let state = self.inner.read();
        state.is_live_at(now_ms)
    }

    fn is_epoch_active(&self, epoch: u64) -> bool {
        let now_ms = monotonic_ms();
        let state = self.inner.read();
        state.epoch == epoch && state.is_live_at(now_ms)
    }

    fn snapshot_at(&self, now_ms: u64) -> AuthStateDto {
        let mut state = self.inner.write();
        if state.dto.status == AuthStatus::Active && !state.is_live_at(now_ms) {
            state.epoch = state.epoch.wrapping_add(1);
            state.deadline_ms = None;
            state.session_since_s = None;
            state.profile = None;
            state.server_time_watermark_s = None;
            state.lease_sequence = None;
            state.dto = AuthStateDto {
                status: AuthStatus::Expired,
                failure_code: Some("lease_expired".to_string()),
                retryable: false,
                ..Default::default()
            };
        }
        state.dto.clone()
    }
}

#[cfg(test)]
#[path = "auth_tests.rs"]
mod auth_tests;
