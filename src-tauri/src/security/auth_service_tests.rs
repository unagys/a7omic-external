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

    #[cfg(debug_assertions)]
    #[test]
    fn development_service_skips_remote_login_but_keeps_scoped_permits() {

        let auth = AuthControl::default();
        let service = crate::auth_services::AuthService::development(auth.clone());

        assert_eq!(auth.snapshot().status, AuthStatus::Active);
        let input = service.authorize(CoreCapability::Input).unwrap();
        assert_eq!(
            input.run_if_valid(CoreCapability::Input, || 7),
            Some(7)
        );
        assert_eq!(
            input.run_if_valid(CoreCapability::MemoryWrite, || 7),
            None
        );

    }
}
