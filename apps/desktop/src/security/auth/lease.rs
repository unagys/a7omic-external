use super::*;

impl AuthControl {
    pub(super) fn activate_at(
        &self,
        lease: VerifiedLease,
        now_ms: u64,
        deadline_anchor_ms: u64,
        transition: LeaseTransition,
    ) -> Result<u64, String> {

        self.activate_with_profile_at(lease, now_ms, deadline_anchor_ms, transition, None)

    }

    pub(super) fn activate_with_profile_at(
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
        let ttl_s =
            lease.expires_at_s.checked_sub(lease.server_time_s).ok_or_else(|| "lease has expired".to_string())?;
        if ttl_s == 0 || ttl_s > max_lease_ttl_s {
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
            let next_sequence = state.lease_sequence.and_then(|sequence| sequence.checked_add(1));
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

    pub(super) fn finish(&self, status: AuthStatus, failure_code: Option<String>, retryable: bool) {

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
        state.dto = AuthStateDto { status, failure_code, retryable, ..Default::default() };

    }

    #[cfg(test)]
    pub(super) fn is_active_at(&self, now_ms: u64) -> bool {

        let state = self.inner.read();
        state.is_live_at(now_ms)

    }

    pub(super) fn is_epoch_active(&self, epoch: u64) -> bool {

        let now_ms = monotonic_ms();
        let state = self.inner.read();
        state.epoch == epoch && state.is_live_at(now_ms)

    }

    pub(super) fn snapshot_at(&self, now_ms: u64) -> AuthStateDto {

        {

            let state = self.inner.read();
            // input dispatch holds a read lease across the native call.
            if state.dto.status != AuthStatus::Active || state.is_live_at(now_ms) {
                return state.dto.clone();
            }

        }

        // a refresh or sign-out can win while the read lock is released.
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
