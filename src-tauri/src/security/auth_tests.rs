use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn lease(server_time_s: u64, expires_at_s: u64) -> VerifiedLease {
        VerifiedLease {
            session_id: Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
            device_id: Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
            release_id: Uuid::parse_str("44444444-4444-4444-8444-444444444444").unwrap(),
            build_id: "a7mc-windows-test".to_string(),
            generation: 1,
            sequence: 1,
            issued_at_s: server_time_s,
            server_time_s,
            not_before_s: server_time_s,
            expires_at_s,
        }
    }

    #[test]
    fn defaults_to_denied() {
        let auth = AuthControl::default();

        assert_eq!(auth.snapshot().status, AuthStatus::SignedOut);
        assert!(!auth.is_active());
        assert!(auth.require_active().is_err());
    }

    #[test]
    fn accepts_a_bounded_verified_lease() {
        let auth = AuthControl::default();
        let now_ms = 10_000;
        let epoch = auth.begin_auth();

        auth.activate_at(
            lease(1_000, 1_090),
            now_ms,
            now_ms,
            LeaseTransition::Initial {
                attempt_epoch: epoch,
            },
        )
        .unwrap();

        assert!(auth.is_active_at(now_ms + 89_000));
        assert_eq!(auth.snapshot_at(now_ms).generation.as_deref(), Some("1"));
        assert_eq!(
            auth.snapshot_at(now_ms).expires_at_s.as_deref(),
            Some("1090")
        );
        assert_eq!(auth.inner.read().active_since_s, Some(1_000));
        assert!(!auth.is_active_at(now_ms + 90_000));
    }

    #[test]
    fn lease_deadline_includes_response_transit_time() {
        let auth = AuthControl::default();
        let attempt_epoch = auth.begin_auth();

        auth.activate_at(
            lease(1_000, 1_090),
            20_000,
            10_000,
            LeaseTransition::Initial { attempt_epoch },
        )
        .unwrap();

        assert!(auth.is_active_at(99_999));
        assert!(!auth.is_active_at(100_000));
    }

    #[test]
    fn response_suspended_past_its_deadline_is_rejected() {
        let auth = AuthControl::default();
        let attempt_epoch = auth.begin_auth();

        assert!(
            auth.activate_at(
                lease(1_000, 1_090),
                100_000,
                10_000,
                LeaseTransition::Initial { attempt_epoch },
            )
            .is_err()
        );
        assert!(!auth.is_active_at(100_000));
    }

    #[test]
    fn rejects_invalid_lease_windows() {
        let auth = AuthControl::default();
        let now_ms = 10_000;
        let epoch = auth.begin_auth();

        assert!(
            auth.activate_at(
                lease(1_000, 1_000),
                now_ms,
                now_ms,
                LeaseTransition::Initial {
                    attempt_epoch: epoch,
                },
            )
            .is_err()
        );
        assert!(
            auth.activate_at(
                lease(1_000, 1_091),
                now_ms,
                now_ms,
                LeaseTransition::Initial {
                    attempt_epoch: epoch,
                },
            )
            .is_err()
        );
        assert!(
            auth.activate_at(
                lease(1_000, 999),
                now_ms,
                now_ms,
                LeaseTransition::Initial {
                    attempt_epoch: epoch,
                },
            )
            .is_err()
        );
        assert!(!auth.is_active_at(now_ms));
    }

    #[test]
    fn terminal_failure_clears_active_identity() {
        let auth = AuthControl::default();
        let epoch = auth.begin_auth();
        auth.activate_at(
            lease(1_000, 1_090),
            10_000,
            10_000,
            LeaseTransition::Initial {
                attempt_epoch: epoch,
            },
        )
        .unwrap();

        auth.deny("entitlement_frozen");
        let snapshot = auth.snapshot();

        assert_eq!(snapshot.status, AuthStatus::Denied);
        assert_eq!(snapshot.failure_code.as_deref(), Some("entitlement_frozen"));
        assert!(snapshot.session_id.is_none());
        assert!(!auth.is_active());
    }

    #[test]
    fn snapshot_expires_the_lease_fail_closed() {
        let auth = AuthControl::default();
        let now_ms = 10_000;
        let epoch = auth.begin_auth();
        auth.activate_at(
            lease(1_000, 1_001),
            now_ms,
            now_ms,
            LeaseTransition::Initial {
                attempt_epoch: epoch,
            },
        )
        .unwrap();

        let snapshot = auth.snapshot_at(now_ms + 1_000);

        assert_eq!(snapshot.status, AuthStatus::Expired);
        assert_eq!(snapshot.failure_code.as_deref(), Some("lease_expired"));
        assert!(!auth.is_active_at(now_ms + 1_000));
    }

    #[test]
    fn temporary_failure_keeps_a_live_lease() {
        let auth = AuthControl::default();
        let epoch = auth.begin_auth();
        auth.activate_at(
            lease(1_000, 1_090),
            10_000,
            10_000,
            LeaseTransition::Initial {
                attempt_epoch: epoch,
            },
        )
        .unwrap();

        auth.temporary_failure_at("auth_unavailable".to_string(), 10_001);
        let snapshot = auth.snapshot_at(10_001);

        assert_eq!(snapshot.status, AuthStatus::Active);
        assert_eq!(snapshot.failure_code.as_deref(), Some("auth_unavailable"));
        assert!(snapshot.retryable);
        assert!(auth.is_active_at(10_001));
    }

    #[test]
    fn transient_failure_crossing_the_deadline_stays_retryable() {
        let auth = AuthControl::default();
        let now_ms = monotonic_ms();
        let epoch = auth.begin_auth();
        auth.activate_at(
            lease(1_000, 1_001),
            now_ms,
            now_ms,
            LeaseTransition::Initial {
                attempt_epoch: epoch,
            },
        )
        .unwrap();

        auth.temporary_failure_at("AUTH_UNAVAILABLE".to_string(), now_ms + 999);
        let snapshot = auth.snapshot_at(now_ms + 1_000);

        assert_eq!(snapshot.status, AuthStatus::Unavailable);
        assert_eq!(snapshot.failure_code.as_deref(), Some("AUTH_UNAVAILABLE"));
        assert!(snapshot.retryable);
        assert!(snapshot.session_id.is_none());
        assert!(snapshot.device_id.is_none());
        assert!(snapshot.release_id.is_none());
        assert!(snapshot.build_id.is_none());
        assert!(snapshot.generation.is_none());
        assert!(snapshot.expires_at_s.is_none());
        assert!(auth.inner.read().deadline_ms.is_none());
        assert!(auth.permit().is_none());
    }

    #[test]
    fn first_transient_failure_after_the_deadline_is_unavailable() {
        let auth = AuthControl::default();
        let now_ms = monotonic_ms();
        let epoch = auth.begin_auth();
        auth.activate_at(
            lease(1_000, 1_001),
            now_ms,
            now_ms,
            LeaseTransition::Initial {
                attempt_epoch: epoch,
            },
        )
        .unwrap();

        auth.temporary_failure_at("AUTH_UNAVAILABLE".to_string(), now_ms + 1_000);
        let snapshot = auth.snapshot_at(now_ms + 1_000);

        assert_eq!(snapshot.status, AuthStatus::Unavailable);
        assert_eq!(snapshot.failure_code.as_deref(), Some("AUTH_UNAVAILABLE"));
        assert!(snapshot.retryable);
        assert!(snapshot.session_id.is_none());
        assert!(snapshot.device_id.is_none());
        assert!(snapshot.release_id.is_none());
        assert!(snapshot.build_id.is_none());
        assert!(snapshot.generation.is_none());
        assert!(snapshot.expires_at_s.is_none());
        assert!(auth.inner.read().deadline_ms.is_none());
        assert!(auth.permit().is_none());
    }

    #[test]
    fn sign_out_clears_the_active_lease() {
        let auth = AuthControl::default();
        let epoch = auth.begin_auth();
        auth.activate_at(
            lease(1_000, 1_090),
            10_000,
            10_000,
            LeaseTransition::Initial {
                attempt_epoch: epoch,
            },
        )
        .unwrap();

        auth.sign_out();
        let snapshot = auth.snapshot();

        assert_eq!(snapshot.status, AuthStatus::SignedOut);
        assert!(snapshot.session_id.is_none());
        assert!(snapshot.generation.is_none());
        assert!(!auth.is_active());
    }

    #[test]
    fn refresh_rejects_rollback_identity_change_and_sequence_gaps() {
        let auth = AuthControl::default();
        let now_ms = 10_000;
        let attempt_epoch = auth.begin_auth();
        let active_epoch = auth
            .activate_at(
                lease(1_000, 1_090),
                now_ms,
                now_ms,
                LeaseTransition::Initial { attempt_epoch },
            )
            .unwrap();

        let mut rollback = lease(999, 1_089);
        rollback.sequence = 2;
        assert!(
            auth.activate_at(
                rollback,
                now_ms,
                now_ms,
                LeaseTransition::Refresh { active_epoch },
            )
            .is_err()
        );

        let mut gap = lease(1_001, 1_090);
        gap.sequence = 3;
        assert!(
            auth.activate_at(
                gap,
                now_ms,
                now_ms,
                LeaseTransition::Refresh { active_epoch },
            )
            .is_err()
        );

        let mut changed = lease(1_001, 1_090);
        changed.sequence = 2;
        changed.device_id = Uuid::parse_str("55555555-5555-4555-8555-555555555555").unwrap();
        assert!(
            auth.activate_at(
                changed,
                now_ms,
                now_ms,
                LeaseTransition::Refresh { active_epoch },
            )
            .is_err()
        );

        let mut valid = lease(1_001, 1_090);
        valid.sequence = 2;
        assert!(
            auth.activate_at(
                valid,
                now_ms,
                now_ms,
                LeaseTransition::Refresh { active_epoch },
            )
            .is_ok()
        );
    }

    #[test]
    fn refresh_response_cannot_reactivate_an_expired_lease() {
        let auth = AuthControl::default();
        let attempt_epoch = auth.begin_auth();
        let active_epoch = auth
            .activate_at(
                lease(1_000, 1_001),
                10_000,
                10_000,
                LeaseTransition::Initial { attempt_epoch },
            )
            .unwrap();
        let mut refresh = lease(1_001, 1_091);
        refresh.sequence = 2;

        assert!(
            auth.activate_at(
                refresh,
                11_000,
                10_000,
                LeaseTransition::Refresh { active_epoch },
            )
            .is_err()
        );
        assert!(!auth.is_active_at(11_000));
    }

    #[test]
    fn stale_start_or_refresh_cannot_reactivate_after_sign_out() {
        let auth = AuthControl::default();
        let now_ms = 10_000;
        let attempt_epoch = auth.begin_auth();
        auth.sign_out();
        assert!(
            auth.activate_at(
                lease(1_000, 1_090),
                now_ms,
                now_ms,
                LeaseTransition::Initial { attempt_epoch },
            )
            .is_err()
        );

        let attempt_epoch = auth.begin_auth();
        let active_epoch = auth
            .activate_at(
                lease(1_000, 1_090),
                now_ms,
                now_ms,
                LeaseTransition::Initial { attempt_epoch },
            )
            .unwrap();
        auth.sign_out();
        let mut refresh = lease(1_001, 1_091);
        refresh.sequence = 2;
        assert!(
            auth.activate_at(
                refresh,
                now_ms,
                now_ms,
                LeaseTransition::Refresh { active_epoch },
            )
            .is_err()
        );
        assert_eq!(auth.snapshot().status, AuthStatus::SignedOut);
    }

    #[test]
    fn dispatch_permit_dies_on_every_auth_epoch_change() {
        let auth = AuthControl::default();
        let attempt_epoch = auth.begin_auth();
        let active_epoch = auth
            .activate_at(
                lease(1_000, 1_090),
                monotonic_ms(),
                monotonic_ms(),
                LeaseTransition::Initial { attempt_epoch },
            )
            .unwrap();
        let permit = auth.permit().unwrap();
        assert!(permit.is_valid());

        let mut refreshed = lease(1_001, 1_091);
        refreshed.sequence = 2;
        auth.refresh(refreshed, active_epoch, monotonic_ms())
            .unwrap();
        assert!(!permit.is_valid());

        let permit = auth.permit().unwrap();
        auth.sign_out();
        assert!(!permit.is_valid());
    }
}
