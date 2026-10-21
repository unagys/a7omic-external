use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiled_config_fails_closed_when_release_values_are_absent() {

        if option_env!("A7MC_SCRIPT_ID").is_none() {
            assert!(load_pins().is_err());
        }

    }

    #[test]
    fn pin_and_hash_decoding_rejects_padding() {

        let canonical = URL_SAFE_NO_PAD.encode([7; 32]);

        assert_eq!(decode_array::<32>(&canonical, "hash").unwrap(), [7; 32]);
        assert!(decode_array::<32>(&format!("{canonical}="), "hash").is_err());

    }

    #[test]
    fn auth_body_version_defaults_to_legacy_and_accepts_only_locked_versions() {

        assert_eq!(parse_auth_body_version(None).unwrap(), AuthBodyVersion::V1);
        assert_eq!(
            parse_auth_body_version(Some("2")).unwrap(),
            AuthBodyVersion::V2
        );
        assert_eq!(
            parse_auth_body_version(Some("3")).unwrap(),
            AuthBodyVersion::V3
        );
        assert!(parse_auth_body_version(Some("0")).is_err());
        assert!(parse_auth_body_version(Some("02")).is_err());

    }

    #[test]
    fn refresh_wait_requires_the_same_live_auth_epoch() {

        let auth = AuthControl::default();
        let attempt_epoch = auth.begin_auth();
        let active_epoch = auth
            .activate_initial(
                VerifiedLease {
                    session_id: Uuid::parse_str("22222222-2222-4222-8222-222222222222").unwrap(),
                    device_id: Uuid::parse_str("33333333-3333-4333-8333-333333333333").unwrap(),
                    release_id: Uuid::parse_str("44444444-4444-4444-8444-444444444444").unwrap(),
                    build_id: "a7mc-wait-test".to_string(),
                    generation: 1,
                    sequence: 1,
                    issued_at_s: 1_000,
                    server_time_s: 1_000,
                    not_before_s: 1_000,
                    expires_at_s: 1_090,
                },
                attempt_epoch,
                monotonic_ms(),
            )
            .unwrap();
        let flow = AuthFlow::new(auth.clone());

        assert!(flow.wait_active_generation(0, active_epoch, Duration::ZERO));
        auth.sign_out();
        assert!(!flow.wait_active_generation(0, active_epoch, Duration::ZERO));

    }

    #[test]
    fn only_credential_rejections_forget_the_remembered_login() {

        for code in [
            "AUTH_DENIED",
            "ENTITLEMENT_BANNED",
            "ENTITLEMENT_EXPIRED",
            "ENTITLEMENT_FROZEN",
            "DEVICE_ALREADY_BOUND",
            "DEVICE_MISMATCH",
            "DEVICE_REVOKED",
        ] {
            assert!(should_forget_saved_login(code), "{code}");
        }
        for code in [
            "AUTH_UNAVAILABLE",
            "CLIENT_OUTDATED",
            "RATE_LIMITED",
            "RELEASE_REVOKED",
            "SCRIPT_DISABLED",
            "SESSION_EXPIRED",
        ] {
            assert!(!should_forget_saved_login(code), "{code}");
        }

    }

    #[test]
    fn malformed_license_is_terminal_not_retryable() {

        let error = validate_login_license("bad-format").unwrap_err();

        assert!(matches!(error, FlowError::Terminal(code) if code == "AUTH_DENIED"));
        assert!(validate_login_license("0123456789ABCDEF0123456789ABCDEF").is_ok());

    }

    #[test]
    fn profile_key_requires_matching_authenticated_credential() {

        let first = "0123456789ABCDEF0123456789ABCDEF";
        let second = "FEDCBA9876543210FEDCBA9876543210";
        let hash: [u8; 32] = Sha256::digest(first.as_bytes()).into();

        assert!(matches_license(&hash, first));
        assert!(!matches_license(&hash, second));

        let flow = AuthFlow::new(AuthControl::default());
        *flow.license_hash.lock() = Some(Zeroizing::new(hash));
        flow.clear_session();
        assert!(flow.license_hash.lock().is_none());

    }

    #[cfg(debug_assertions)]
    #[test]
    fn cancelled_login_clears_credential_written_after_sign_out() {

        let auth = AuthControl::default();
        auth.enable_dev_bypass();
        let flow = AuthFlow::new(auth);
        let generation = flow.worker_generation.load(Ordering::Acquire);
        let mut saved = false;
        let mut cleared = false;
        let cancel = flow.clone();

        let result = flow.save_login_if_current(
            "0123456789ABCDEF0123456789ABCDEF",
            generation,
            |_| {

                saved = true;
                cancel.next_generation();
                cancel.auth.sign_out();
                Ok(())

            },
            || {

                cleared = true;
                Ok(())

            },
        );

        assert!(result.is_err());
        assert!(saved);
        assert!(cleared);
        assert!(flow.license_hash.lock().is_none());

    }

    #[cfg(debug_assertions)]
    #[test]
    fn dev_bypass_issues_real_backend_permits_without_a_server_session() {

        let auth = AuthControl::default();
        auth.enable_dev_bypass();
        let flow = AuthFlow::new(auth);

        let input = flow.authorize(CoreCapability::Input).unwrap();

        assert!(flow.profile_license().is_none());

        assert_eq!(
            input.run_if_valid(CoreCapability::Input, || "allowed"),
            Some("allowed")
        );
        assert!(
            input
                .run_if_valid(CoreCapability::MemoryWrite, || "wrong capability")
                .is_none()
        );

    }
}
