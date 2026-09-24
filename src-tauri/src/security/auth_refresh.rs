use super::*;
use crate::auth_envelope::SealedRequest;
use crate::auth_transport::WireResponse;

pub(super) struct PendingRefresh {
    generation: u64,
    epoch: u64,
    sealed: SealedRequest,
    deadline_anchor_ms: u64,
}

impl AuthFlow {
    pub(super) fn refresh_once(
        &self,
        generation: u64,
        active_epoch: u64,
        pending: &mut Option<PendingRefresh>,
    ) -> Result<u64, FlowError> {
        self.refresh_with(
            generation,
            active_epoch,
            pending,
            |hash| DeviceKeys::load_or_create()?.sign_hash(hash),
            |session_id, wire| {
                AuthTransport::new()?.post(Operation::Refresh, Some(session_id), wire, None)
            },
        )
    }

    fn refresh_with(
        &self,
        generation: u64,
        active_epoch: u64,
        pending: &mut Option<PendingRefresh>,
        sign: impl FnOnce(&[u8; 32]) -> Result<[u8; 64], String>,
        post: impl FnOnce(Uuid, &[u8]) -> Result<WireResponse, String>,
    ) -> Result<u64, FlowError> {
        let result = self.refresh_pending(generation, active_epoch, pending, sign, post);
        let retry = matches!(&result, Err(FlowError::Retry(_)))
            && self.worker_generation.load(Ordering::Acquire) == generation
            && self
                .auth
                .permit()
                .is_some_and(|permit| permit.epoch() == active_epoch);
        if !retry {
            pending.take();
        }
        result
    }

    fn refresh_pending(
        &self,
        generation: u64,
        active_epoch: u64,
        pending: &mut Option<PendingRefresh>,
        sign: impl FnOnce(&[u8; 32]) -> Result<[u8; 64], String>,
        post: impl FnOnce(Uuid, &[u8]) -> Result<WireResponse, String>,
    ) -> Result<u64, FlowError> {
        self.require_generation(generation)?;
        let permit = self
            .auth
            .permit()
            .ok_or_else(|| FlowError::Terminal("SESSION_EXPIRED".to_string()))?;
        if permit.epoch() != active_epoch {
            return Err(FlowError::Terminal("STALE_REFRESH".to_string()));
        }
        let (release, session_secret, lease, prior_lease_hash) = {
            let session = self.session.lock();
            let active = session
                .as_ref()
                .ok_or_else(|| FlowError::Terminal("SESSION_EXPIRED".to_string()))?;
            (
                active.release.clone(),
                Zeroizing::new(*active.session_secret),
                active.lease.clone(),
                active.prior_lease_hash,
            )
        };
        let sequence = lease
            .sequence()
            .checked_add(1)
            .ok_or_else(|| "lease sequence overflowed".to_string())?;
        let outer_key = Zeroizing::new(URL_SAFE_NO_PAD.encode(session_secret.as_ref()));
        if pending.is_none() {
            let body = refresh_request(
                lease.device_id(),
                lease.generation(),
                &prior_lease_hash,
                &release.client_version,
                &release.auth_build_id,
            )?;
            let request = Frame::device_request(
                Operation::Refresh,
                self.clock.now_s()?,
                sequence,
                lease.session_id(),
                body,
                session_secret.as_ref(),
                sign,
            )?;
            *pending = Some(PendingRefresh {
                generation,
                epoch: active_epoch,
                sealed: seal_request(request, &outer_key, session_secret.as_ref())?,
                // a lost response must not buy another lease lifetime.
                deadline_anchor_ms: monotonic_ms(),
            });
        }
        let pending = pending
            .as_ref()
            .ok_or_else(|| "refresh request is missing".to_string())?;
        if pending.generation != generation
            || pending.epoch != active_epoch
            || pending.sealed.frame.session_id != Some(lease.session_id())
            || pending.sealed.frame.sequence != sequence
        {
            return Err(FlowError::Terminal("STALE_REFRESH".to_string()));
        }
        self.require_generation(generation)?;
        if !permit.is_valid() {
            return Err(FlowError::Terminal("SESSION_EXPIRED".to_string()));
        }
        let wire = post(lease.session_id(), &pending.sealed.wire)
            .map_err(|_| FlowError::Retry("AUTH_UNAVAILABLE".to_string()))?;
        let response = open_response(
            &wire.wire,
            &outer_key,
            session_secret.as_ref(),
            &pending.sealed.frame,
            &release.pins,
        )?;
        if wire.status != 200 {
            return Err(response_error(wire.status, &response.body)?);
        }
        let (next_lease, next_hash, verified, server_time_s, profile) = match &lease {
            SessionLease::Legacy(previous) => {
                let refresh = parse_refresh_response(&response.body)?;
                validate_refresh_binding(&refresh, previous, &release.client_version)?;
                verify_signed_lease(
                    &release.pins,
                    &refresh.lease_claims,
                    &refresh.lease_kid,
                    &refresh.lease_sig,
                )?;
                let next_hash =
                    signed_lease_hash(&refresh.lease, &refresh.lease_kid, &refresh.lease_sig)?;
                let verified = verified_lease(&refresh.lease_claims, refresh.server_time_s);
                (
                    SessionLease::Legacy(refresh.lease_claims),
                    next_hash,
                    verified,
                    refresh.server_time_s,
                    None,
                )
            }
            SessionLease::V2(previous) => {
                let refresh = parse_refresh_response_v2(&response.body)?;
                validate_runtime_refresh_binding_v2(&refresh, previous, &release.client_version)?;
                verify_signed_lease_v2(
                    &release.pins,
                    &refresh.lease_claims,
                    &refresh.lease_kid,
                    &refresh.lease_sig,
                )?;
                let next_hash =
                    signed_lease_v2_hash(&refresh.lease, &refresh.lease_kid, &refresh.lease_sig)?;
                let verified = verified_lease_v2(&refresh.lease_claims, refresh.server_time_s);
                (
                    SessionLease::V2(refresh.lease_claims),
                    next_hash,
                    verified,
                    refresh.server_time_s,
                    Some(refresh.profile),
                )
            }
        };
        let mut session = self.session.lock();
        self.require_generation(generation)?;
        if !permit.is_valid() {
            return Err(FlowError::Terminal("SESSION_EXPIRED".to_string()));
        }
        let active = session
            .as_mut()
            .ok_or_else(|| FlowError::Terminal("SESSION_EXPIRED".to_string()))?;
        if active.lease.session_id() != lease.session_id()
            || active.lease.sequence() != lease.sequence()
        {
            return Err(FlowError::Terminal("STALE_REFRESH".to_string()));
        }
        self.clock.accept_signed_time(server_time_s)?;
        let next_epoch = self
            .auth
            .refresh_with_profile(verified, active_epoch, pending.deadline_anchor_ms, profile)?;
        active.prior_lease_hash = next_hash;
        active.lease = next_lease;
        Ok(next_epoch)
    }

