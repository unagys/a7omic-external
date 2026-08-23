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
}
