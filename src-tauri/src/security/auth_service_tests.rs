use super::*;

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use zeroize::Zeroizing;

    use super::*;

    #[derive(Clone)]
    struct TestApp {
        resource_dir: PathBuf,
    }

    impl AuthApp for TestApp {
        fn resource_dir(&self) -> Result<PathBuf, String> {
            Ok(self.resource_dir.clone())
        }

        fn emit_auth_state(&self, _: AuthStateDto) {}
    }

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
    #[ignore = "requires a live A7MC entitlement and production ext backend"]
    fn live_external_auth_activates_core_refreshes_twice_and_signs_out() {
        let license = Zeroizing::new(
            std::env::var("A7MC_E2E_LICENSE").expect("A7MC_E2E_LICENSE is required"),
        );
        let source_core =
            std::env::var("A7MC_E2E_CORE_PATH").expect("A7MC_E2E_CORE_PATH is required");
        let build_id = option_env!("A7MC_BUILD_ID").expect("A7MC_BUILD_ID is required");
        let resource_dir =
            std::env::temp_dir().join(format!("fatomic-a7mc-e2e-{}", std::process::id()));
        let app = TestApp {
            resource_dir: resource_dir.clone(),
        };
        let target_core = resource_dir
            .join("assets")
            .join("a7mc")
            .join("releases")
            .join(build_id)
            .join("core.bin");
        std::fs::create_dir_all(target_core.parent().expect("release directory"))
            .expect("create release directory");
        std::fs::copy(source_core, &target_core).expect("copy encrypted core");

        let auth = AuthControl::default();
        let flow = AuthFlow::new(auth.clone());
        let state = flow
            .login(&app, license.to_string())
            .unwrap_or_else(|message| {
                panic!(
                    "production auth login failed: {message}; state={:?}",
                    auth.snapshot()
                )
            });
        assert_eq!(state.status, AuthStatus::Active);
        let permit = flow
            .authorize(CoreCapability::Input)
            .expect("live core input permit");
        assert_eq!(
            permit.run_if_valid(CoreCapability::Input, || "authorized"),
            Some("authorized")
        );

        let deadline = Instant::now() + Duration::from_secs(75);
        loop {
            let sequence = flow
                .session
                .lock()
                .as_ref()
                .map(|session| session.lease.sequence)
                .unwrap_or_default();
            if sequence >= 3 {
                break;
            }
            assert!(Instant::now() < deadline, "two refreshes did not complete");
            assert_eq!(auth.snapshot().status, AuthStatus::Active);
            thread::sleep(Duration::from_millis(250));
        }

        assert_eq!(flow.sign_out(&app).status, AuthStatus::SignedOut);
        assert!(flow.authorize(CoreCapability::Input).is_err());
        assert!(
            flow.login(&app, "00000000000000000000000000000000".to_string())
                .is_err()
        );
        assert_eq!(auth.snapshot().status, AuthStatus::Denied);
        assert!(flow.authorize(CoreCapability::Input).is_err());
        std::fs::remove_file(target_core).expect("remove copied encrypted core");
        std::fs::remove_dir(resource_dir.join("assets/a7mc/releases").join(build_id))
            .expect("remove release directory");
        std::fs::remove_dir(resource_dir.join("assets/a7mc/releases"))
            .expect("remove releases directory");
        std::fs::remove_dir(resource_dir.join("assets/a7mc")).expect("remove a7mc directory");
        std::fs::remove_dir(resource_dir.join("assets")).expect("remove assets directory");
        std::fs::remove_dir(resource_dir).expect("remove test resource directory");
    }
}