    pub(super) fn spawn_refresh(&self, app: AppHandle, generation: u64, active_epoch: u64) {
        let service = self.clone();
        thread::spawn(move || {
            let mut epoch = active_epoch;
            let mut wait = __REFRESH_INTERVAL;
            let mut pending = None;
            loop {
                if !service.wait_active_generation(generation, epoch, wait) {
                    let mut session = service.session.lock();
                    if service.worker_generation.load(Ordering::Acquire) == generation
                        && matches!(
                            service.auth.snapshot().status,
                            AuthStatus::Expired | AuthStatus::Denied | AuthStatus::SignedOut
                        )
                    {
                        session.take();
                        service.license_hash.lock().take();
                        emit_auth(&app, &service.auth);
                    }
                    return;
                }
                match service.refresh_once(generation, epoch, &mut pending) {
                    Ok(next_epoch) => {
                        epoch = next_epoch;
                        wait = __REFRESH_INTERVAL;
                        emit_auth(&app, &service.auth);
                    }
                    Err(error) => {
                        let retry = service.refresh_failed(generation, epoch, error);
                        emit_auth(&app, &service.auth);
                        if !retry {
                            return;
                        }
                        wait = __RETRY_INTERVAL;
                    }
                }
            }
        });
    }

    pub(super) fn next_generation(&self) -> u64 {
        // serialize cancellation with refresh commits and failure handling.
        let _session = self.session.lock();
        self.worker_generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1)
    }

    fn refresh_failed(&self, generation: u64, epoch: u64, error: FlowError) -> bool {
        let mut session = self.session.lock();
        if self.worker_generation.load(Ordering::Acquire) != generation {
            return false;
        }
        let retryable = matches!(&error, FlowError::Retry(_));
        let code = match error {
            FlowError::Retry(code) | FlowError::Terminal(code) => code,
            FlowError::Config => "CLIENT_NOT_CONFIGURED".to_string(),
        };
        let applied = self.auth.refresh_failed(epoch, &code, retryable);
        let status = self.auth.snapshot().status;
        if applied && status == AuthStatus::Active {
            return true;
        }
        if applied
            || matches!(
                status,
                AuthStatus::Expired | AuthStatus::Denied | AuthStatus::SignedOut
            )
        {
            if applied && !retryable && should_forget_saved_login(&code) {
                let _ = saved_license::clear();
            }
            session.take();
            self.license_hash.lock().take();
        }
        false
    }

    pub(super) fn require_generation(&self, generation: u64) -> Result<(), FlowError> {
        if self.worker_generation.load(Ordering::Acquire) != generation {
            return Err(FlowError::Terminal("STALE_AUTH_ATTEMPT".to_string()));
        }
        Ok(())
    }

    pub(super) fn wait_active_generation(
        &self,
        generation: u64,
        active_epoch: u64,
        duration: Duration,
    ) -> bool {
        let started = Instant::now();
        loop {
            if self.worker_generation.load(Ordering::Acquire) != generation {
                return false;
            }
            if self
                .auth
                .permit()
                .is_none_or(|permit| permit.epoch() != active_epoch)
            {
                return false;
            }
            let elapsed = started.elapsed();
            if elapsed >= duration {
                return true;
            }
            thread::sleep((duration - elapsed).min(Duration::from_millis(250)));
        }
    }

    pub(super) fn clear_session(&self) {
        self.session.lock().take();
        self.license_hash.lock().take();
    }
}

#[cfg(test)]
#[path = "__auth_refresh_tests.rs"]
mod tests;
