use super::*;

impl AuthFlow {
    pub(super) fn refresh_once(
        &self,
        generation: u64,
        active_epoch: u64,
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
        let device = DeviceKeys::load_or_create()?;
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
            lease
                .sequence()
                .checked_add(1)
                .ok_or_else(|| "lease sequence overflowed".to_string())?,
            lease.session_id(),
            body,
            session_secret.as_ref(),
            |hash| device.sign_hash(hash),
        )?;
        let outer_key = Zeroizing::new(URL_SAFE_NO_PAD.encode(session_secret.as_ref()));
        let sealed = seal_request(request, &outer_key, session_secret.as_ref())?;
        let refresh_deadline_anchor_ms = monotonic_ms();
        let transport = AuthTransport::new()?;
        let wire = transport
            .post(
                Operation::Refresh,
                Some(lease.session_id()),
                &sealed.wire,
                None,
            )
            .map_err(|_| FlowError::Retry("AUTH_UNAVAILABLE".to_string()))?;
        let response = open_response(
            &wire.wire,
            &outer_key,
            session_secret.as_ref(),
            &sealed.frame,
            &release.pins,
        )?;
        if wire.status != 200 {
            return Err(response_error(wire.status, &response.body)?);
        }
        let (next_lease, next_hash, verified, server_time_s) = match &lease {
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
                )
            }
        };
        self.clock.accept_signed_time(server_time_s)?;
        self.require_generation(generation)?;
        let mut session = self.session.lock();
        let active = session
            .as_mut()
            .ok_or_else(|| FlowError::Terminal("SESSION_EXPIRED".to_string()))?;
        if active.lease.session_id() != lease.session_id()
            || active.lease.sequence() != lease.sequence()
        {
            return Err(FlowError::Terminal("STALE_REFRESH".to_string()));
        }
        let next_epoch = self
            .auth
            .refresh(verified, active_epoch, refresh_deadline_anchor_ms)?;
        active.prior_lease_hash = next_hash;
        active.lease = next_lease;
        Ok(next_epoch)
    }

    pub(super) fn spawn_refresh(&self, app: AppHandle, generation: u64, active_epoch: u64) {
        let service = self.clone();
        thread::spawn(move || {
            let mut epoch = active_epoch;
            let mut wait = __refresh_interval;
            loop {
                if !service.wait_active_generation(generation, epoch, wait) {
                    if service.worker_generation.load(Ordering::Acquire) == generation {
                        let snapshot = service.auth.snapshot();
                        if matches!(
                            snapshot.status,
                            AuthStatus::Expired | AuthStatus::Unavailable
                        ) {
                            service.clear_session();
                            emit_auth(&app, &service.auth);
                        }
                    }
                    return;
                }
                match service.refresh_once(generation, epoch) {
                    Ok(next_epoch) => {
                        epoch = next_epoch;
                        wait = __refresh_interval;
                        emit_auth(&app, &service.auth);
                    }
                    Err(FlowError::Retry(code)) => {
                        if service.worker_generation.load(Ordering::Acquire) != generation {
                            return;
                        }
                        service.auth.temporary_failure(code);
                        emit_auth(&app, &service.auth);
                        if !service.auth.is_active() {
                            service.clear_session();
                            return;
                        }
                        wait = __retry_interval;
                    }
                    Err(FlowError::Terminal(code)) => {
                        if service.worker_generation.load(Ordering::Acquire) == generation {
                            if should_forget_saved_login(&code) {
                                let _ = saved_license::clear();
                            }
                            service.auth.deny(code);
                            service.clear_session();
                            emit_auth(&app, &service.auth);
                        }
                        return;
                    }
                    Err(FlowError::Config) => {
                        service.auth.deny("CLIENT_NOT_CONFIGURED");
                        service.clear_session();
                        emit_auth(&app, &service.auth);
                        return;
                    }
                }
            }
        });
    }

    pub(super) fn next_generation(&self) -> u64 {
        self.worker_generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1)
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
    }
}
